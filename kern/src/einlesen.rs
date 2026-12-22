//! Import: Markdown notes (read-only) and Claude Code conversations into the database.
//!
//! Can run any time: unchanged files are skipped (modification time, then content hash),
//! changed files are re-chunked, vanished files are removed. Vectors are cached by text hash,
//! so re-chunking only computes vectors for text that is really new.
//! Chunking matches the earlier Python program exactly, so its vectors can be reused.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use regex::Regex;
use rusqlite::{Connection, OptionalExtension, params};

use crate::db::EIGEN;
use crate::ki::{codex_dateien, verlauf_dateien};
use crate::modell::{self, Einbetter, Netz, Takt};
use crate::pfade::{self, Einstellungen};

pub const VERLAUF_PRAEFIX: &str = "Claude-Code-Verlauf/";
pub const CODEX_PRAEFIX: &str = "Codex-Verlauf/";

/// A conversation with an assistant, whichever it was.
pub fn ist_verlauf(pfad: &str) -> bool {
    pfad.starts_with(VERLAUF_PRAEFIX) || pfad.starts_with(CODEX_PRAEFIX)
}

/// The same as a condition for the database.
pub fn verlauf_sql(spalte: &str) -> String {
    format!("({spalte} LIKE '{VERLAUF_PRAEFIX}%' OR {spalte} LIKE '{CODEX_PRAEFIX}%')")
}

/// An assistant's session is imported once it has been quiet this long (seconds).
const VERLAUF_RUHE: f64 = 600.0;
/// Files that hold no conversation, with their time of change: not read again every minute.
static OHNE_GESPRAECH: LazyLock<std::sync::Mutex<HashMap<PathBuf, u64>>> = LazyLock::new(Default::default);
const ABSCHNITT_MAX: usize = 1200;
const IGNORIEREN: [&str; 4] = [".obsidian", ".gedaechtnis", ".trash", ".neurogram"];

