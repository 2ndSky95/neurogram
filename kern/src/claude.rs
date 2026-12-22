//! Wiring for coding assistants: prompt hook (automatic memories), MCP tools, and (un)registering
//! both in Claude Code. Other assistants are registered in `anbinden`.
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use serde_json::{Value, json};

use crate::client as dienst;
use crate::pfade::{self, Einstellungen};

pub(crate) fn exe() -> String {
    pfade::programm().join(if cfg!(windows) { "ngr.exe" } else { "ngr" }).to_string_lossy().replace('\\', "/")
}

// --- hook ---------------------------------------------------------------------------

/// Hands a hook's text to the assistant. Claude Code and Codex take plain text; Gemini CLI wants
/// JSON on stdout, also when there is nothing to say.
fn hook_ausgabe(form: &str, ereignis: &str, text: Option<String>) {
    let mut o = std::io::stdout().lock();
    let _ = match (form, text) {
        ("gemini", Some(t)) => writeln!(o, "{}", json!({"hookSpecificOutput": {"hookEventName": ereignis, "additionalContext": t}})),
        ("gemini", None) => writeln!(o, "{{}}"),
        (_, Some(t)) => writeln!(o, "{t}"),
        (_, None) => Ok(()),
    };
}

fn hook_ereignis() -> Value {
    let mut roh = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut roh);
    serde_json::from_str(String::from_utf8_lossy(&roh).trim_start_matches('\u{feff}')).unwrap_or(json!({}))
}

/// Prompt hook (UserPromptSubmit, Gemini: BeforeAgent): matching memories, only when the
/// reranker is sure. Never blocks the prompt: every error is swallowed.
pub fn einblenden(form: &str) {
    if std::env::var_os("NEUROGRAM_AUS").is_some() {
        return; // the helper's own assistant runs
    }
    let ereignis = hook_ereignis();
    hook_ausgabe(form, if form == "gemini" { "BeforeAgent" } else { "UserPromptSubmit" }, einblenden_text(&ereignis));
}

fn einblenden_text(ereignis: &Value) -> Option<String> {
    let frage = ohne_hook_text(ereignis["prompt"].as_str().unwrap_or(""));
    if von_der_app(frage) {
        return None; // a background task finished: not a question of the user's
    }
    let e = Einstellungen::laden();
    if e.einblenden_anzahl == 0 || frage.split_whitespace().count() < e.einblenden_min_woerter.max(1) as usize {
        return None; // "Ja, gern", "mach weiter": nothing to look up
    }
    let frage: String = frage.chars().take(1000).collect();
    let anf = json!({"frage": frage, "n": e.einblenden_anzahl, "max_zeichen": e.einblenden_zeichen, "min_punkte": e.einblenden_ab, "claude": true,
        "sitzung": ereignis["session_id"].as_str().unwrap_or("")});
    match dienst::anfrage("/suche", &anf, Duration::from_secs(8)) {
        Ok(r) => r["text"].as_str().filter(|t| !t.is_empty()).map(|t| format!("Erinnerungen aus Neurogram (automatisch, Auszüge; mehr Text mit dem Werkzeug lesen und der #Nummer):\n{t}")),
        Err(_) => {
            if !dienst::laeuft() {
                dienst::anstossen();
            }
            None
        }
    }
}

/// The user's own words. Gemini CLI called with -p puts what the session hook said in front of
/// the prompt; searching with that text would drown the question.
fn ohne_hook_text(frage: &str) -> &str {
    let mut t = frage.trim();
    while let Some((_, rest)) = t.strip_prefix("<hook_context>").and_then(|r| r.split_once("</hook_context>")) {
        t = rest.trim();
    }
    t
}

/// Messages the assistant's app sends on its own (a background task finished, another session
/// reports, CI news): they carry tool output, so a search on them only repeats what was just seen.
fn von_der_app(frage: &str) -> bool {
    const ZEICHEN: [&str; 5] = ["<task-notification", "<side-sessions-event", "<ci-monitor-event", "[SYSTEM NOTIFICATION", "<system-reminder"];
    ZEICHEN.iter().any(|z| frage.starts_with(z))
}

