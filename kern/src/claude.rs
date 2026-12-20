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
    let frage = ereignis["prompt"].as_str().unwrap_or("").trim();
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
                "anzahl": {"type": "integer", "description": "Hits with text (default: the user's setting, usually 3); further good hits follow as title lines"},
                "zeichen": {"type": "integer", "description": "Characters per hit (default: the user's setting, usually 600)"},
                "ab": {"type": "integer", "default": 0, "description": "Skip this many hits (more results for the same question)"},
                "mit_chats": {"type": "boolean", "default": false, "description": "Also search old chat archives and earlier conversations with coding assistants"}
            }, "required": ["frage"]}
        },
        {
            "name": "lesen",
            "description": "More text for a hit, by its #number: the whole section (default), the section with its neighbours (umfeld), the whole note (notiz), or only the headings of the note with their #numbers (gliederung) to pick one part of a long note.",
            "inputSchema": {"type": "object", "properties": {
                "nr": {"type": "integer"},
                "umfang": {"type": "string", "enum": ["abschnitt", "umfeld", "notiz", "gliederung"], "default": "abschnitt"}
            }, "required": ["nr"]}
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
            let r = dienst::anfrage("/lesen", &json!({"nr": a["nr"], "umfang": s("umfang")}), Duration::from_secs(30))?;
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
                "instructions": "Long-term memory of the user (notes, rules, projects, earlier conversations). Before a task that may depend on earlier decisions, the user's preferences or their setup, look it up with erinnern (a plain question); it returns matching snippets with #numbers, and lesen(nr) gives more text for one of them. Save new lasting knowledge (decisions, settings, paths, versions, preferences, corrections by the user) with merken."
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

/// A short name for the assistant behind an MCP client name ("codex-mcp-client" → "Codex").
fn assistent(client: &str) -> String {
    let k = client.to_lowercase();
    for (teil, name) in [("claude", "Claude"), ("codex", "Codex"), ("gemini", "Gemini"), ("antigravity", "Antigravity"), ("cursor", "Cursor"), ("grok", "Grok"),
        ("windsurf", "Windsurf"), ("opencode", "OpenCode"), ("copilot", "Copilot"), ("visual studio code", "VS Code"), ("vscode", "VS Code"), ("kiro", "Kiro"), ("qwen", "Qwen")] {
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

const MARKE: &str = "<!-- neurogram -->";
/// What Claude is told once the knowledge lives in the database.
const ANWEISUNG: &str = "<!-- neurogram -->
# Memory: Neurogram

Your long-term memory for this user is the local Neurogram database. Do not keep knowledge in Markdown notes.

- Matching memories are added to every prompt by themselves. For more, search with the tool `erinnern`, then fetch text with `lesen` and the #number of a hit.
- New lasting knowledge (decisions, settings, paths, versions, preferences, corrections by the user): save it with `merken`, one or two self-contained sentences with absolute dates.
- To correct or extend an existing note use `aendern` (replaces only the text you name). Remove a note with `loeschen` only when the user asks for it.
- The user's standing rules arrive as the core at the start of every session. Follow them like instructions in this file.
- The user's earlier instructions are kept next to this file as CLAUDE.md.old. Read it only when the user asks.
";

pub fn anweisung_datei() -> PathBuf {
    claude_ordner().join("CLAUDE.md")
}

fn alt_datei() -> PathBuf {
    claude_ordner().join("CLAUDE.md.old")
}

/// State of CLAUDE.md for the window: is it ours, is there an earlier one, and the lines of
/// the user's own file that look like rules (candidates for the core).
pub fn anweisung_stand() -> Value {
    let text = std::fs::read_to_string(anweisung_datei()).ok();
    let unsere = text.as_deref().is_some_and(|t| t.trim_start_matches('\u{feff}').starts_with(MARKE));
    let mut regeln: Vec<String> = Vec::new();
    if let Some(t) = text.as_deref().filter(|_| !unsere) {
        for z in t.lines() {
            // top-level bullet points only: one rule each
            if let Some(r) = z.strip_prefix("- ").or_else(|| z.strip_prefix("* ")) {
                let r = r.replace("**", "").replace('`', "");
                let r = r.trim();
                if r.chars().count() >= 12 {
                    regeln.push(r.chars().take(400).collect());
                }
            }
        }
    }
    json!({
        "pfad": anweisung_datei(),
        "vorhanden": text.is_some(),
        "unsere": unsere,
        "alt_vorhanden": alt_datei().is_file(),
        "zeichen": text.as_deref().map(|t| t.chars().count()),
        "regeln": regeln,
    })
}

/// CLAUDE.md becomes CLAUDE.md.old, and a short instruction for Neurogram takes its place.
pub fn anweisung_ersetzen() -> Result<()> {
    let (datei, alt) = (anweisung_datei(), alt_datei());
    if let Ok(t) = std::fs::read_to_string(&datei) {
        if t.trim_start_matches('\u{feff}').starts_with(MARKE) {
            return Ok(()); // already ours
        }
        if alt.exists() {
            anyhow::bail!("Es gibt schon eine CLAUDE.md.old. Bitte zuerst ansehen und wegräumen: {}", alt.display());
        }
        std::fs::rename(&datei, &alt)?;
    }
    std::fs::create_dir_all(claude_ordner())?;
    std::fs::write(&datei, ANWEISUNG)?;
    Ok(())
}

/// The user's earlier CLAUDE.md comes back; ours goes.
pub fn anweisung_zurueck() -> Result<()> {
    let (datei, alt) = (anweisung_datei(), alt_datei());
    let unsere = std::fs::read_to_string(&datei).is_ok_and(|t| t.trim_start_matches('\u{feff}').starts_with(MARKE));
    if !unsere {
        return Ok(()); // the user wrote their own again: leave it
    }
    if alt.is_file() {
        std::fs::rename(&alt, &datei)?; // replaces ours
    } else {
        std::fs::remove_file(&datei)?;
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
    std::env::split_paths(&std::env::var_os("PATH")?)
        .chain([dirs::home_dir()?.join(".local").join("bin")])
        .flat_map(|o| namen.iter().map(move |n| o.join(n)))
        .find(|p| p.is_file())
}

/// Registers the MCP tools for this user (`claude mcp add -s user neurogram`).
pub fn werkzeuge_eintragen() -> Result<bool> {
    let Some(cli) = claude_cli() else { return Ok(false) };
    let _ = std::process::Command::new(&cli).args(["mcp", "remove", "-s", "user", "neurogram"]).output();
    let r = std::process::Command::new(&cli)
        .args(["mcp", "add", "-s", "user", "neurogram", "--", &exe(), "werkzeuge"])
        .output()?;
    Ok(r.status.success())
}

pub fn werkzeuge_austragen() {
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

        let s = anweisung_stand();
        assert_eq!(s["unsere"], false);
        assert_eq!(s["regeln"], json!(["Immer auf Deutsch antworten.", "Keine Passwörter aufschreiben."]));

        anweisung_ersetzen().unwrap();
        assert_eq!(std::fs::read_to_string(o.join("CLAUDE.md.old")).unwrap(), eigen);
        assert!(std::fs::read_to_string(o.join("CLAUDE.md")).unwrap().starts_with(MARKE));
        assert_eq!(anweisung_stand()["unsere"], true);
        anweisung_ersetzen().unwrap(); // a second time changes nothing
        assert_eq!(std::fs::read_to_string(o.join("CLAUDE.md.old")).unwrap(), eigen);

        anweisung_zurueck().unwrap();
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
        std::fs::write(o.join("settings.json"), "{ kaputt").unwrap();
        assert!(hook_eintragen().is_err());
        assert_eq!(std::fs::read_to_string(o.join("settings.json")).unwrap(), "{ kaputt");
        assert_eq!(assistent("codex-mcp-client"), "Codex");
        assert_eq!(assistent("Mein <b>Werkzeug</b>"), "Mein bWerkzeugb");

        // an old copy in the way: refuse rather than overwrite it
        std::fs::write(o.join("CLAUDE.md.old"), "älter").unwrap();
        assert!(anweisung_ersetzen().is_err());
        assert_eq!(std::fs::read_to_string(o.join("CLAUDE.md")).unwrap(), eigen);
        assert_eq!(std::fs::read_to_string(o.join("CLAUDE.md.old")).unwrap(), "älter");
    }
}