static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]").unwrap());
static UEBERSCHRIFT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,4})\s+(.*)$").unwrap());
static FRONTMATTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)\A---\n.*?\n---\n").unwrap());
static CODEBLOCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)```.*?```").unwrap());
static ABSATZ: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\n\s*\n").unwrap());
static IP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:10|172|192)\.\d{1,3}\.\d{1,3}\.\d{1,3}\b").unwrap());
static LXC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(LXC|VM|CT)\s?(\d{3})\b").unwrap());
static ALIAS_ZEICHEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[*`→|]").unwrap());

fn hash(s: &str) -> String {
    sha1_smol::Sha1::from(s).hexdigest()
}

fn zeichen(s: &str) -> usize {
    s.chars().count()
}

fn bis(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

fn ab(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[i..],
        None => "",
    }
}

/// Text file as Python's read_text: lossy UTF-8, universal newlines.
fn lesen_text(p: &Path) -> Result<String> {
    let b = std::fs::read(p)?;
    let s = String::from_utf8_lossy(&b);
    let s = s.strip_prefix('\u{feff}').unwrap_or(&s);
    Ok(s.replace("\r\n", "\n").replace('\r', "\n"))
}

fn mtime(p: &Path) -> f64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

fn datum_von(sek: f64) -> String {
    chrono::DateTime::from_timestamp(sek as i64, 0)
        .map(|d| d.with_timezone(&chrono::Local).format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

/// Splits a Markdown text into (heading, chunk) pairs.
pub fn zerlegen(text: &str, art: &str) -> Vec<(String, String)> {
    let mut text = FRONTMATTER.replace(&text.replace("\r\n", "\n"), "").into_owned();
    if art == "chat" {
        text = CODEBLOCK.replace_all(&text, "[Code]").into_owned(); // code dumps in old chats are noise
    }
    let mut teile: Vec<(String, String)> = Vec::new();
    let mut ue = String::new();
    let mut puffer: Vec<&str> = Vec::new();
    let flush = |teile: &mut Vec<(String, String)>, ue: &str, puffer: &mut Vec<&str>| {
        let block = puffer.join("\n");
        let block = block.trim();
        if !block.is_empty() {
            teile.push((ue.to_string(), block.to_string()));
        }
        puffer.clear();
    };
    for zeile in text.split('\n') {
        if let Some(m) = UEBERSCHRIFT.captures(zeile) {
            flush(&mut teile, &ue, &mut puffer);
            ue = m[2].trim().to_string();
            continue;
        }
        puffer.push(zeile);
    }
    flush(&mut teile, &ue, &mut puffer);

    // Long sections: cut at paragraph boundaries.
    let mut erg = Vec::new();
    for (ue, block) in teile {
        if zeichen(&block) <= ABSCHNITT_MAX {
            erg.push((ue, block));
            continue;
        }
        let mut stueck = String::new();
        for absatz in ABSATZ.split(&block) {
            let mut absatz = absatz.to_string();
            while zeichen(&absatz) > ABSCHNITT_MAX {
                if !stueck.is_empty() {
                    erg.push((ue.clone(), stueck.trim().to_string()));
                    stueck.clear();
                }
                erg.push((ue.clone(), bis(&absatz, ABSCHNITT_MAX).to_string()));
                absatz = ab(&absatz, ABSCHNITT_MAX).to_string();
            }
            if zeichen(&stueck) + zeichen(&absatz) > ABSCHNITT_MAX && !stueck.is_empty() {
                erg.push((ue.clone(), stueck.trim().to_string()));
                stueck.clear();
            }
            stueck.push_str(&absatz);
            stueck.push_str("\n\n");
        }
        if !stueck.trim().is_empty() {
            erg.push((ue.clone(), stueck.trim().to_string()));
        }
    }
    erg.into_iter().filter(|(_, t)| zeichen(t) > 15).collect()
}

// --- Claude Code conversations --------------------------------------------------------

/// Opening tag of a block that is dropped with its content (closing tag searched by hand:
/// the regex crate has no backreferences, and fancy-regex hits its backtrack limit on long chats).
static TAG_AUF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"<(system-reminder|command-[\w-]+|local-command-[\w-]+|task-notification|ide_[\w-]+|user-prompt-submit-hook|bash-[\w-]+|agent-message)[^>]*>").unwrap()
});
static TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"</?[a-zA-Z][\w-]*(?:\s[^>]*)?>").unwrap());
static GEHEIM: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?-----END [A-Z ]*PRIVATE KEY-----",
        r"\b(?:sk|pk|rk)-[A-Za-z0-9_-]{16,}",
        r"\b(?:ghp|gho|ghs|ghu|github_pat|glpat|hf|xox[abprs])[_-][A-Za-z0-9_-]{16,}",
        r"\bAKIA[0-9A-Z]{16}\b",
        r"\beyJ[\w-]{8,}\.[\w-]{8,}\.[\w-]{8,}",
        r"\b[A-Fa-f0-9]{40,}\b",
    ]
    .iter()
    .map(|m| Regex::new(m).unwrap())
    .collect()
});
/// Long mixed strings (digit + upper + lower): typical generated keys.
static GEMISCHT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[A-Za-z0-9+/_-]{32,}={0,2}").unwrap());
static SCHLUESSEL_WERT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)\b(passw(?:or)?t|password|passwd|pwd|kennwort|token|secret|api[_-]?key|apikey|schl(?:ü|ue)ssel|auth)(\s*[:=]\s*|\s+(?:ist|lautet|is)\s+)(\[entfernt\]|"[^"]+"|'[^']+'|\S+)"#,
    )
    .unwrap()
});

/// Replaces anything that looks like a secret (keys, tokens, passwords) before it is stored.
pub fn geheimnisse_entfernen(text: &str) -> String {
    let mut t = text.to_string();
    for m in GEHEIM.iter() {
        t = m.replace_all(&t, "[entfernt]").into_owned();
    }
    t = GEMISCHT
        .replace_all(&t, |c: &regex::Captures| {
            let w = &c[0];
            // a path or link like "Web-Apps/Pixel-Canvas/2024-12-01" is made of short parts: keep it
            let pfad = w.contains('/') && w.split('/').all(|s| s.len() < 24);
            let gemischt = !pfad && w.bytes().any(|b| b.is_ascii_digit()) && w.bytes().any(|b| b.is_ascii_uppercase()) && w.bytes().any(|b| b.is_ascii_lowercase());
            if gemischt { "[entfernt]".to_string() } else { w.to_string() }
        })
        .into_owned();
    SCHLUESSEL_WERT.replace_all(&t, "${1}${2}[entfernt]").into_owned()
}

fn text_aus(inhalt: &serde_json::Value) -> String {
    match inhalt {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(a) => a
            .iter()
            .filter(|b| b["type"] == "text")
            .map(|b| b["text"].as_str().unwrap_or(""))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

fn saeubern(text: &str) -> String {
    let mut t = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = TAG_AUF.captures(rest) {
        let m = c.get(0).unwrap();
        let ende = format!("</{}>", &c[1]);
        match rest[m.end()..].find(&ende) {
            Some(i) => {
                t.push_str(&rest[..m.start()]);
                rest = &rest[m.end() + i + ende.len()..];
            }
            None => {
                t.push_str(&rest[..m.end()]);
                rest = &rest[m.end()..];
            }
        }
    }
    t.push_str(rest);
    TAGS.replace_all(&t, "").trim().to_string()
}

/// The user's own words in a message to Codex. Its editor extension puts what is open in the
/// editor in front of them; instructions and surroundings come as messages of their own.
fn codex_frage(text: &str) -> &str {
    const ANFRAGE: &str = "## My request for Codex:";
    let t = text.trim();
    if let Some((davor, frage)) = t.split_once(ANFRAGE) {
        if davor.trim_start().starts_with("# Context from my IDE setup") {
            return frage.trim();
        }
    }
    if t.starts_with("# AGENTS.md instructions") || t.starts_with("<environment_context>") || t.starts_with("<user_instructions>") { "" } else { t }
}

/// A conversation of Codex in the same form as one of Claude Code.
///
/// Codex writes what was said twice: as it went to the model, mixed with instructions, and as
/// events for the window. The user's words are taken from the events, whose form changed over
/// time; only the oldest files have none.
pub fn codex_lesen(pfad: &Path, nutzer: &str) -> Option<(String, String, String)> {
    let roh = std::fs::read(pfad).ok()?;
    let roh = String::from_utf8_lossy(&roh);
    // (time, from an event, by the user, text)
    let mut alle: Vec<(String, bool, bool, String)> = Vec::new();
    for zeile in roh.lines() {
        // most lines are tool output and settings: not even parsed
        if !["session_meta", "\"UserMessage\"", "\"user_message\"", "\"message\""].iter().any(|w| zeile.contains(w)) {
            continue;
        }
        let Ok(d) = serde_json::from_str::<serde_json::Value>(zeile) else { continue };
        let p = &d["payload"];
        let (ereignis, nutzer_sagt, text) = match (d["type"].as_str().unwrap_or(""), p["type"].as_str().unwrap_or("")) {
            ("session_meta", _) => {
                // helpers Codex started itself are internal, and our own runs are never read back in
                let eigener = p["cwd"].as_str().is_some_and(|c| Path::new(c) == pfade::helfer_ordner());
                if alle.is_empty() && (eigener || p["source"].get("subagent").is_some() || p["thread_source"] == "subagent") {
                    return None;
                }
                continue;
            }
            ("event_msg", "user_message") => (true, true, p["message"].as_str().unwrap_or("").to_string()),
            ("event_msg", "item_completed") if p["item"]["type"] == "UserMessage" => (true, true, codex_text(&p["item"]["content"])),
            ("response_item", "message") if p["role"] == "user" => (false, true, codex_text(&p["content"])),
            ("response_item", "message") if p["role"] == "assistant" => (false, false, codex_text(&p["content"])),
            _ => continue,
        };
        let text = if nutzer_sagt { codex_frage(&text).to_string() } else { text.trim().to_string() };
        if !text.is_empty() {
            alle.push((d["timestamp"].as_str().unwrap_or("").chars().take(16).collect::<String>().replace('T', " "), ereignis, nutzer_sagt, text));
        }
    }
    let ereignisse = alle.iter().any(|(_, e, n, _)| *e && *n);
    let mut nachrichten: Vec<(bool, String, String)> = Vec::new();
    for (zeit, ereignis, vom_nutzer, text) in alle {
        // the same message can stand there in two forms of event, one right after the other
        let doppelt = nachrichten.last().is_some_and(|(n, _, t)| *n == vom_nutzer && *t == text);
        if !doppelt && (!vom_nutzer || ereignis == ereignisse) {
            nachrichten.push((vom_nutzer, zeit, text));
        }
    }
    let titel = nachrichten.iter().find(|(n, ..)| *n)?.2.split_whitespace().collect::<Vec<_>>().join(" ");
    let titel = geheimnisse_entfernen(bis(&titel, 70));
    let datum: String = nachrichten.first().map(|(_, z, _)| z.chars().take(10).collect()).filter(|d: &String| !d.is_empty()).unwrap_or_else(|| datum_von(mtime(pfad)));
    let md = nachrichten
        .iter()
        .map(|(n, zeit, t)| format!("## {} · {zeit}\n\n{}", if *n { nutzer } else { "Codex" }, geheimnisse_entfernen(t)))
        .collect::<Vec<_>>()
        .join("\n\n");
    Some((format!("{datum} {titel}"), datum, md))
}

fn codex_text(inhalt: &serde_json::Value) -> String {
    let teile = inhalt.as_array().map(Vec::as_slice).unwrap_or_default();
    teile.iter().filter_map(|t| t["text"].as_str()).filter(|t| !codex_frage(t).is_empty()).collect::<Vec<_>>().join("\n")
}

/// (title, date, markdown) of a session, or None if it holds no real conversation.
pub fn verlauf_lesen(pfad: &Path, nutzer: &str) -> Option<(String, String, String)> {
    let roh = std::fs::read(pfad).ok()?;
    let roh = String::from_utf8_lossy(&roh);
    let (mut titel, mut erstes): (Option<String>, Option<String>) = (None, None);
    let mut nachrichten: Vec<(bool, String)> = Vec::new();
    for zeile in roh.lines() {
        let Ok(d) = serde_json::from_str::<serde_json::Value>(zeile) else { continue };
        let typ = d["type"].as_str().unwrap_or("");
        if typ == "custom-title" {
            if let Some(t) = d["customTitle"].as_str().filter(|t| !t.is_empty()) {
                titel = Some(t.to_string());
            }
            continue;
        }
        if (typ != "user" && typ != "assistant") || d["isSidechain"].as_bool() == Some(true) || d["isMeta"].as_bool() == Some(true) {
            continue;
        }
        let text = saeubern(&text_aus(&d["message"]["content"]));
        if text.is_empty() {
            continue;
        }
        let zeit: String = d["timestamp"].as_str().unwrap_or("").chars().take(16).collect::<String>().replace('T', " ");
        if erstes.as_deref().is_none_or(str::is_empty) {
            erstes = Some(zeit.clone());
        }
        let wer = if typ == "user" { nutzer } else { "Claude" };
        nachrichten.push((typ == "user", format!("## {wer} · {zeit}\n\n{}", geheimnisse_entfernen(&text))));
    }
    let erste_frage = nachrichten.iter().find(|(u, _)| *u)?;
    let titel = titel.unwrap_or_else(|| {
        let t = erste_frage.1.split_once("\n\n").map(|x| x.1).unwrap_or("");
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
        bis(&t, 70).to_string()
    });
    let datum: String = erstes
        .filter(|e| !e.is_empty())
        .unwrap_or_else(|| datum_von(mtime(pfad)))
        .chars()
        .take(10)
        .collect();
    let md = nachrichten.into_iter().map(|(_, n)| n).collect::<Vec<_>>().join("\n\n");
    Some((format!("{datum} {titel}"), datum, md))
}

// --- graph helpers -------------------------------------------------------------------

fn ding(con: &Connection, name: &str, typ: &str, quelle: Option<i64>) -> Result<i64> {
    if let Some(id) = con.query_row("SELECT id FROM dinge WHERE name=?1", [name], |r| r.get::<_, i64>(0)).optional()? {
        if let Some(q) = quelle {
            con.execute("UPDATE dinge SET typ=?1, quelle_id=?2 WHERE id=?3", params![typ, q, id])?;
        }
        return Ok(id);
    }
    con.execute("INSERT INTO dinge(name, typ, quelle_id) VALUES (?1,?2,?3)", params![name, typ, quelle])?;
    Ok(con.last_insert_rowid())
}

fn bauteile(con: &Connection, ding_id: i64, abschnitt: i64, text: &str, datum: &str) -> Result<()> {
    let mut gesehen: HashSet<(String, String)> = HashSet::new();
    for m in IP.find_iter(text) {
        gesehen.insert(("ip".into(), m.as_str().into()));
    }
    for c in LXC.captures_iter(text) {
        gesehen.insert((c[1].to_lowercase(), c[2].to_string()));
    }
    for (e, w) in gesehen {
        con.execute(
            "INSERT INTO bauteile(ding_id, eigenschaft, wert, abschnitt_id, gueltig_ab) VALUES (?1,?2,?3,?4,?5)",
            params![ding_id, e, w, abschnitt, datum],
        )?;
    }
    Ok(())
}

/// Index note: every line with [[links]] gives the text before them as an alias.
fn stichwortverzeichnis(con: &Connection, e: &Einstellungen) -> Result<usize> {
    // the index note: from the folder, or from the knowledge file once that is the original
    let text = if e.in_datenbank() {
        con.query_row("SELECT inhalt FROM quellen WHERE pfad='Stichwortverzeichnis.md'", [], |r| r.get::<_, Option<String>>(0)).optional()?.flatten()
    } else {
        e.notizen.as_ref().and_then(|n| lesen_text(&n.join("Stichwortverzeichnis.md")).ok())
    };
    let Some(text) = text else { return Ok(0) };
    let mut n = 0;
    for zeile in text.lines() {
        let ziele: Vec<String> = LINK.captures_iter(zeile).map(|c| c[1].trim().to_string()).collect();
        if ziele.is_empty() || zeile.starts_with("Begriff") || zeile.contains("Zurück zu") {
            continue;
        }
        let vorne = if zeile.starts_with('|') {
            zeile.split('|').skip(1).take(2).collect::<Vec<_>>().join(" ")
        } else {
            zeile.split("[[").next().unwrap_or("").to_string()
        };
        let vorne = ALIAS_ZEICHEN.replace_all(&vorne, " ");
        let vorne = vorne.trim_matches(|c| matches!(c, ' ' | '-' | ',' | ':'));
        if vorne.is_empty() {
            continue;
        }
        for z in ziele {
            let id = ding(con, &z, "notiz", None)?;
            con.execute("INSERT OR IGNORE INTO aliase(alias, ding_id) VALUES (?1,?2)", params![bis(vorne, 300), id])?;
            n += 1;
        }
    }
    Ok(n)
}

fn quelle_loeschen(con: &Connection, qid: i64) -> Result<()> {
    con.execute("DELETE FROM abschnitte_fts WHERE rowid IN (SELECT id FROM abschnitte WHERE quelle_id=?1)", [qid])?;
    con.execute("DELETE FROM quellen WHERE id=?1", [qid])?;
    Ok(())
}

// --- import --------------------------------------------------------------------------

#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct Ergebnis {
    pub neu: usize,
    pub gleich: usize,
    pub entfernt: usize,
    pub vektoren: usize,
    /// Sections still without a vector: the run stopped early (`Rechner::halt`).
    pub offen: usize,
}

/// Progress for the window: (text, done, total).
pub type Melden<'a> = &'a dyn Fn(&str, usize, usize);

/// Which files to read: (path, stored name, kind).
fn quellen_liste(e: &Einstellungen) -> (Vec<(PathBuf, String, &'static str)>, bool) {
    let mut v = Vec::new();
    let mut notizen_ok = true;
    if e.in_datenbank() {
        notizen_ok = false; // the knowledge file is the original: keep every note, read no folder
    } else if let Some(n) = &e.notizen {
        if n.is_dir() {
            let it = walkdir::WalkDir::new(n).into_iter().filter_entry(|d| {
                !(d.file_type().is_dir() && IGNORIEREN.contains(&d.file_name().to_string_lossy().as_ref()))
            });
            for d in it.flatten() {
                let p = d.path();
                if !d.file_type().is_file() || p.extension().is_none_or(|x| x != "md") {
                    continue;
                }
                let Ok(rel) = p.strip_prefix(n) else { continue };
                let rel = rel.to_string_lossy().replace('\\', "/");
                let oben = rel.split('/').next().unwrap_or("");
                let art = if rel.contains('/') && e.chat_ordner.iter().any(|c| c == oben) { "chat" } else { "wissen" };
                v.push((p.to_path_buf(), rel, art));
            }
        } else {
            notizen_ok = false; // folder offline (e.g. network drive): keep what we have
        }
    }
    if e.verlaeufe {
        for p in verlauf_dateien() {
            let name = format!("{VERLAUF_PRAEFIX}{}", p.file_stem().unwrap_or_default().to_string_lossy());
            v.push((p, name, "verlauf"));
        }
    }
    if e.verlaeufe_codex {
        for p in codex_dateien() {
            let name = format!("{CODEX_PRAEFIX}{}", p.file_stem().unwrap_or_default().to_string_lossy());
            v.push((p, name, "codex"));
        }
    }
    (v, notizen_ok)
}

pub struct Rechner<'a> {
    pub modelle: PathBuf,
    /// Search model folder name; "" = keywords only (no vectors), FERN = behind an address.
    pub modell: String,
    /// Key the vectors are stored under (`Einstellungen::vektor_id`).
    pub id: String,
    pub gpu: bool,
    /// The running service's loaded model: reused for small batches.
    pub abfrage: Option<&'a Einbetter>,
    /// How hard reading in may work the machine.
    pub takt: Takt,
    /// Most sections to do in this run, the newest notes first.
    pub hoechstens: usize,
    /// Sections done in earlier runs of the same job (for the progress).
    pub schon: usize,
    /// Asked after every batch: stop here and go on with the next run?
    pub halt: &'a dyn Fn() -> bool,
}

/// Writes one document (full text for reading, chunks for searching, links for the graph).
#[allow(clippy::too_many_arguments)]
fn quelle_schreiben(con: &Connection, rel: &str, art: &str, titel: &str, datum: &str, roh: &str, h: &str, jetzt: &str, mt: f64) -> Result<i64> {
    con.execute(
        "INSERT INTO quellen(pfad, art, titel, hash, geaendert, importiert, mtime, inhalt) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![rel, art, titel, h, datum, jetzt, mt, geheimnisse_entfernen(roh)],
    )?;
    let qid = con.last_insert_rowid();
    // Chats stay out of the graph: their titles could clash with note names.
    let ding_id = if art == "wissen" { Some(ding(con, titel, "notiz", Some(qid))?) } else { None };
    for (nr, (ue, text)) in zerlegen(roh, art).into_iter().enumerate() {
        let ah = hash(&format!("{titel}\n{ue}\n{text}"));
        con.execute(
            "INSERT INTO abschnitte(quelle_id, nr, ueberschrift, text, hash) VALUES (?1,?2,?3,?4,?5)",
            params![qid, nr as i64, ue, text, ah],
        )?;
        let aid = con.last_insert_rowid();
        con.execute("INSERT INTO abschnitte_fts(rowid, titel, ueberschrift, text) VALUES (?1,?2,?3,?4)", params![aid, titel, ue, text])?;
        if let Some(d) = ding_id {
            bauteile(con, d, aid, &text, datum)?;
        }
    }
    if let Some(d) = ding_id {
        for zeile in roh.lines() {
            let ziele: Vec<String> = LINK.captures_iter(zeile).map(|c| c[1].trim().to_string()).collect();
            if ziele.is_empty() {
                continue;
            }
            let vart = if zeile.trim_start().to_lowercase().starts_with("gehört zu") { "gehoert_zu" } else { "link" };
            for z in ziele {
                let zid = ding(con, &z, "notiz", None)?;
                if zid != d {
                    con.execute(
                        "INSERT INTO verbindungen(von, nach, art, gueltig_ab, quelle_id) VALUES (?1,?2,?3,?4,?5)",
                        params![d, zid, vart, datum, qid],
                    )?;
                }
            }
        }
    }
    Ok(qid)
}

pub fn importieren(con: &Connection, e: &Einstellungen, r: &Rechner, alles_neu: bool, melden: Melden) -> Result<Ergebnis> {
    let t0 = Instant::now();
    if alles_neu {
        melden("Alles neu: alte Einträge werden geleert (Vektoren bleiben).", 0, 0);
        // Own documents (merken, cards) have no file behind them: they stay.
        con.execute_batch(
            "DELETE FROM abschnitte_fts WHERE rowid IN (SELECT a.id FROM abschnitte a JOIN quellen q ON q.id=a.quelle_id WHERE q.pfad NOT LIKE 'neurogram/%');
             DELETE FROM quellen WHERE pfad NOT LIKE 'neurogram/%';
             DELETE FROM aliase;
             DELETE FROM dinge WHERE quelle_id IS NULL AND id NOT IN (SELECT nach FROM verbindungen);",
        )?;
    }
    let mut vorhanden: HashMap<String, (i64, String, f64)> = HashMap::new();
    {
        // Rows from 0.1 have no full text yet: mtime -1 makes them be read once more.
        let mut st = con.prepare("SELECT id, pfad, hash, CASE WHEN inhalt IS NULL THEN -1 ELSE coalesce(mtime, 0) END FROM quellen")?;
        for z in st.query_map([], |r| Ok((r.get::<_, String>(1)?, (r.get(0)?, r.get(2)?, r.get(3)?))))? {
            let (p, v) = z?;
            vorhanden.insert(p, v);
        }
    }
    let nutzer = whoami();
    let (liste, notizen_ok) = quellen_liste(e);
    let gesamt = liste.len();
    let jetzt_s = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    let jetzt = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    let mut gesehen: HashSet<String> = HashSet::new();
    let (mut neu_n, mut gleich_n) = (0usize, 0usize);
    melden(&format!("Dateien prüfen: 0 von {gesamt}"), 0, gesamt);
    let mut zuletzt = Instant::now();
    con.execute_batch("BEGIN")?;
    for (i, (p, rel, quelle_art)) in liste.iter().enumerate() {
        if zuletzt.elapsed().as_millis() >= 500 {
            zuletzt = Instant::now();
            melden(&format!("Dateien prüfen: {} von {gesamt} ({neu_n} neu)", i + 1), i + 1, gesamt);
        }
        gesehen.insert(rel.clone());
        let mt = mtime(p);
        if vorhanden.get(rel).is_some_and(|v| v.2 == mt) {
            gleich_n += 1; // untouched: not even read
            continue;
        }
        let (titel, datum, roh) = if matches!(*quelle_art, "verlauf" | "codex") {
            if jetzt_s - mt < VERLAUF_RUHE {
                continue; // session still running: wait until it is quiet
            }
            if OHNE_GESPRAECH.lock().unwrap().get(p) == Some(&mt.to_bits()) {
                continue;
            }
            match if *quelle_art == "codex" { codex_lesen(p, &nutzer) } else { verlauf_lesen(p, &nutzer) } {
                Some(x) => x,
                None => {
                    OHNE_GESPRAECH.lock().unwrap().insert(p.clone(), mt.to_bits());
                    continue;
                }
            }
        } else {
            let Ok(roh) = lesen_text(p) else { continue };
            (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), datum_von(mt), roh)
        };
        let h = hash(&roh);
        if let Some(v) = vorhanden.get(rel) {
            if v.1 == h && v.2 >= 0.0 {
                con.execute("UPDATE quellen SET mtime=?1 WHERE id=?2", params![mt, v.0])?;
                gleich_n += 1;
                continue;
            }
            quelle_loeschen(con, v.0)?;
        }
        let art = if *quelle_art == "wissen" { "wissen" } else { "chat" };
        quelle_schreiben(con, rel, art, &titel, &datum, &roh, &h, &jetzt, mt)?;
        neu_n += 1;
        if neu_n % 200 == 0 {
            con.execute_batch("COMMIT; BEGIN")?;
        }
    }
    // Files that are gone (or whose source was switched off).
    let weg: Vec<i64> = vorhanden
        .iter()
        .filter(|(p, _)| !p.starts_with(EIGEN) && !gesehen.contains(*p) && (notizen_ok || ist_verlauf(p)))
        .map(|(_, v)| v.0)
        .collect();
    for q in &weg {
        quelle_loeschen(con, *q)?;
    }
    let geaendert = neu_n > 0 || !weg.is_empty() || alles_neu;
    if geaendert {
        con.execute("DELETE FROM aliase", [])?;
        stichwortverzeichnis(con, e)?;
    }
    con.execute_batch("COMMIT")?;
    if !geaendert {
        // Nothing new to read, but a newly chosen search model may still lack vectors.
        let (vek, offen) = vektoren_berechnen(con, r, melden)?;
        return Ok(Ergebnis { gleich: gleich_n, vektoren: vek, offen, ..Default::default() });
    }
    melden(&format!("Dateien: {neu_n} neu oder geändert, {gleich_n} unverändert, {} entfernt", weg.len()), gesamt, gesamt);
    let (vek, offen) = vektoren_berechnen(con, r, melden)?;
    con.execute("INSERT OR REPLACE INTO meta VALUES ('letzter_import', ?1)", [&jetzt])?;
    if offen == 0 {
        melden(&format!("Fertig in {} s ({vek} neue Vektoren)", t0.elapsed().as_secs()), 1, 1);
    }
    Ok(Ergebnis { neu: neu_n, gleich: gleich_n, entfernt: weg.len(), vektoren: vek, offen })
}

fn whoami() -> String {
    std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "Nutzer".into())
}

/// One index card per note: what it is about, in a few lines. A question that describes a thing
/// without naming it ("my server") fits the card where no single section fits.
fn karte_text(con: &Connection, qid: i64, titel: &str, pfad: &str) -> Result<String> {
    let ordner = pfad.rsplit_once('/').map(|x| x.0).unwrap_or("");
    let (mut ue, mut anfang): (Vec<String>, String) = (Vec::new(), String::new());
    let mut st = con.prepare_cached("SELECT ueberschrift, text FROM abschnitte WHERE quelle_id=?1 ORDER BY nr")?;
    for z in st.query_map([qid], |r| Ok((r.get::<_, Option<String>>(0)?, r.get::<_, String>(1)?)))? {
        let (u, t) = z?;
        if let Some(u) = u.filter(|u| !u.is_empty()) {
            if !ue.contains(&u) && ue.len() < 24 {
                ue.push(u);
            }
        }
        let frei = 500usize.saturating_sub(zeichen(&anfang));
        if frei > 0 {
            anfang.push_str(bis(&t, frei));
            anfang.push(' ');
        }
    }
    let mut st = con.prepare_cached("SELECT al.alias FROM aliase al JOIN dinge d ON d.id=al.ding_id WHERE d.quelle_id=?1 ORDER BY al.alias LIMIT 8")?;
    let al: Vec<String> = st.query_map([qid], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(format!("{titel} ({ordner})\n{}\n{}\n{}", al.join("; "), ue.join("; "), anfang.trim()))
}

/// Text that still needs a vector: rank (the smallest comes first), hash, text.
type Fehlend = (i64, String, String);

/// Notes before chats, new ones before old ones.
fn rang(qid: i64, wissen: bool) -> i64 {
    if wissen { -qid } else { i64::MAX / 2 - qid }
}

/// Brings the index cards up to date; returns those that still need a vector.
fn karten(con: &Connection, modell_id: &str) -> Result<Vec<Fehlend>> {
    let quellen: Vec<(i64, String, String, Option<String>)> = {
        let mut st = con.prepare("SELECT id, titel, pfad, karte FROM quellen WHERE art='wissen'")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?
    };
    let mut fehlt = Vec::new();
    for (id, titel, pfad, alt) in quellen {
        let t = karte_text(con, id, &titel, &pfad)?;
        let h = hash(&format!("karte\n{t}"));
        if alt.as_deref() != Some(h.as_str()) {
            con.execute("UPDATE quellen SET karte=?1 WHERE id=?2", params![h, id])?;
        }
        let da = con.query_row("SELECT 1 FROM vektoren WHERE hash=?1 AND modell=?2", params![h, modell_id], |_| Ok(())).optional()?.is_some();
        if !da {
            fehlt.push((rang(id, true), h, t));
        }
    }
    Ok(fehlt)
}

/// Embeds every chunk whose text hash has no vector yet; returns how many were done and how
/// many are left because the run was to stop (`Rechner::hoechstens`, `Rechner::halt`).
/// GPU: chunks are grouped by token length into fixed shapes (32x128, 16x256, 8x512); each
/// group gets its own session for the time it runs. Small batches reuse the query session.
pub fn vektoren_berechnen(con: &Connection, r: &Rechner, melden: Melden) -> Result<(usize, usize)> {
    if r.modell.is_empty() {
        return Ok((0, 0)); // keywords only
    }
    let modell_id = r.id.clone();
    let mut fehlend: Vec<Fehlend> = {
        let mut st = con.prepare(
            "SELECT a.hash, q.titel, a.ueberschrift, a.text, max(q.id), q.art FROM abschnitte a JOIN quellen q ON q.id=a.quelle_id
             WHERE a.hash NOT IN (SELECT hash FROM vektoren WHERE modell=?1) GROUP BY a.hash",
        )?;
        st.query_map([&modell_id], |z| {
            let t: String = z.get(1)?;
            let u: Option<String> = z.get(2)?;
            let x: String = z.get(3)?;
            let rang = rang(z.get(4)?, z.get::<_, String>(5)? == "wissen");
            Ok((rang, z.get::<_, String>(0)?, format!("{t} › {}\n{x}", u.unwrap_or_default())))
        })?
        .collect::<rusqlite::Result<_>>()?
    };
    fehlend.extend(karten(con, &modell_id)?);
    if fehlend.is_empty() {
        return Ok((0, 0));
    }
    fehlend.sort_by_key(|f| f.0);
    let alle_offenen = fehlend.len();
    fehlend.truncate(r.hoechstens.max(1));
    let ordner = r.modelle.join(&r.modell);
    let gesamt = fehlend.len();
    let gemeldet = |fertig: usize| melden(&format!("Abschnitte verstehen: {} von {}", r.schon + fertig, r.schon + alle_offenen), r.schon + fertig, r.schon + alle_offenen);
    let speichern_alle = |e: &Einbetter, stapel: usize| -> Result<(usize, usize)> {
        let mut fertig = 0;
        for teil in fehlend.chunks(stapel) {
            let texte: Vec<String> = teil.iter().map(|f| f.2.clone()).collect();
            let vek = e.einbetten(&texte)?;
            con.execute_batch("BEGIN")?;
            for (f, v) in teil.iter().zip(vek) {
                let b: Vec<u8> = v.iter().flat_map(|x| half::f16::from_f32(*x).to_le_bytes()).collect();
                con.execute("INSERT OR REPLACE INTO vektoren(hash, modell, vek) VALUES (?1,?2,?3)", params![f.1, modell_id, b])?;
            }
            con.execute_batch("COMMIT")?;
            fertig += teil.len();
            gemeldet(fertig);
        }
        Ok((gesamt, alle_offenen - gesamt))
    };
    // Static table or a model behind an address: nothing to plan, plain batches. With an
    // address every finished batch is kept, so a failed run goes on where it stopped.
    match r.abfrage {
        Some(e @ Einbetter::Statisch(_)) => return speichern_alle(e, 1024),
        Some(e @ Einbetter::Fern(_)) => return speichern_alle(e, 64),
        _ => {}
    }
    if r.modell == pfade::FERN {
        return Err(anyhow::anyhow!("Die Schnittstelle für das Suchmodell ist nicht bereit."));
    }
    if modell::ist_statisch(&ordner) {
        return speichern_alle(&Einbetter::laden(&ordner, false, r.takt.faeden)?, 1024);
    }
    let abfrage = r.abfrage.and_then(Einbetter::netz);
    let laengen = modell::token_laengen(&ordner, fehlend.iter().map(|f| f.2.as_str()))?;
    let fertig = std::cell::Cell::new(0usize);
    let halt = std::cell::Cell::new(false);
    // what is done is kept after every portion; small ones let somebody who waits get in soon
    let portion = match (r.takt.pause > 0.0, r.gpu) {
        (true, false) => 4,
        (true, true) => 32,
        (false, false) => 64,
        (false, true) => 512,
    };
    let speichern = |idx: &[usize], netz: &Netz| -> Result<()> {
        for teil in idx.chunks(portion) {
            if halt.get() {
                return Ok(());
            }
            let t = Instant::now();
            let texte: Vec<String> = teil.iter().map(|&i| fehlend[i].2.clone()).collect();
            let vek = netz.einbetten(&texte)?;
            con.execute_batch("BEGIN")?;
            for (&i, v) in teil.iter().zip(vek) {
                let b: Vec<u8> = v.iter().flat_map(|x| half::f16::from_f32(*x).to_le_bytes()).collect();
                con.execute("INSERT OR REPLACE INTO vektoren(hash, modell, vek) VALUES (?1,?2,?3)", params![fehlend[i].1, modell_id, b])?;
            }
            con.execute_batch("COMMIT")?;
            fertig.set(fertig.get() + teil.len());
            gemeldet(fertig.get());
            if fertig.get() < gesamt {
                halt.set((r.halt)());
                if !halt.get() {
                    std::thread::sleep(r.takt.ruhe(t.elapsed(), netz.gpu()));
                }
            }
        }
        Ok(())
    };
    let stand = |fertig: usize| (fertig, alle_offenen - fertig);
    let mut alle: Vec<usize> = (0..gesamt).collect();
    if !r.gpu {
        // like lengths together, but only within a stretch, so the order by rank stays
        for teil in alle.chunks_mut(256) {
            teil.sort_by_key(|&i| laengen[i]);
        }
        // a few new sections are no reason to load the model a second time
        match abfrage.filter(|a| gesamt < 200 && !a.gpu() && laengen.iter().all(|&l| l.min(modell::MAX_TOKEN) <= a.laenge())) {
            Some(a) => speichern(&alle, a)?,
            None => speichern(&alle, &Netz::laden(&ordner, false, 4, modell::MAX_TOKEN, r.takt.faeden)?)?,
        }
        return Ok(stand(fertig.get()));
    }
    let gruppe = |von: usize, bis: usize| -> Vec<usize> { alle.iter().copied().filter(|&i| laengen[i] > von && laengen[i] <= bis).collect() };
    if gesamt < 200 {
        if let Some(a) = abfrage {
            speichern(&gruppe(0, 256), a)?;
            let lang = gruppe(256, usize::MAX);
            if !lang.is_empty() && !halt.get() {
                speichern(&lang, &Netz::laden(&ordner, true, 8, 512, r.takt.faeden)?)?;
            }
            return Ok(stand(fertig.get()));
        }
    }
    for (von, bis, zeilen, laenge) in [(0, 128, 32, 128), (128, 256, 16, 256), (256, usize::MAX, 8, 512)] {
        let g = gruppe(von, bis);
        if !g.is_empty() && !halt.get() {
            melden(&format!("Abschnitte verstehen: Gruppe bis {laenge} Token ({} Abschnitte)", g.len()), r.schon + fertig.get(), r.schon + alle_offenen);
            let netz = Netz::laden(&ordner, true, zeilen, laenge, r.takt.faeden)?;
            speichern(&g, &netz)?;
        }
    }
    Ok(stand(fertig.get()))
}

// --- documents Neurogram keeps itself (merken, learning, overview cards) ---------------

fn sauberer_name(s: &str) -> String {
    s.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '-' } else { c }).collect::<String>().trim().to_string()
}

/// Path of an own document: neurogram/<area>/<title>.md
pub fn eigen_pfad(bereich: &str, titel: &str) -> String {
    format!("{EIGEN}{}/{}.md", sauberer_name(bereich), sauberer_name(titel))
}

fn jetzt() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

/// Replaces (or creates, or with None removes) an own document and logs the change.
pub fn eigen_setzen(con: &Connection, pfad: &str, titel: &str, inhalt: Option<&str>, art: &str, herkunft: &str) -> Result<()> {
    let vorher: Option<String> = con.query_row("SELECT inhalt FROM quellen WHERE pfad=?1", [pfad], |r| r.get(0)).optional()?.flatten();
    con.execute_batch("BEGIN")?;
    let erg = (|| -> Result<()> {
        if let Some(q) = con.query_row("SELECT id FROM quellen WHERE pfad=?1", [pfad], |r| r.get::<_, i64>(0)).optional()? {
            quelle_loeschen(con, q)?;
        }
        let j = jetzt();
        if let Some(t) = inhalt {
            quelle_schreiben(con, pfad, "wissen", titel, &j[..10], t, &hash(t), &j, 0.0)?;
        }
        con.execute(
            "INSERT INTO gelernt(zeit, art, pfad, titel, vorher, nachher, herkunft) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![j, art, pfad, titel, vorher, inhalt, herkunft],
        )?;
        Ok(())
    })();
    con.execute_batch(if erg.is_ok() { "COMMIT" } else { "ROLLBACK" })?;
    erg
}

/// Where a note sent by a device is kept: under the own documents, with its folders. Every part
/// is cleaned, so no path can leave the knowledge file's own tree. None: not a usable path.
pub fn abgelegt_pfad(p: &str) -> Option<String> {
    let p = p.replace('\\', "/");
    let p = p.strip_prefix(EIGEN).unwrap_or(&p);
    let teile: Vec<String> = p.split('/').map(sauberer_name).filter(|t| !t.is_empty() && t != "." && t != "..").collect();
    let letzter = teile.last()?;
    if !letzter.to_lowercase().ends_with(".md") || letzter.len() <= 3 || teile.len() > 12 {
        return None;
    }
    Some(format!("{EIGEN}{}", teile.join("/")))
}

/// Keeps a whole note sent by one of the user's devices. Returns false when it is already there
/// with the same text.
pub fn ablegen(con: &Connection, pfad: &str, titel: &str, inhalt: &str, herkunft: &str) -> Result<bool> {
    let vorher: Option<String> = con.query_row("SELECT inhalt FROM quellen WHERE pfad=?1", [pfad], |r| r.get(0)).optional()?.flatten();
    // secrets are taken out on the way in, so the stored text may differ from the one sent
    if vorher.as_deref() == Some(inhalt) || vorher.as_deref() == Some(geheimnisse_entfernen(inhalt).as_str()) {
        return Ok(false);
    }
    eigen_setzen(con, pfad, titel, Some(inhalt), if vorher.is_none() { "neu" } else { "geaendert" }, herkunft)?;
    Ok(true)
}

/// Claude (or the helper) keeps a fact: appended to the document `titel` in `bereich`.
/// Returns (path, new document?).
pub fn merken(con: &Connection, titel: &str, text: &str, bereich: &str, herkunft: &str) -> Result<(String, bool)> {
    let pfad = eigen_pfad(if bereich.trim().is_empty() { "Gemerkt" } else { bereich }, titel);
    let vorher: Option<String> = con.query_row("SELECT inhalt FROM quellen WHERE pfad=?1", [&pfad], |r| r.get(0)).optional()?.flatten();
    let neu = vorher.is_none();
    let text = text.trim();
    let inhalt = match &vorher {
        Some(v) if v.contains(text) => return Ok((pfad, false)), // already known
        Some(v) => format!("{}\n\n{text}", v.trim_end()),
        None => format!("# {titel}\n\n{text}"),
    };
    eigen_setzen(con, &pfad, titel, Some(&inhalt), if neu { "neu" } else { "geaendert" }, herkunft)?;
    Ok((pfad, neu))
}

/// A note Claude names by path, by the #number of one of its sections, or by its title.
/// Returns (path, title, text); chats cannot be changed.
pub fn notiz_finden(con: &Connection, pfad: &str, nr: Option<i64>, titel: &str) -> Result<(String, String, String)> {
    let zeile = |sql: &str, p: &dyn rusqlite::ToSql| -> Result<Option<(String, String, String, Option<String>)>> {
        Ok(con.query_row(sql, [p], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).optional()?)
    };
    let fund = if !pfad.trim().is_empty() {
        zeile("SELECT pfad, titel, art, inhalt FROM quellen WHERE pfad=?1", &pfad.trim())?
    } else if let Some(n) = nr {
        zeile("SELECT q.pfad, q.titel, q.art, q.inhalt FROM abschnitte a JOIN quellen q ON q.id=a.quelle_id WHERE a.id=?1", &n)?
    } else if !titel.trim().is_empty() {
        zeile("SELECT pfad, titel, art, inhalt FROM quellen WHERE titel=?1 COLLATE NOCASE AND art='wissen' ORDER BY pfad LIMIT 1", &titel.trim())?
    } else {
        anyhow::bail!("Which note? Please give number (the #number of a hit) or title.");
    };
    let Some((pfad, titel, art, inhalt)) = fund else { anyhow::bail!("This note does not exist. Please search with recall and use the #number.") };
    if art != "wissen" {
        anyhow::bail!("“{titel}” is a conversation and cannot be changed.");
    }
    let Some(inhalt) = inhalt else { anyhow::bail!("“{titel}” has no stored full text. Please run reindex once.") };
    Ok((pfad, titel, inhalt))
}

/// May Claude change this note? Own notes always; notes from the folder only once the
/// knowledge file is the original (otherwise the next reading of the folder would undo it).
fn schreibbar(e: &Einstellungen, pfad: &str, titel: &str) -> Result<()> {
    if pfad.starts_with(EIGEN) || e.in_datenbank() {
        return Ok(());
    }
    anyhow::bail!("“{titel}” lies in the notes folder ({pfad}) and is read from there. Please edit the file, or keep a fact about it with remember.")
}

/// Claude changes a note: `alt` (must occur exactly once) becomes `neu`; an empty `alt` appends.
pub fn aendern(con: &Connection, e: &Einstellungen, pfad: &str, nr: Option<i64>, titel: &str, alt: &str, neu: &str, herkunft: &str) -> Result<String> {
    let (pfad, titel, inhalt) = notiz_finden(con, pfad, nr, titel)?;
    schreibbar(e, &pfad, &titel)?;
    let text = if alt.is_empty() {
        if neu.trim().is_empty() {
            anyhow::bail!("Nothing to change: old_text and new_text are empty.");
        }
        format!("{}\n\n{}", inhalt.trim_end(), neu.trim())
    } else {
        match inhalt.matches(alt).count() {
            0 => anyhow::bail!("The text from old_text does not occur in “{titel}”. Please fetch the passage with read and copy it exactly."),
            1 => inhalt.replacen(alt, neu, 1),
            n => anyhow::bail!("The text from old_text occurs {n} times in “{titel}”. Please include more of the surrounding text so that the passage is unique."),
        }
    };
    eigen_setzen(con, &pfad, &titel, Some(&text), "geaendert", herkunft)?;
    Ok(pfad)
}

/// Claude removes a whole note. Logged with its text, so it can be taken back.
pub fn loeschen(con: &Connection, e: &Einstellungen, pfad: &str, nr: Option<i64>, titel: &str, herkunft: &str) -> Result<String> {
    let (pfad, titel, _) = notiz_finden(con, pfad, nr, titel)?;
    schreibbar(e, &pfad, &titel)?;
    eigen_setzen(con, &pfad, &titel, None, "geloescht", herkunft)?;
    Ok(pfad)
}

/// Is this stored path safe to write below a folder (no way out of it)?
fn pfad_sauber(pfad: &str) -> bool {
    !pfad.is_empty() && Path::new(pfad).components().all(|k| matches!(k, std::path::Component::Normal(_)))
}

/// Notes from the folder whose text in the knowledge file differs from the file (or whose file is missing).
pub fn abweichende(con: &Connection, notizen: &Path) -> Result<Vec<(String, String)>> {
    let mut st = con.prepare("SELECT pfad, inhalt, hash FROM quellen WHERE art='wissen' AND inhalt IS NOT NULL ORDER BY pfad")?;
    let mut aus = Vec::new();
    for z in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
        let (pfad, inhalt, h) = z?;
        if pfad.starts_with(EIGEN) || !pfad_sauber(&pfad) {
            continue;
        }
        let gleich = lesen_text(&notizen.join(&pfad)).is_ok_and(|t| hash(&t) == h);
        if !gleich {
            aus.push((pfad, inhalt));
        }
    }
    Ok(aus)
}

/// Writes the knowledge as Markdown files below `ziel`: every note (`alle`) or only those that
/// differ from the file there. Own notes land in the folder "neurogram". Returns the number written.
pub fn ausgeben(con: &Connection, ziel: &Path, alle: bool) -> Result<usize> {
    let liste: Vec<(String, String)> = if alle {
        let mut st = con.prepare("SELECT pfad, inhalt FROM quellen WHERE art='wissen' AND inhalt IS NOT NULL ORDER BY pfad")?;
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?
    } else {
        abweichende(con, ziel)?
    };
    let mut n = 0;
    for (pfad, inhalt) in liste {
        if !pfad_sauber(&pfad) {
            continue;
        }
        let datei = ziel.join(&pfad);
        if let Some(o) = datei.parent() {
            std::fs::create_dir_all(o)?;
        }
        std::fs::write(&datei, inhalt)?;
        n += 1;
    }
    Ok(n)
}

/// Takes back one logged change: the document gets its earlier text again.
pub fn zuruecknehmen(con: &Connection, id: i64) -> Result<()> {
    let (pfad, titel, vorher): (String, String, Option<String>) =
        con.query_row("SELECT pfad, titel, vorher FROM gelernt WHERE id=?1 AND zurueck=0", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
    eigen_setzen(con, &pfad, &titel, vorher.as_deref(), "zurueck", "zurückgenommen")?;
    con.execute("UPDATE gelernt SET zurueck=1 WHERE id=?1", [id])?;
    con.execute("DELETE FROM gelernt WHERE id=(SELECT max(id) FROM gelernt WHERE art='zurueck')", [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schwaerzen_zweimal_ist_einmal() {
        // a note that went through once (on the device) must come out the same on the server
        let roh = "Der Dienst nutzt `Token=abcDEF123456`, das reicht. passwort: hunter2 und weiter.";
        let einmal = geheimnisse_entfernen(roh);
        assert!(!einmal.contains("abcDEF123456") && !einmal.contains("hunter2"), "{einmal}");
        assert_eq!(geheimnisse_entfernen(&einmal), einmal);
        let alt = "ser Token=[entfernt]`, das funktioniert";
        assert_eq!(geheimnisse_entfernen(alt), alt);
    }

    fn codex_datei(name: &str, zeilen: &[&str]) -> PathBuf {
        let p = std::env::temp_dir().join(format!("ng-codex-{}-{name}.jsonl", std::process::id()));
        std::fs::write(&p, zeilen.join("\n")).unwrap();
        p
    }

    #[test]
    fn codex_gespraech_ohne_beiwerk() {
        const META: &str = r##"{"timestamp":"2026-12-22T19:01:07.742Z","type":"session_meta","payload":{"id":"x","cwd":"/a","source":"cli","thread_source":"user"}}"##;
        const UMGEBUNG: &str = r##"{"timestamp":"2026-12-22T19:01:07.793Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions for /a\n\nAlways X"},{"type":"input_text","text":"<environment_context>\n</environment_context>"}]}}"##;
        const FRAGE: &str = r##"{"timestamp":"2026-12-22T19:01:07.795Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Ab jetzt immer Port 8443.\n"}]}}"##;
        const ANTWORT: &str = r##"{"timestamp":"2026-12-22T19:02:07.827Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Gern."}]}}"##;
        let soll = "## Anna · 2026-12-22 19:01\n\nAb jetzt immer Port 8443.\n\n## Codex · 2026-12-22 19:02\n\nGern.";
        // today's form
        let neu = r##"{"timestamp":"2026-12-22T19:01:07.797Z","type":"event_msg","payload":{"type":"item_completed","item":{"type":"UserMessage","content":[{"type":"text","text":"Ab jetzt immer Port 8443.\n"}]}}}"##;
        // the form before that, from the editor extension; both at once must not double it
        let alt = r##"{"timestamp":"2026-12-22T19:01:07.797Z","type":"event_msg","payload":{"type":"user_message","message":"# Context from my IDE setup:\n\n## Open tabs:\n- a.rs\n\n## My request for Codex:\nAb jetzt immer Port 8443.\n"}}"##;
        for (name, zeilen) in [
            ("neu", vec![META, UMGEBUNG, FRAGE, neu, ANTWORT]),
            ("alt", vec![META, UMGEBUNG, FRAGE, alt, ANTWORT]),
            ("beide", vec![META, UMGEBUNG, FRAGE, alt, neu, ANTWORT, "kaputt"]),
            ("ohne", vec![META, UMGEBUNG, FRAGE, ANTWORT]),
        ] {
            let p = codex_datei(name, &zeilen);
            let (titel, datum, md) = codex_lesen(&p, "Anna").unwrap();
            assert_eq!((titel.as_str(), datum.as_str(), md.as_str()), ("2026-12-22 Ab jetzt immer Port 8443.", "2026-12-22", soll), "{name}");
            let _ = std::fs::remove_file(p);
        }
        // helpers of Codex, our own runs, and files without a question are no conversations
        let helfer = r##"{"type":"session_meta","payload":{"source":{"subagent":{"thread_spawn":{}}}}}"##;
        let eigen = serde_json::json!({"type": "session_meta", "payload": {"source": "exec", "cwd": pfade::helfer_ordner()}}).to_string();
        for (name, zeilen) in [("helfer", vec![helfer, neu, ANTWORT]), ("eigen", vec![eigen.as_str(), neu]), ("leer", vec![META, UMGEBUNG, ANTWORT])] {
            let p = codex_datei(name, &zeilen);
            assert!(codex_lesen(&p, "Anna").is_none(), "{name}");
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn abgelegte_pfade_bleiben_im_eigenen_baum() {
        use super::abgelegt_pfad;
        assert_eq!(abgelegt_pfad("Projekte/Haus/Plan.md").as_deref(), Some("neurogram/Projekte/Haus/Plan.md"));
        assert_eq!(abgelegt_pfad("neurogram/Gemerkt/Regel.md").as_deref(), Some("neurogram/Gemerkt/Regel.md"));
        assert_eq!(abgelegt_pfad("..\\..\\Windows\\x.md").as_deref(), Some("neurogram/Windows/x.md"));
        assert_eq!(abgelegt_pfad("/etc/../a.md").as_deref(), Some("neurogram/etc/a.md"));
        assert_eq!(abgelegt_pfad("C:/geheim.txt"), None);
        assert_eq!(abgelegt_pfad(".md"), None);
        assert_eq!(abgelegt_pfad(""), None);
    }
}