/// SessionStart hook: the core (a few short facts) once at the start of every session.
pub fn kern(form: &str) {
    if std::env::var_os("NEUROGRAM_AUS").is_some() {
        return;
    }
    let ereignis = hook_ereignis();
    hook_ausgabe(form, "SessionStart", kern_text(&ereignis));
}

fn kern_text(ereignis: &Value) -> Option<String> {
    if !Einstellungen::laden().kern_an {
        return None;
    }
    // new, cleared or compacted session: earlier snippets are gone from its context
    if let Some(s) = ereignis["session_id"].as_str() {
        let _ = dienst::anfrage("/sitzung", &json!({"sitzung": s}), Duration::from_secs(2));
    }
    match dienst::anfrage("/kern", &json!({"claude": true}), Duration::from_secs(5)) {
        Ok(r) => r["text"].as_str().filter(|t| !t.is_empty()).map(|t| format!("Kern aus Neurogram (immer gültig):\n{t}")),
        Err(_) => {
            if !dienst::laeuft() {
                dienst::anstossen();
            }
            None
        }
    }
}

// --- MCP server (stdio, JSON-RPC 2.0, one message per line) ---------------------------

fn werkzeug_liste() -> Value {
    json!([
        {
            "name": "erinnern",
            "description": "Search the user's long-term memory (notes, rules, projects, earlier conversations). Returns the best snippets, each with a #number, source, date and confidence. Use before reading whole notes; get more text with lesen. Hits with a negative #number come from the user's server (their other devices or a team's shared memory); lesen and aendern take them the same way.",
            "inputSchema": {"type": "object", "properties": {
                "frage": {"type": "string", "description": "What to look up, in plain words"},
                "anzahl": {"type": "integer", "description": "Hits with text (default: the user's setting, usually 5); further good hits follow as a title line with a few words"},
                "zeichen": {"type": "integer", "description": "Characters per hit (default: the user's setting, usually 600)"},
                "ab": {"type": "integer", "default": 0, "description": "Skip this many hits (more results for the same question)"},
                "mit_chats": {"type": "boolean", "default": false, "description": "Also search old chat archives and earlier conversations with coding assistants"}
            }, "required": ["frage"]}
        },
        {
            "name": "lesen",
            "description": "More text for a hit, by its #number: the whole section (default), the section with its neighbours (umfeld), the whole note (notiz), or only the headings of the note with their #numbers (gliederung) to pick one part of a long note. Or a note by its name instead of a number: pfad, e.g. 'Start.md' or 'Regeln/Ablauf.md' (the whole note by default; gliederung for a long one).",
            "inputSchema": {"type": "object", "properties": {
                "nr": {"type": "integer"},
                "pfad": {"type": "string", "description": "Path or file name of a note, instead of nr"},
                "umfang": {"type": "string", "enum": ["abschnitt", "umfeld", "notiz", "gliederung"], "default": "abschnitt"}
            }}
        },
        {
            "name": "bauteil",
            "description": "Structured facts for a thing (IPs, LXC/VM numbers, index terms), or for a value like 'LXC 222' or an IP: which notes it appears in.",
            "inputSchema": {"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"]}
        },
        {
            "name": "verbindungen",
            "description": "Graph neighbours of a note or thing: what it links to and what links to it.",
            "inputSchema": {"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"]}
        },
        {
            "name": "merken",
            "description": "Keep a lasting fact in the long-term memory (decision, setting, path, version, preference, correction). Short and self-contained; same titel appends to that topic. kern=true puts a very short rule into the core that is shown at the start of every session.",
            "inputSchema": {"type": "object", "properties": {
                "titel": {"type": "string", "description": "Topic, 2-5 words"},
                "text": {"type": "string", "description": "The fact, one or two sentences, with absolute dates"},
                "bereich": {"type": "string", "description": "Area, e.g. a project or field (optional)"},
                "art": {"type": "string", "enum": ["fakt", "vorliebe", "entscheidung", "korrektur", "ablauf", "erlebnis", "aufgabe"], "description": "Kind of memory (optional): vorliebe/korrektur = how the user wants things (these are shown at every session start), ablauf = how something is done, erlebnis = problem, cause and fix"},
                "wichtig": {"type": "integer", "minimum": 1, "maximum": 3, "description": "3 = the user insists on it, 2 = useful again (default), 1 = nice to know"},
                "kern": {"type": "boolean", "default": false},
                "geteilt": {"type": "boolean", "default": false, "description": "true: store it in the team's shared memory on the server instead (only facts meant for everyone, nothing private). Not needed when the server is the user's own: then everything goes there by itself."}
            }, "required": ["text"]}
        },
        {
            "name": "aendern",
            "description": "Change a note in the long-term memory without rewriting it: the exact text in alt (must occur once) is replaced by neu; an empty alt appends neu at the end. Name the note by nr (the #number of a hit) or by titel. Notes that are read from the user's notes folder can only be changed once the user made the database the original; the answer says so.",
            "inputSchema": {"type": "object", "properties": {
                "nr": {"type": "integer", "description": "#number of a hit in that note"},
                "titel": {"type": "string"},
                "alt": {"type": "string", "description": "Exact text to replace (empty: append)"},
                "neu": {"type": "string"}
            }, "required": ["neu"]}
        },
        {
            "name": "loeschen",
            "description": "Remove a whole note from the long-term memory (by nr or titel). The user can take it back. Only when the user asks for it or the note is plainly obsolete.",
            "inputSchema": {"type": "object", "properties": {"nr": {"type": "integer"}, "titel": {"type": "string"}}}
        },
        {
            "name": "neu_einlesen",
            "description": "Read changed notes and conversations into the memory now (normally happens by itself every minute). alles_neu rebuilds everything; known vectors are reused.",
            "inputSchema": {"type": "object", "properties": {"alles_neu": {"type": "boolean", "default": false}}}
        }
    ])
}

