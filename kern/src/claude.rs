//! Claude Code wiring: prompt hook (automatic memories), MCP tools, and (un)registering both.
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use serde_json::{Value, json};

use crate::client as dienst;
use crate::pfade::{self, Einstellungen};

fn exe() -> String {
    pfade::programm().join("ngr.exe").to_string_lossy().replace('\\', "/")
}

// --- hook ---------------------------------------------------------------------------

/// UserPromptSubmit hook: prints matching memories (only when the reranker is sure).
/// Never blocks the prompt: every error is swallowed.
pub fn einblenden() {
    if std::env::var_os("NEUROGRAM_AUS").is_some() {
        return; // the helper's own Claude runs
    }
    let mut roh = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut roh);
    let s = String::from_utf8_lossy(&roh);
    let ereignis: Value = serde_json::from_str(s.trim_start_matches('\u{feff}')).unwrap_or(json!({}));
    let frage = ereignis["prompt"].as_str().unwrap_or("").trim();
    if frage.split_whitespace().count() < 3 {
        return; // "Ja, gern", "mach weiter": nothing to look up
    }
    let frage: String = frage.chars().take(1000).collect();
    let e = Einstellungen::laden();
    if e.einblenden_anzahl == 0 {
        return;
    }
    let anf = json!({"frage": frage, "n": e.einblenden_anzahl, "max_zeichen": e.einblenden_zeichen, "min_punkte": e.einblenden_ab, "claude": true});
    match dienst::anfrage("/suche", &anf, Duration::from_secs(8)) {
        Ok(r) => {
            if let Some(t) = r["text"].as_str().filter(|t| !t.is_empty()) {
                let mut o = std::io::stdout().lock();
                let _ = writeln!(o, "Erinnerungen aus Neurogram (automatisch, nur Ausschnitte; mehr mit dem Werkzeug erinnern):\n{t}");
            }
        }
        Err(_) => {
            if !dienst::laeuft() {
                dienst::anstossen();
            }
        }
    }
}

/// SessionStart hook: the core (a few short facts) once at the start of every session.
pub fn kern() {
    if std::env::var_os("NEUROGRAM_AUS").is_some() || !Einstellungen::laden().kern_an {
        return;
    }
    let mut roh = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut roh);
    if let Ok(r) = dienst::anfrage("/kern", &json!({}), Duration::from_secs(5)) {
        if let Some(t) = r["text"].as_str().filter(|t| !t.is_empty()) {
            println!("Kern aus Neurogram (immer gültig):\n{t}");
        }
    } else if !dienst::laeuft() {
        dienst::anstossen();
    }
}

// --- MCP server (stdio, JSON-RPC 2.0, one message per line) ---------------------------

fn werkzeug_liste() -> Value {
    json!([
        {
            "name": "erinnern",
            "description": "Search the long-term memory (notes, rules, projects, earlier conversations). Returns only the best matching snippets (title › heading, date, text). Use before reading whole notes.",
            "inputSchema": {"type": "object", "properties": {
                "frage": {"type": "string", "description": "What to look up, in plain words"},
                "anzahl": {"type": "integer", "default": 3},
                "mit_chats": {"type": "boolean", "default": false, "description": "Also search old chat archives and Claude Code conversations"}
            }, "required": ["frage"]}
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
                "kern": {"type": "boolean", "default": false}
            }, "required": ["text"]}
        },
        {
            "name": "neu_einlesen",
            "description": "Read changed notes and conversations into the memory now (normally happens by itself every minute). alles_neu rebuilds everything; known vectors are reused.",
            "inputSchema": {"type": "object", "properties": {"alles_neu": {"type": "boolean", "default": false}}}
        }
    ])
}

