//! The helper: writes for the memory while Claude is quiet.
//!
//! - Learning: after a Claude Code conversation has ended, it pulls out lasting facts
//!   (decisions, paths, versions, preferences) and keeps them with `merken`.
//! - Overview cards: when an area changed, it rewrites that area's short card.
//!
//! No fixed night time: a step runs only when Claude has not asked anything for the chosen
//! quiet time and no import runs. What is left when the PC is switched off is done next time.
//! The writer is Claude (claude -p, small model) or a local model behind an OpenAI-style API
//! (Ollama, LM Studio). Every change is logged in `gelernt` and can be taken back.
use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::db::EIGEN;
use crate::dienst::Dienst;
use crate::einlesen::{self, VERLAUF_PRAEFIX};
use crate::pfade::{self, Einstellungen};

const KARTEN_BEREICH: &str = "Übersicht";
const LERNEN_PROMPT: &str = "Below is a finished conversation between a user and an AI coding assistant.
Extract at most 5 lasting facts worth remembering for future conversations: decisions, settings, paths,
versions, names, preferences, corrections by the user. Skip anything temporary, obvious or already solved.
Answer ONLY with a JSON array, no other text: [{\"titel\": \"short topic (2-5 words)\", \"bereich\": \"area (1-2 words)\", \"text\": \"one or two sentences in the language of the conversation, with dates as DD.MM.YYYY\"}]
If nothing is worth keeping, answer [].";
const KARTE_PROMPT: &str = "Below are the documents of one knowledge area (title, headings, first lines).
Write a short overview card for it in Markdown, in the language of the documents: one sentence what the area is,
then at most 8 bullet points with the most important facts and which document holds the details (as [[title]]).
At most 180 words. Answer only with the card.";

fn jetzt() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn status(d: &Dienst, t: &str) {
    *d.helfer_text.lock().unwrap() = t.to_string();
}

/// One question to the chosen writer, answer as text.
pub fn schreiben(e: &Einstellungen, art: &str, frage: &str) -> Result<String> {
    match art {
        "claude" => {
            let cli = crate::claude::claude_cli().ok_or_else(|| anyhow!("Claude Code nicht gefunden"))?;
            let ordner = pfade::helfer_ordner();
            std::fs::create_dir_all(&ordner)?;
            let mut c = std::process::Command::new(cli);
            c.args(["-p", "--model", &e.helfer_claude, "--output-format", "text", "--tools", "", "--no-session-persistence"])
                .args(["--strict-mcp-config", "--setting-sources", "", "--disable-slash-commands"])
                .args(["--system-prompt", "You are a careful note-taking assistant. Follow the instructions exactly."])
                .current_dir(&ordner)
                .env("NEUROGRAM_AUS", "1")
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped());
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                c.creation_flags(0x0800_0000);
            }
            let mut k = c.spawn()?;
            k.stdin.take().unwrap().write_all(frage.as_bytes())?;
            let o = k.wait_with_output()?;
            if !o.status.success() {
                bail!("claude: {}", String::from_utf8_lossy(&o.stderr).trim());
            }
            Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
        }
        "lokal" => {
            if e.lokal_modell.is_empty() {
                bail!("kein lokales Modell eingetragen");
            }
            let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(600))).build().into();
            let anf = json!({"model": e.lokal_modell, "temperature": 0.2,
                "messages": [{"role": "user", "content": frage}]});
            let mut r = agent.post(&format!("{}/chat/completions", e.lokal_adresse.trim_end_matches('/'))).send(anf.to_string())?;
            let v: Value = serde_json::from_str(&r.body_mut().read_to_string()?)?;
            Ok(v["choices"][0]["message"]["content"].as_str().unwrap_or("").trim().to_string())
        }
        _ => bail!("Helfer aus"),
    }
}

fn ende(s: &str, n: usize) -> &str {
    let z = s.chars().count();
    if z <= n {
        return s;
    }
    let (i, _) = s.char_indices().nth(z - n).unwrap();
    &s[i..]
}