fn werkzeug_rufen(name: &str, a: &Value, wer: &str) -> Result<String> {
    if !dienst::sicher_starten(Duration::from_secs(120)) {
        return Ok("Neurogram-Dienst startet nicht (siehe protokoll.log).".into());
    }
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let e = Einstellungen::laden();
    Ok(match name {
        "erinnern" => {
            let r = dienst::anfrage(
                "/suche",
                &json!({"frage": s("frage"), "n": a["anzahl"].as_u64().unwrap_or(e.werkzeug_anzahl.clamp(1, 20) as u64), "ab": a["ab"].as_u64().unwrap_or(0),
                    "max_zeichen": a["zeichen"].as_u64().unwrap_or(e.werkzeug_zeichen as u64).clamp(100, 4000),
                    "chats": a["mit_chats"].as_bool().unwrap_or(false), "claude": true, "hinweis": true}),
                Duration::from_secs(60),
            )?;
            r["text"].as_str().filter(|t| !t.is_empty()).unwrap_or("Nichts gefunden.").to_string()
        }
        "lesen" => {
            let r = dienst::anfrage("/lesen", &json!({"nr": a["nr"], "pfad": s("pfad"), "umfang": s("umfang")}), Duration::from_secs(30))?;
            r["text"].as_str().unwrap_or("").to_string()
        }
        "merken" => {
            let r = dienst::anfrage(
                "/merken",
                &json!({"titel": s("titel"), "text": s("text"), "bereich": s("bereich"), "art": s("art"), "wichtig": a["wichtig"], "kern": a["kern"].as_bool().unwrap_or(false), "geteilt": a["geteilt"].as_bool().unwrap_or(false), "herkunft": wer}),
                Duration::from_secs(120),
            );
            let r = match r {
                Ok(r) => r,
                Err(x) => return Ok(x.to_string()),
            };
            if r["geteilt"].as_bool() == Some(true) {
                format!("Auf dem Server gemerkt: {}", r["pfad"].as_str().unwrap_or(""))
            } else if r["kern"].as_bool() == Some(true) {
                "Im Kern gespeichert.".into()
            } else if r["neu"].as_bool() == Some(true) {
                format!("Gemerkt (neu): {}", r["pfad"].as_str().unwrap_or(""))
            } else {
                format!("Gemerkt (ergänzt): {}", r["pfad"].as_str().unwrap_or(""))
            }
        }
        "aendern" => {
            let r = dienst::anfrage("/aendern", &json!({"nr": a["nr"], "titel": s("titel"), "alt": s("alt"), "neu": s("neu"), "herkunft": wer}), Duration::from_secs(120));
            match r {
                Ok(r) => format!("Geändert: {}", r["pfad"].as_str().unwrap_or("")),
                Err(x) => x.to_string(),
            }
        }
        "loeschen" => match dienst::anfrage("/loeschen", &json!({"nr": a["nr"], "titel": s("titel"), "herkunft": wer}), Duration::from_secs(120)) {
            Ok(r) => format!("Gelöscht (rücknehmbar unter „Gelernt“): {}", r["pfad"].as_str().unwrap_or("")),
            Err(x) => x.to_string(),
        },
        "bauteil" => dienst::anfrage("/bauteil", &json!({"name": s("name")}), Duration::from_secs(30))?.to_string(),
        "verbindungen" => dienst::anfrage("/verbindungen", &json!({"name": s("name")}), Duration::from_secs(30))?.to_string(),
        "neu_einlesen" => {
            let r = dienst::anfrage("/import", &json!({"neu": a["alles_neu"].as_bool().unwrap_or(false)}), Duration::from_secs(7200))?;
            r["meldungen"].as_array().map(|m| m.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")).unwrap_or_default()
        }
        _ => anyhow::bail!("unbekanntes Werkzeug {name}"),
    })
}

pub fn werkzeuge() -> Result<()> {
    let stdin = std::io::stdin();
    let mut aus = std::io::stdout();
    // which assistant is on the other end; shown as the source of what it saves
    let mut wer = String::from("Claude");
    for zeile in stdin.lock().lines() {
        let zeile = zeile?;
        let Ok(m) = serde_json::from_str::<Value>(&zeile) else { continue };
        let Some(id) = m.get("id").cloned() else { continue }; // notification
        let methode = m["method"].as_str().unwrap_or("");
        let ergebnis = match methode {
            "initialize" => {
                if let Some(n) = m["params"]["clientInfo"]["name"].as_str() {
                    wer = assistent(n);
                }
                json!({
                "protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "neurogram", "version": dienst::VERSION},
                "instructions": anleitung(m["params"]["clientInfo"]["name"].as_str().unwrap_or("")),
            })
            }
            "ping" => json!({}),
            "tools/list" => json!({"tools": werkzeug_liste()}),
            "tools/call" => {
                let p = &m["params"];
                match werkzeug_rufen(p["name"].as_str().unwrap_or(""), &p["arguments"], &wer) {
                    Ok(t) => json!({"content": [{"type": "text", "text": t}]}),
                    Err(f) => json!({"content": [{"type": "text", "text": format!("Fehler: {f}")}], "isError": true}),
                }
            }
            _ => {
                let f = json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "unbekannt"}});
                writeln!(aus, "{f}")?;
                aus.flush()?;
                continue;
            }
        };
        writeln!(aus, "{}", json!({"jsonrpc": "2.0", "id": id, "result": ergebnis}))?;
        aus.flush()?;
    }
    Ok(())
}