fn werkzeug_rufen(name: &str, a: &Value) -> Result<String> {
    if !dienst::sicher_starten(Duration::from_secs(120)) {
        return Ok("Neurogram-Dienst startet nicht (siehe protokoll.log).".into());
    }
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    Ok(match name {
        "erinnern" => {
            let r = dienst::anfrage(
                "/suche",
                &json!({"frage": s("frage"), "n": a["anzahl"].as_u64().unwrap_or(3), "chats": a["mit_chats"].as_bool().unwrap_or(false), "claude": true}),
                Duration::from_secs(60),
            )?;
            r["text"].as_str().filter(|t| !t.is_empty()).unwrap_or("Nichts gefunden.").to_string()
        }
        "merken" => {
            let r = dienst::anfrage(
                "/merken",
                &json!({"titel": s("titel"), "text": s("text"), "bereich": s("bereich"), "kern": a["kern"].as_bool().unwrap_or(false), "herkunft": "Claude"}),
                Duration::from_secs(120),
            )?;
            if r["kern"].as_bool() == Some(true) {
                "Im Kern gespeichert.".into()
            } else if r["neu"].as_bool() == Some(true) {
                format!("Gemerkt (neu): {}", r["pfad"].as_str().unwrap_or(""))
            } else {
                format!("Gemerkt (ergänzt): {}", r["pfad"].as_str().unwrap_or(""))
            }
        }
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
    for zeile in stdin.lock().lines() {
        let zeile = zeile?;
        let Ok(m) = serde_json::from_str::<Value>(&zeile) else { continue };
        let Some(id) = m.get("id").cloned() else { continue }; // notification
        let methode = m["method"].as_str().unwrap_or("");
        let ergebnis = match methode {
            "initialize" => json!({
                "protocolVersion": m["params"]["protocolVersion"].as_str().unwrap_or("2025-06-18"),
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "neurogram", "version": dienst::VERSION},
                "instructions": "Long-term memory of the user (notes, rules, projects, earlier conversations). Use erinnern before reading whole notes; it returns only matching snippets."
            }),
            "ping" => json!({}),
            "tools/list" => json!({"tools": werkzeug_liste()}),
            "tools/call" => {
                let p = &m["params"];
                match werkzeug_rufen(p["name"].as_str().unwrap_or(""), &p["arguments"]) {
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

// --- register / unregister -----------------------------------------------------------

fn settings_datei() -> PathBuf {
    dirs::home_dir().unwrap_or_default().join(".claude").join("settings.json")
}

/// Our hooks: (event, command word, timeout seconds).
const HOOKS: [(&str, &str, u32); 2] = [("UserPromptSubmit", "einblenden", 10), ("SessionStart", "kern", 8)];

fn hook_befehl(wort: &str) -> String {
    format!("\"{}\" {wort}", exe())
}

fn ist_unser(befehl: &str, wort: &str) -> bool {
    befehl.contains(&format!("ngr.exe\" {wort}")) || befehl.contains(&format!("ngr\" {wort}"))
}

/// Adds (or updates) the hooks in ~/.claude/settings.json; leaves everything else alone.
pub fn hook_eintragen() -> Result<()> {
    let pfad = settings_datei();
    let mut d: Value = std::fs::read_to_string(&pfad).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!({}));
    if !d["hooks"].is_object() {
        d["hooks"] = json!({});
    }
    for (ereignis, wort, zeit) in HOOKS {
        let befehl = hook_befehl(wort);
        if !d["hooks"][ereignis].is_array() {
            d["hooks"][ereignis] = json!([]);
        }
        let liste = d["hooks"][ereignis].as_array_mut().unwrap();
        let mut gefunden = false;
        for g in liste.iter_mut() {
            if let Some(hs) = g["hooks"].as_array_mut() {
                for h in hs.iter_mut() {
                    if ist_unser(h["command"].as_str().unwrap_or(""), wort) {
                        h["command"] = befehl.clone().into();
                        gefunden = true;
                    }
                }
            }
        }
        if !gefunden {
            liste.push(json!({"hooks": [{"type": "command", "command": befehl, "timeout": zeit}]}));
        }
    }
    std::fs::create_dir_all(pfad.parent().unwrap())?;
    std::fs::write(&pfad, serde_json::to_string_pretty(&d)?)?;
    Ok(())
}

pub fn hook_austragen() -> Result<()> {
    let pfad = settings_datei();
    let Ok(s) = std::fs::read_to_string(&pfad) else { return Ok(()) };
    let mut d: Value = serde_json::from_str(&s)?;
    for (ereignis, wort, _) in HOOKS {
        if let Some(liste) = d["hooks"][ereignis].as_array_mut() {
            for g in liste.iter_mut() {
                if let Some(hs) = g["hooks"].as_array_mut() {
                    hs.retain(|h| !ist_unser(h["command"].as_str().unwrap_or(""), wort));
                }
            }
            liste.retain(|g| g["hooks"].as_array().is_some_and(|h| !h.is_empty()));
            if liste.is_empty() {
                d["hooks"].as_object_mut().unwrap().remove(ereignis);
            }
        }
    }
    if d["hooks"].as_object().is_some_and(|h| h.is_empty()) {
        d.as_object_mut().unwrap().remove("hooks");
    }
    std::fs::write(&pfad, serde_json::to_string_pretty(&d)?)?;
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