/// Next finished conversation that was not yet looked at (only those after learning was switched on).
fn naechster_chat(con: &Connection) -> Result<Option<(String, String, String)>> {
    let ab: String = match con.query_row("SELECT wert FROM meta WHERE schluessel='lernen_ab'", [], |r| r.get(0)).optional()? {
        Some(a) => a,
        None => {
            con.execute("INSERT OR REPLACE INTO meta VALUES ('lernen_ab', ?1)", [jetzt()])?;
            return Ok(None);
        }
    };
    Ok(con
        .query_row(
            "SELECT pfad, titel, inhalt FROM quellen WHERE pfad LIKE ?1 AND importiert >= ?2 AND inhalt IS NOT NULL
             AND pfad NOT IN (SELECT pfad FROM ausgewertet) ORDER BY importiert LIMIT 1",
            params![format!("{VERLAUF_PRAEFIX}%"), ab],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?)
}

fn lernen(d: &Arc<Dienst>) -> Result<bool> {
    let con = crate::db::oeffnen(&d.db)?;
    let Some((pfad, titel, inhalt)) = naechster_chat(&con)? else { return Ok(false) };
    status(d, &format!("Lernt aus „{titel}“"));
    let antwort = schreiben(&d.e, &d.e.lernen, &format!("{LERNEN_PROMPT}\n\n---\n{}", ende(&inhalt, 40_000)))?;
    let start = antwort.find('[').unwrap_or(0);
    let ende_i = antwort.rfind(']').map(|i| i + 1).unwrap_or(antwort.len());
    let fakten: Vec<Value> = serde_json::from_str(&antwort[start..ende_i]).unwrap_or_default();
    let herkunft = format!("Chat: {titel}");
    d.schreiben(|con| {
        for f in fakten.iter().take(5) {
            let (t, b, x) = (f["titel"].as_str().unwrap_or(""), f["bereich"].as_str().unwrap_or(""), f["text"].as_str().unwrap_or(""));
            if !t.is_empty() && !x.is_empty() {
                einlesen::merken(con, t, x, b, &herkunft)?;
            }
        }
        con.execute("INSERT OR REPLACE INTO ausgewertet VALUES (?1, ?2)", params![pfad, jetzt()])?;
        Ok(())
    })?;
    Ok(true)
}

/// Area of a document: first folder (own documents: the folder below neurogram/).
fn bereich(pfad: &str) -> Option<String> {
    let p = pfad.strip_prefix(EIGEN).unwrap_or(pfad);
    let (b, _) = p.split_once('/')?;
    Some(b.to_string())
}

/// Areas whose content changed since their card was written: (area, fingerprint, documents).
pub fn wartende_bereiche(con: &Connection) -> Result<Vec<(String, String, usize)>> {
    let mut st = con.prepare("SELECT pfad, hash FROM quellen WHERE art='wissen' ORDER BY pfad")?;
    let mut je: std::collections::BTreeMap<String, sha1_smol::Sha1> = Default::default();
    let mut zahl: std::collections::HashMap<String, usize> = Default::default();
    for z in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))? {
        let (p, h) = z?;
        let Some(b) = bereich(&p) else { continue };
        if b == KARTEN_BEREICH {
            continue;
        }
        je.entry(b.clone()).or_insert_with(sha1_smol::Sha1::new).update(h.as_bytes());
        *zahl.entry(b).or_default() += 1;
    }
    let mut aus = Vec::new();
    for (b, h) in je {
        let n = zahl[&b];
        if n < 3 {
            continue; // a card for one or two documents says nothing new
        }
        let fp = h.digest().to_string();
        let alt: Option<String> = con.query_row("SELECT fingerabdruck FROM karten WHERE bereich=?1", [&b], |r| r.get(0)).optional()?.flatten();
        if alt.as_deref() != Some(&fp) {
            aus.push((b, fp, n));
        }
    }
    Ok(aus)
}

fn verdichten(d: &Arc<Dienst>) -> Result<bool> {
    let con = crate::db::oeffnen(&d.db)?;
    let Some((b, fp, _)) = wartende_bereiche(&con)?.into_iter().next() else { return Ok(false) };
    status(d, &format!("Schreibt Übersichtskarte „{b}“"));
    let muster = if b.contains('/') { b.clone() } else { format!("{b}/%") };
    let mut st = con.prepare(
        "SELECT q.titel, group_concat(coalesce(a.ueberschrift,''), ' · '), substr(min(CASE WHEN a.nr=0 THEN a.text END), 1, 200)
         FROM quellen q JOIN abschnitte a ON a.quelle_id=q.id WHERE q.art='wissen' AND (q.pfad LIKE ?1 OR q.pfad LIKE ?2)
         GROUP BY q.id ORDER BY q.geaendert DESC",
    )?;
    let mut text = String::new();
    for z in st.query_map(params![muster, format!("{EIGEN}{b}/%")], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?))
    })? {
        let (t, u, a) = z?;
        let zeile = format!("## {t}\n{}\n{}\n\n", u.unwrap_or_default().chars().take(300).collect::<String>(), a.unwrap_or_default());
        if text.len() + zeile.len() > 30_000 {
            break;
        }
        text.push_str(&zeile);
    }
    let karte = schreiben(&d.e, &d.e.verdichten, &format!("{KARTE_PROMPT}\n\n---\n{text}"))?;
    if karte.trim().is_empty() {
        bail!("leere Karte");
    }
    let inhalt = format!("# Übersicht: {b}\n\n{}\n\n*Stand {}*", karte.trim(), &jetzt()[..10]);
    d.schreiben(|con| {
        einlesen::eigen_setzen(con, &einlesen::eigen_pfad(KARTEN_BEREICH, &b), &format!("Übersicht: {b}"), Some(&inhalt), "karte", "Verdichten")?;
        con.execute("INSERT OR REPLACE INTO karten VALUES (?1, ?2, ?3)", params![b, fp, jetzt()])?;
        Ok(())
    })?;
    Ok(true)
}

/// One step of work if the moment is right (or `jetzt`: on request from the window).
pub fn ein_schritt(d: &Arc<Dienst>, sofort: bool) {
    static LAEUFT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let Ok(_g) = LAEUFT.try_lock() else { return };
    if d.e.lernen == "aus" && d.e.verdichten == "aus" {
        status(d, "");
        return;
    }
    let ruhe = Duration::from_secs(60 * d.e.ruhe_min.max(1) as u64);
    if !sofort && (d.claude_zuletzt.lock().unwrap().elapsed() < ruhe || d.importiert_gerade()) {
        status(d, "Wartet, bis Claude ruht");
        return;
    }
    let mut erg = Ok(false);
    if d.e.lernen != "aus" {
        erg = lernen(d);
    }
    if matches!(erg, Ok(false)) && d.e.verdichten != "aus" {
        erg = verdichten(d);
    }
    match erg {
        Ok(true) => status(d, "Arbeitet"),
        Ok(false) => status(d, "Alles aktuell"),
        Err(f) => {
            pfade::melden(&format!("Helfer: {f}"));
            status(d, &format!("Fehler: {f}"));
        }
    }
}