const ANLEITUNG: &str = "Long-term memory of the user (notes, rules, projects, earlier conversations). Before a task that may depend on earlier decisions, the user's preferences or their setup, look it up with erinnern (a plain question); it returns matching snippets with #numbers, and lesen(nr) gives more text for one of them. Save new lasting knowledge (decisions, settings, paths, versions, preferences, corrections by the user) with merken.";

/// Is Claude Code set up to use Neurogram (one of our hooks in its settings)?
pub fn verbunden() -> bool {
    crate::anbinden::json_lesen(&settings_datei()).is_ok_and(|d| {
        d["hooks"].as_object().is_some_and(|ereignisse| {
            ereignisse.values().any(|l| {
                l.as_array().is_some_and(|l| l.iter().any(|e| e["hooks"].as_array().is_some_and(|h| h.iter().any(|x| x["command"].as_str().is_some_and(|c| crate::anbinden::ist_unser(c, "kern") || crate::anbinden::ist_unser(c, "einblenden"))))))
            })
        })
    })
}

/// Does this assistant get the core from a session hook of ours? Then it must not come twice.
fn kern_per_hook(client: &str) -> bool {
    let k = client.to_lowercase();
    if k.contains("claude-code") {
        return crate::anbinden::json_lesen(&settings_datei()).is_ok_and(|d| {
            d["hooks"]["SessionStart"].as_array().is_some_and(|l| l.iter().any(|e| e["hooks"].as_array().is_some_and(|h| h.iter().any(|x| x["command"].as_str().is_some_and(|c| crate::anbinden::ist_unser(c, "kern"))))))
        });
    }
    let o = crate::anbinden::Orte::echt();
    (k.contains("codex") && crate::anbinden::hooks_an(&o, "codex") && !crate::anbinden::hooks_warten(&o, "codex")) || (k.contains("gemini") && crate::anbinden::hooks_an(&o, "gemini"))
}

/// What an assistant is told when it connects. One without a session hook (Cursor, Copilot,
/// a local model's chat program …) would never see the user's standing rules, so they ride along here.
fn anleitung(client: &str) -> String {
    if std::env::var_os("NEUROGRAM_AUS").is_some() || !Einstellungen::laden().kern_an || kern_per_hook(client) {
        return ANLEITUNG.into();
    }
    match dienst::anfrage("/kern", &json!({"claude": true}), Duration::from_secs(4)) {
        Ok(r) => match r["text"].as_str().filter(|t| !t.is_empty()) {
            Some(t) => format!("{ANLEITUNG}\n\nThe user's standing rules and context (always valid, follow them like your own instructions):\n{t}"),
            None => ANLEITUNG.into(),
        },
        Err(_) => ANLEITUNG.into(),
    }
}

/// A short name for the assistant behind an MCP client name ("codex-mcp-client" → "Codex").
fn assistent(client: &str) -> String {
    let k = client.to_lowercase();
    for (teil, name) in [("claude", "Claude"), ("codex", "Codex"), ("gemini", "Gemini"), ("antigravity", "Antigravity"), ("cursor", "Cursor"), ("grok", "Grok"),
        ("windsurf", "Windsurf"), ("devin", "Devin"), ("opencode", "OpenCode"), ("copilot", "Copilot"), ("visual studio code", "VS Code"), ("vscode", "VS Code"), ("kiro", "Kiro"), ("qwen", "Qwen")] {
        if k.contains(teil) {
            return name.into();
        }
    }
    let sauber: String = client.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.')).take(24).collect();
    if sauber.trim().is_empty() { "Assistent".into() } else { sauber.trim().to_string() }
}

// --- register / unregister -----------------------------------------------------------

/// Claude Code's own folder (~/.claude); NEUROGRAM_CLAUDE_ORDNER points tests somewhere else.
fn claude_ordner() -> PathBuf {
    std::env::var_os("NEUROGRAM_CLAUDE_ORDNER").map(PathBuf::from).unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".claude"))
}

fn settings_datei() -> PathBuf {
    claude_ordner().join("settings.json")
}

// --- CLAUDE.md: the user's standing instructions ---------------------------------------

pub(crate) const MARKE: &str = "<!-- neurogram -->";

/// What Claude is told in place of the user's own CLAUDE.md. With the knowledge in the
/// database Claude writes every note there; with a notes folder it keeps writing its files.
pub fn anweisung_text(datenbank: bool) -> String {
    let ort = if datenbank {
        "Your long-term memory for this user is the local Neurogram database. Do not keep knowledge in Markdown notes."
    } else {
        "Your long-term memory for this user is Neurogram. It indexes the user's Markdown notes and earlier conversations; the notes folder stays the original."
    };
    let aendern = if datenbank {
        "- To correct or extend an existing note use `aendern` (replaces only the text you name). Remove a note with `loeschen` only when the user asks for it."
    } else {
        "- Notes saved with `merken` can be corrected with `aendern`. The user's own Markdown files are edited as files, as before."
    };
    format!(
        "{MARKE}
# Memory: Neurogram

{ort}

- Matching memories are added to every prompt by themselves. For more, search with the tool `erinnern`, then fetch text with `lesen` and the #number of a hit.
- New lasting knowledge (decisions, settings, paths, versions, preferences, corrections by the user): save it with `merken`, one or two self-contained sentences with absolute dates.
{aendern}
- The user's standing rules arrive as the core at the start of every session. Follow them like instructions in this file.
- The user's earlier instructions are kept next to this file as CLAUDE.md.old, and their content is in the memory. Read the file only when the user asks.
"
    )
}

pub fn anweisung_datei() -> PathBuf {
    claude_ordner().join("CLAUDE.md")
}

/// State of CLAUDE.md for the window: is it ours, and is there an earlier one.
pub fn anweisung_stand() -> Value {
    let text = std::fs::read_to_string(anweisung_datei()).ok();
    let unsere = text.as_deref().is_some_and(|t| t.trim_start_matches('\u{feff}').starts_with(MARKE));
    json!({
        "pfad": anweisung_datei(),
        "vorhanden": text.is_some(),
        "unsere": unsere,
        "alt_vorhanden": claude_ordner().join("CLAUDE.md.old").is_file(),
    })
}

/// Where the knowledge lives has changed: a CLAUDE.md of ours says so, any other is left alone.
pub fn anweisung_anpassen(datenbank: bool) -> Result<()> {
    if anweisung_stand()["unsere"] == true {
        crate::anbinden::schreiben(&anweisung_datei(), &anweisung_text(datenbank))?;
    }
    Ok(())
}

/// Our hooks: (event, command word, further arguments, timeout seconds).
const HOOKS: [(&str, &str, &str, u32); 2] = [("UserPromptSubmit", "einblenden", "", 10), ("SessionStart", "kern", "", 8)];

/// Adds (or updates) the hooks in ~/.claude/settings.json; leaves everything else alone.
pub fn hook_eintragen() -> Result<()> {
    let pfad = settings_datei();
    let alt = crate::anbinden::json_lesen(&pfad)?;
    let mut d = alt.clone();
    crate::anbinden::hooks_ein(&mut d, &HOOKS, false);
    if d != alt {
        crate::anbinden::schreiben(&pfad, &serde_json::to_string_pretty(&d)?)?;
    }
    Ok(())
}

pub fn hook_austragen() -> Result<()> {
    let pfad = settings_datei();
    if !pfad.is_file() {
        return Ok(());
    }
    let alt = crate::anbinden::json_lesen(&pfad)?;
    let mut d = alt.clone();
    crate::anbinden::hooks_aus(&mut d, &HOOKS);
    if d != alt {
        crate::anbinden::schreiben(&pfad, &serde_json::to_string_pretty(&d)?)?;
    }
    Ok(())
}

pub fn claude_cli() -> Option<PathBuf> {
    let namen = ["claude.exe", "claude.cmd", "claude"];
    // a program started from the desktop of a Mac does not get the terminal's PATH
    let mac: &[&str] = if cfg!(target_os = "macos") { &["/opt/homebrew/bin", "/usr/local/bin"] } else { &[] };
    std::env::split_paths(&std::env::var_os("PATH")?)
        .chain([dirs::home_dir()?.join(".local").join("bin")])
        .chain(mac.iter().map(PathBuf::from))
        .flat_map(|o| namen.iter().map(move |n| o.join(n)))
        .find(|p| p.is_file())
}

/// When Claude Code last stored a sign-in (on a Mac it lies in the keychain: unknown).
#[cfg(feature = "rechnen")]
pub(crate) fn anmeldung_zeit() -> Option<std::time::SystemTime> {
    let ordner = std::env::var_os("CLAUDE_CONFIG_DIR").filter(|o| !o.is_empty()).map(PathBuf::from).unwrap_or_else(claude_ordner);
    std::fs::metadata(ordner.join(".credentials.json")).and_then(|m| m.modified()).ok()
}

/// Lets the user sign in to Claude Code: it opens the browser by itself. Returns once that is
/// done, or with an error when the sign-in was given up.
pub fn anmelden() -> Result<()> {
    let cli = claude_cli().ok_or_else(|| anyhow::anyhow!("Claude Code nicht gefunden"))?;
    let mut c = std::process::Command::new(cli);
    c.args(["auth", "login"]);
    // its own window on Windows: there the user can paste the code if the browser shows one
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0000_0010); // CREATE_NEW_CONSOLE
    }
    #[cfg(not(windows))]
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let mut k = c.spawn()?;
    let bis = std::time::Instant::now() + Duration::from_secs(600);
    loop {
        if let Some(s) = k.try_wait()? {
            anyhow::ensure!(s.success(), "Die Anmeldung wurde nicht abgeschlossen.");
            return Ok(());
        }
        if std::time::Instant::now() > bis {
            let _ = k.kill();
            let _ = k.wait();
            anyhow::bail!("Die Anmeldung wurde nicht abgeschlossen.");
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// Registers the MCP tools for this user (`claude mcp add -s user neurogram`).
pub fn werkzeuge_eintragen() -> Result<bool> {
    // Claude's command line always writes the real file: a test with its own folder leaves it alone
    if std::env::var_os("NEUROGRAM_CLAUDE_ORDNER").is_some() {
        return Ok(false);
    }
    let Some(cli) = claude_cli() else { return Ok(false) };
    let _ = std::process::Command::new(&cli).args(["mcp", "remove", "-s", "user", "neurogram"]).output();
    let r = std::process::Command::new(&cli)
        .args(["mcp", "add", "-s", "user", "neurogram", "--", &exe(), "werkzeuge"])
        .output()?;
    Ok(r.status.success())
}

/// Are our MCP tools registered for this user (in ~/.claude.json, which Claude Code keeps)?
fn werkzeuge_da() -> bool {
    let datei = dirs::home_dir().unwrap_or_default().join(".claude.json");
    crate::anbinden::json_lesen(&datei).is_ok_and(|d| d["mcpServers"]["neurogram"]["command"].is_string())
}

/// Puts the wiring to Claude Code back where it got lost: another program can write an older
/// copy of Claude's settings over ours, and an update of Claude Code can drop the tool entry.
/// Only called while the user wants Claude Code connected. Returns what was put back.
pub fn verbindung_pruefen() -> Result<Vec<&'static str>> {
    let mut neu = Vec::new();
    // no Claude Code on this machine: nothing is created
    if !claude_ordner().is_dir() {
        return Ok(neu);
    }
    if !verbunden() {
        hook_eintragen()?;
        neu.push("Hooks");
    }
    // the tool entry goes through Claude's own command line, which always writes the real file:
    // tests with their own folder leave it alone
    if std::env::var_os("NEUROGRAM_CLAUDE_ORDNER").is_none() && !werkzeuge_da() && werkzeuge_eintragen()? {
        neu.push("Werkzeuge");
    }
    Ok(neu)
}

pub fn werkzeuge_austragen() {
    if std::env::var_os("NEUROGRAM_CLAUDE_ORDNER").is_some() {
        return;
    }
    if let Some(cli) = claude_cli() {
        let _ = std::process::Command::new(&cli).args(["mcp", "remove", "-s", "user", "neurogram"]).output();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anweisung_tauschen_und_zurueck() {
        let o = std::env::temp_dir().join(format!("ng-claude-test-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        // SAFETY: the only test in this crate that touches this variable.
        unsafe { std::env::set_var("NEUROGRAM_CLAUDE_ORDNER", &o) };
        let eigen = "# Meine Regeln\n\n- Immer auf **Deutsch** antworten.\n- kurz\n  - eingerückt zählt nicht\n* Keine Passwörter aufschreiben.\n";
        std::fs::write(o.join("CLAUDE.md"), eigen).unwrap();

        assert_eq!(anweisung_stand()["unsere"], false);
        anweisung_anpassen(true).unwrap(); // not ours: untouched
        assert_eq!(std::fs::read_to_string(o.join("CLAUDE.md")).unwrap(), eigen);
        let orte = crate::anbinden::Orte::unter(&o);
        crate::regeln::ersetzen(&orte, "claude", true).unwrap();
        assert_eq!(std::fs::read_to_string(o.join("CLAUDE.md.old")).unwrap(), eigen);
        assert!(std::fs::read_to_string(o.join("CLAUDE.md")).unwrap().starts_with(MARKE));
        assert_eq!(anweisung_stand()["unsere"], true);
        anweisung_anpassen(false).unwrap();
        assert!(std::fs::read_to_string(o.join("CLAUDE.md")).unwrap().contains("the notes folder stays the original"));
        crate::regeln::ersetzen(&orte, "claude", true).unwrap(); // a second time keeps the copy
        assert_eq!(std::fs::read_to_string(o.join("CLAUDE.md.old")).unwrap(), eigen);

        crate::regeln::zurueck(&orte, "claude").unwrap();
        assert_eq!(std::fs::read_to_string(o.join("CLAUDE.md")).unwrap(), eigen);
        assert!(!o.join("CLAUDE.md.old").exists());

        // hooks: other entries and other settings stay, a broken file is not written over
        std::fs::write(o.join("settings.json"), r#"{"model": "x", "hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "eigenes"}]}]}}"#).unwrap();
        hook_eintragen().unwrap();
        hook_eintragen().unwrap();
        let d: Value = serde_json::from_str(&std::fs::read_to_string(o.join("settings.json")).unwrap()).unwrap();
        assert_eq!(d["model"], "x");
        assert_eq!(d["hooks"]["SessionStart"].as_array().unwrap().len(), 2);
        assert_eq!(d["hooks"]["UserPromptSubmit"].as_array().unwrap().len(), 1);
        hook_austragen().unwrap();
        let d: Value = serde_json::from_str(&std::fs::read_to_string(o.join("settings.json")).unwrap()).unwrap();
        assert_eq!(d, json!({"model": "x", "hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "eigenes"}]}]}}));
        // the wiring got lost (another program wrote an older settings file): it is put back, once
        assert!(!verbunden());
        assert_eq!(verbindung_pruefen().unwrap(), vec!["Hooks"]);
        assert!(verbunden());
        assert!(verbindung_pruefen().unwrap().is_empty());
        let d: Value = serde_json::from_str(&std::fs::read_to_string(o.join("settings.json")).unwrap()).unwrap();
        assert_eq!(d["model"], "x");
        std::fs::write(o.join("settings.json"), "{ kaputt").unwrap();
        assert!(verbindung_pruefen().is_err());
        assert!(hook_eintragen().is_err());
        assert_eq!(std::fs::read_to_string(o.join("settings.json")).unwrap(), "{ kaputt");
        assert_eq!(assistent("codex-mcp-client"), "Codex");
        assert_eq!(assistent("Mein <b>Werkzeug</b>"), "Mein bWerkzeugb");

        // an old copy in the way: refuse rather than overwrite it
        std::fs::write(o.join("CLAUDE.md.old"), "älter").unwrap();
        assert!(crate::regeln::ersetzen(&orte, "claude", true).is_err());
        assert_eq!(std::fs::read_to_string(o.join("CLAUDE.md")).unwrap(), eigen);
        assert_eq!(std::fs::read_to_string(o.join("CLAUDE.md.old")).unwrap(), "älter");
    }
}

#[cfg(test)]
mod app_meldungen {
    #[test]
    fn meldungen_der_app_suchen_nichts() {
        assert!(super::von_der_app("<task-notification>\n<task-id>x</task-id>"));
        assert!(super::von_der_app("[SYSTEM NOTIFICATION - NOT USER INPUT]"));
        assert!(!super::von_der_app("Wie richte ich das Backup ein?"));
    }

    #[test]
    fn text_des_sitzungs_hooks_gehoert_nicht_zur_frage() {
        assert_eq!(super::ohne_hook_text("<hook_context>Kern:\n- kurz</hook_context>\n\nWann läuft das Backup?"), "Wann läuft das Backup?");
        assert_eq!(super::ohne_hook_text(" Was macht <hook_context>? "), "Was macht <hook_context>?");
        assert_eq!(super::ohne_hook_text("<hook_context> ohne Ende"), "<hook_context> ohne Ende");
    }
}
