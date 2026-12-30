//! The helper: writes for the memory while Claude is quiet.
//!
//! - Learning: after a conversation with an assistant has ended, it pulls out lasting facts
//!   (decisions, paths, versions, preferences) and keeps them with `merken`.
//! - Overview cards: when an area changed, it rewrites that area's short card.
//!
//! No fixed night time: once the user has worked with an assistant and it has been quiet for the
//! chosen time, everything that waits is done in one go, and then nothing until the next work.
//! Starting the PC alone starts nothing; what was left then is done after the next work.
//! The writer is an assistant the user has (Claude Code or Codex, each called without a window and
//! with its small model) or a local model behind an OpenAI-style API
//! (Ollama, LM Studio) or the one Neurogram runs itself (`lernmodell`). Every change is logged in `gelernt` and can be taken back.
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::db::EIGEN;
use crate::dienst::Dienst;
use crate::einlesen;
use crate::ki;
use crate::lernmodell;
use crate::pfade::{self, Einstellungen, Feinlernen};

/// Between the instruction and the text it is about.
const TRENNER: &str = "\n\n---\n";

const KARTEN_BEREICH: &str = "Übersicht";

fn sprache(f: &Feinlernen, sonst: &str) -> String {
    match f.sprache.as_str() {
        "de" => "in German".into(),
        "en" => "in English".into(),
        _ => sonst.into(),
    }
}

/// The instruction for learning from one conversation, built from the fine values.
fn lernen_prompt(f: &Feinlernen) -> String {
    let arten: Vec<&str> = f
        .arten
        .iter()
        .filter_map(|a| match a.as_str() {
            "entscheidung" => Some("decisions"),
            "einstellung" => Some("settings and versions"),
            "pfad" => Some("paths, addresses and names"),
            "vorliebe" => Some("preferences of the user"),
            "korrektur" => Some("corrections by the user"),
            "aufgabe" => Some("open tasks and plans"),
            "ablauf" => Some("procedures (how something is done, as short steps)"),
            "erlebnis" => Some("experiences (a problem, its cause and what fixed it)"),
            _ => None,
        })
        .collect();
    let arten = if arten.is_empty() { "decisions and corrections by the user".to_string() } else { arten.join(", ") };
    let strenge = match f.strenge.as_str() {
        "streng" => "Be strict: keep only what the user decided, set or corrected explicitly. When in doubt, leave it out.",
        "grosszuegig" => "Be generous: also keep useful findings and context, as long as they stay true beyond this conversation.",
        _ => "Skip anything temporary, obvious or already solved.",
    };
    let mut p = format!(
        "Below is a finished conversation between a user and an AI coding assistant.
Extract at most {} lasting facts worth remembering for future conversations: {arten}. {strenge}
Answer ONLY with a JSON array, no other text: [{{\"titel\": \"short topic (2-5 words)\", \"bereich\": \"area (1-2 words)\", \"text\": \"one or two sentences {}, with dates as DD.MM.YYYY\", \"art\": \"fakt|vorliebe|entscheidung|korrektur|ablauf|erlebnis|aufgabe\", \"wichtig\": 1-3}}]
\"wichtig\": 3 = the user insists on it or it must never be forgotten, 2 = useful again, 1 = nice to know.
If nothing is worth keeping, answer [].",
        f.fakten.clamp(1, 15),
        sprache(f, "in the language of the conversation"),
    );
    if !f.hinweis.trim().is_empty() {
        p.push_str(&format!("\nAdditional wish of the user: {}", f.hinweis.trim()));
    }
    p
}

fn karte_prompt(f: &Feinlernen) -> String {
    let mut p = format!(
        "Below are the documents of one knowledge area (title, headings, first lines).
Write a short overview card for it in Markdown, {}: one sentence what the area is,
then at most {} bullet points with the most important facts and which document holds the details (as [[title]]).
At most {} words. Answer only with the card.",
        sprache(f, "in the language of the documents"),
        f.karte_punkte.clamp(3, 20),
        f.karte_woerter.clamp(60, 600),
    );
    if !f.karte_hinweis.trim().is_empty() {
        p.push_str(&format!("\nAdditional wish of the user: {}", f.karte_hinweis.trim()));
    }
    p
}

fn jetzt() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn status(d: &Dienst, t: &str) {
    *d.helfer_text.lock().unwrap() = t.to_string();
}

const NICHT_ANGEMELDET: &str = "Claude Code ist nicht angemeldet. Im Terminal „claude“ starten und dort /login eingeben.";
const CODEX_NICHT_ANGEMELDET: &str = "Codex ist nicht angemeldet. Im Terminal „codex login“ eingeben.";
/// What an assistant's own program needs to be able to work, by assistant.
fn nicht_angemeldet(wer: &str) -> &'static str {
    if wer == ki::CODEX { CODEX_NICHT_ANGEMELDET } else { NICHT_ANGEMELDET }
}
fn kontingent(wer: &str) -> &'static str {
    if wer == ki::CODEX {
        "Das Codex-Kontingent ist gerade aufgebraucht. Neurogram versucht es später wieder."
    } else {
        "Das Claude-Kontingent ist gerade aufgebraucht. Neurogram versucht es später wieder."
    }
}
fn nicht_gefunden(wer: &str) -> &'static str {
    if wer == ki::CODEX { "Codex nicht gefunden" } else { "Claude Code nicht gefunden" }
}
fn programm(wer: &str) -> &'static str {
    ki::ki(wer).map_or("", |k| k.programm)
}

/// What kind of trouble a message of the writer is, and whose: the window offers the matching
/// way out.
fn fehler_art(text: &str) -> (&'static str, &'static str) {
    for k in &ki::LISTE {
        for (art, t) in [("anmelden", nicht_angemeldet(k.id)), ("kontingent", kontingent(k.id)), ("fehlt", nicht_gefunden(k.id))] {
            if text == t {
                return (art, k.id);
            }
        }
    }
    if text.starts_with("Das Sprachmodell unter") || text == "kein lokales Modell eingetragen" { ("lokal", "") } else { ("sonst", "") }
}

/// What the assistant's program printed when it failed, as a message the user can act on.
/// It reports some errors on its normal output and leaves the error channel empty.
pub fn cli_fehler(wer: &str, aus: &[u8], fehler: &[u8]) -> String {
    let t = format!("{} {}", String::from_utf8_lossy(fehler).trim(), String::from_utf8_lossy(aus).trim());
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    let klein = t.to_lowercase();
    let eins = |z: &[&str]| z.iter().any(|z| klein.contains(z));
    // the limits come first: such a message may also name /login as a way to another account
    if eins(&["usage limit", "rate limit", "limit reached", "you've hit your", "quota", "usage_limit", "too many requests", "credit balance", "out of credits"]) {
        return kontingent(wer).into();
    }
    // passes by itself and says nothing about being signed in
    if eins(&["temporary network issue", "is refreshing it"]) {
        return format!("{} konnte die Anmeldung gerade nicht prüfen. Neurogram versucht es später wieder.", programm(wer));
    }
    if eins(&["not logged in", "/login", "login expired", "login reached its time limit", "failed to authenticate", "oauth", "authentication", "invalid api key"])
        || (wer == ki::CODEX && eins(&["401 unauthorized", "codex login", "sign in again", "signing in again", "log in again"]))
    {
        return nicht_angemeldet(wer).into();
    }
    if t.is_empty() {
        return format!("{} hat ohne Meldung abgebrochen.", programm(wer));
    }
    format!("{} meldet: {}", programm(wer), t.chars().take(300).collect::<String>())
}

/// One run of the writer: its answer and what it used.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Lauf {
    pub text: String,
    /// The model that answered, as the writer names it.
    pub modell: String,
    /// All input tokens; `cache` is the part of them that came from the cache.
    pub ein: u64,
    pub cache: u64,
    pub aus: u64,
    /// Counted by the writer itself, not estimated from the length.
    pub gemessen: bool,
    /// The run failed, but may have used tokens all the same.
    pub fehler: Option<String>,
}

/// About four characters make a token; only used where the writer reports nothing.
fn geschaetzt(zeichen: usize) -> u64 {
    zeichen.div_ceil(4) as u64
}

/// The answer of `claude -p --output-format json`. None = not that format.
fn claude_antwort(roh: &str, modell: &str, frage: usize) -> Option<Lauf> {
    let v: Value = serde_json::from_str(roh.trim()).ok()?;
    let text = v["result"].as_str().unwrap_or("").trim().to_string();
    if v["type"].as_str() != Some("result") {
        return None;
    }
    let mut l = Lauf { modell: modell.into(), ..Default::default() };
    // per model, with everything Claude Code asked on the side; older versions only have `usage`
    let je = v["modelUsage"].as_object().filter(|m| !m.is_empty());
    let mut meiste = 0;
    for (name, u) in je.into_iter().flatten() {
        let z = |k: &str| u[k].as_u64().unwrap_or(0);
        let ein = z("inputTokens") + z("cacheReadInputTokens") + z("cacheCreationInputTokens");
        l.ein += ein;
        l.cache += z("cacheReadInputTokens");
        l.aus += z("outputTokens");
        if ein + z("outputTokens") > meiste {
            meiste = ein + z("outputTokens");
            l.modell = name.clone();
        }
    }
    if je.is_none() {
        let z = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
        l.ein = z("input_tokens") + z("cache_read_input_tokens") + z("cache_creation_input_tokens");
        l.cache = z("cache_read_input_tokens");
        l.aus = z("output_tokens");
    }
    l.gemessen = je.is_some() || v["usage"].is_object();
    if v["is_error"].as_bool() == Some(true) || v["result"].as_str().is_none() {
        l.fehler = Some(cli_fehler(ki::CLAUDE, if text.is_empty() { v["subtype"].as_str().unwrap_or("") } else { &text }.as_bytes(), b""));
    } else if l.ein + l.aus == 0 {
        // an answer without any tokens cannot be: the count is missing
        (l.ein, l.aus, l.gemessen) = (geschaetzt(frage), geschaetzt(text.chars().count()), false);
    }
    l.text = text;
    Some(l)
}

/// The answer of `codex exec --json`: one event per line.
fn codex_antwort(roh: &str, modell: &str, frage: usize) -> Lauf {
    let mut l = Lauf { modell: modell.into(), ..Default::default() };
    let mut fertig = false;
    for v in roh.lines().filter_map(|z| serde_json::from_str::<Value>(z).ok()) {
        match v["type"].as_str().unwrap_or("") {
            // the last message is the answer, earlier ones only say what it is about to do
            "item.completed" if v["item"]["type"] == "agent_message" => l.text = v["item"]["text"].as_str().unwrap_or("").trim().to_string(),
            "turn.completed" => {
                fertig = true;
                let z = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
                l.ein += z("input_tokens");
                l.cache += z("cached_input_tokens");
                l.aus += z("output_tokens");
                l.gemessen = v["usage"].is_object();
            }
            // "error" alone may be one of several tries; what ends the run is turn.failed
            "error" if l.fehler.is_none() => l.fehler = v["message"].as_str().map(str::to_string),
            "turn.failed" => l.fehler = Some(v["error"]["message"].as_str().unwrap_or("").to_string()),
            _ => {}
        }
    }
    if fertig {
        l.fehler = None;
        if l.ein + l.aus == 0 {
            (l.ein, l.aus, l.gemessen) = (geschaetzt(frage) + CODEX_RAHMEN, geschaetzt(l.text.chars().count()), false);
        }
        return l;
    }
    let text = cli_fehler(ki::CODEX, l.fehler.unwrap_or_default().as_bytes(), b"");
    // refused before it began: nothing was used. Anything else may have been, and Codex does not say
    if matches!(fehler_art(&text).0, "anmelden" | "kontingent") {
        l.gemessen = true;
    } else {
        l.ein = geschaetzt(frage) + CODEX_RAHMEN;
    }
    l.fehler = Some(text);
    l
}

/// What Codex adds to every question by itself, in tokens, with everything switched off that can
/// be (measured with 0.179: 11,600 characters; with everything on it is four times that).
const CODEX_RAHMEN: u64 = 3_000;

/// The names of Codex's models change every few months, their families do not: the current name of
/// the small one ("luna") or the middle one ("sol"), from the list Codex carries with it.
fn codex_modell(liste: &str, wahl: &str) -> Option<String> {
    let v: Value = serde_json::from_str(liste.get(liste.find('{')?..)?).ok()?;
    let familie = if wahl == "gruendlich" { "sol" } else { "luna" };
    v["models"]
        .as_array()?
        .iter()
        .filter(|m| m["visibility"] == "list")
        .filter_map(|m| Some((m["priority"].as_i64().unwrap_or(i64::MAX), m["slug"].as_str().filter(|s| s.split('-').any(|t| t == familie))?)))
        .min()
        .map(|(_, s)| s.to_string())
}

/// How Codex is called: no session file, none of the user's servers and hooks, no tools that
/// could touch anything, and as little as possible of what it adds by itself.
fn codex_befehl(ordner: &std::path::Path, modell: Option<&str>, eigener_anbieter: bool, ablage: Option<&str>, sparsam: bool) -> Vec<String> {
    let mut a: Vec<String> = ["exec", "--json", "--ephemeral", "--skip-git-repo-check", "-s", "read-only", "--disable", "shell_tool"].map(String::from).to_vec();
    // a provider of the user's own stands in the config: then it has to be read
    if !eigener_anbieter {
        a.push("--ignore-user-config".into());
    }
    let mut c = |w: String| a.extend(["-c".to_string(), w]);
    if let Some(x) = ablage.filter(|_| !eigener_anbieter) {
        c(format!("cli_auth_credentials_store={x}"));
    }
    if sparsam {
        // values without quotes: a .cmd starter on Windows would trip over them
        c(format!("model_instructions_file={}", ordner.join("anweisung.md").display()));
        for w in ["web_search=disabled", "approval_policy=never", "model_reasoning_effort=low", "project_doc_max_bytes=0", "agents.enabled=false", "include_permissions_instructions=false",
            "include_apps_instructions=false", "include_environment_context=false", "skills.include_instructions=false", "tools.update_plan.enabled=false", "tools.experimental_request_user_input.enabled=false"]
        {
            c(w.into());
        }
        for f in ["unified_exec", "apps", "plugins", "goals", "hooks", "image_generation", "tool_suggest", "sleep_tool"] {
            a.extend(["--disable".to_string(), f.to_string()]);
        }
    }
    if let Some(m) = modell {
        a.extend(["-m".to_string(), m.to_string()]);
    }
    a.push("-".into());
    a
}

/// One question to Codex.
fn codex_fragen(e: &Einstellungen, frage: &str) -> Result<Lauf> {
    let cli = ki::cli(ki::CODEX).ok_or_else(|| anyhow!(nicht_gefunden(ki::CODEX)))?;
    let ordner = pfade::helfer_ordner();
    std::fs::create_dir_all(&ordner)?;
    std::fs::write(ordner.join("anweisung.md"), ANWEISUNG)?;
    let starten = |args: &[String], frage: &str, s: u64| {
        ki::laufen(std::process::Command::new(&cli).args(args).current_dir(&ordner).env("NEUROGRAM_AUS", "1"), frage, Duration::from_secs(s))
    };
    let eigener = ki::codex_eigener_anbieter();
    let mut modell = if eigener {
        None
    } else {
        let l = starten(&["debug".into(), "models".into()], "", 30)?;
        l.and_then(|(_, aus, _)| codex_modell(&String::from_utf8_lossy(&aus), &e.helfer_codex))
    };
    let ablage = ki::codex_ablage();
    let laenge = frage.chars().count() + ANWEISUNG.len();
    let mut sparsam = true;
    loop {
        let name = modell.as_deref().unwrap_or("Codex");
        let args = codex_befehl(&ordner, modell.as_deref(), eigener, ablage.as_deref(), sparsam);
        let Some((gut, aus, fehler)) = starten(&args, frage, 900)? else {
            let spaet = format!("{} hat nach 15 Minuten nicht geantwortet.", programm(ki::CODEX));
            return Ok(Lauf { modell: name.into(), ein: geschaetzt(laenge) + CODEX_RAHMEN, fehler: Some(spaet), ..Default::default() });
        };
        let roh = String::from_utf8_lossy(&aus);
        if !roh.contains("\"turn.started\"") {
            // It never asked anything. Another version may not know one of the savings: without them then
            let t = String::from_utf8_lossy(&fehler);
            if sparsam && !gut && ["nknown", "unexpected", "invalid", "Error loading config"].iter().any(|w| t.contains(w)) {
                sparsam = false;
                continue;
            }
            // warnings come first and would hide the reason
            let grund: String = t.lines().skip_while(|z| !z.to_lowercase().starts_with("error")).collect::<Vec<_>>().join(" ");
            bail!("{}", cli_fehler(ki::CODEX, &aus, if grund.is_empty() { fehler.as_slice() } else { grund.as_bytes() }));
        }
        let l = codex_antwort(&roh, name, laenge);
        // a plan without this model: the one Codex takes by itself
        let kein_modell = l.fehler.as_deref().is_some_and(|f| f.contains("model") && ["not supported", "does not exist", "not have access"].iter().any(|w| f.contains(w)));
        if kein_modell && modell.take().is_some() {
            continue;
        }
        return Ok(l);
    }
}

/// Writes one run into the log the user sees on the page "Lernen".
fn lauf_notieren(con: &Connection, art: &str, titel: &str, wer: &str, l: &Lauf, eintraege: usize) -> Result<()> {
    con.execute(
        "INSERT INTO schreiber_laeufe(zeit, art, titel, wer, modell, ein, cache, aus, gemessen, eintraege, fehler) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
        params![jetzt(), art, titel, wer, l.modell, l.ein as i64, l.cache as i64, l.aus as i64, l.gemessen, eintraege as i64, l.fehler],
    )?;
    Ok(())
}

/// One run with its entry in the log, written before anything is done with the answer: whatever
/// goes wrong afterwards, the tokens are used and must show up. Returns the entry's number too.
fn protokolliert(con: &Connection, e: &Einstellungen, wer: &str, art: &str, titel: &str, frage: &str) -> Result<(i64, String)> {
    let l = schreiben(e, wer, frage)?;
    lauf_notieren(con, art, titel, wer, &l, 0)?;
    let nr = con.last_insert_rowid();
    match l.fehler {
        Some(f) => bail!("{f}"),
        None => Ok((nr, l.text)),
    }
}

/// What learning used so far, run by run, and what it would use with the current values.
pub fn kosten(con: &Connection, f: &Feinlernen) -> Result<Value> {
    let heute = jetzt()[..10].to_string();
    let monat = (chrono::Local::now() - chrono::Duration::days(29)).format("%Y-%m-%d").to_string();
    // every writer has a quota of its own, and a local model has none: every sum names its writer
    let summe = |ab: &str| -> Result<Vec<Value>> {
        let mut st = con.prepare(
            "SELECT wer, count(*), sum(ein), sum(cache), sum(aus), sum(eintraege), sum(fehler IS NOT NULL), min(gemessen)
             FROM schreiber_laeufe WHERE zeit >= ?1 GROUP BY wer ORDER BY wer",
        )?;
        let v = st
            .query_map([ab], |r| {
                Ok(json!({"wer": r.get::<_, String>(0)?, "laeufe": r.get::<_, i64>(1)?, "ein": r.get::<_, i64>(2)?, "cache": r.get::<_, i64>(3)?,
                    "aus": r.get::<_, i64>(4)?, "eintraege": r.get::<_, i64>(5)?, "fehler": r.get::<_, i64>(6)?, "gemessen": r.get::<_, i64>(7)? == 1}))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(v)
    };
    let mut st = con.prepare("SELECT zeit, art, titel, wer, modell, ein, cache, aus, gemessen, eintraege, fehler FROM schreiber_laeufe ORDER BY id DESC LIMIT 200")?;
    let laeufe: Vec<Value> = st
        .query_map([], |r| {
            Ok(json!({"zeit": r.get::<_, String>(0)?, "art": r.get::<_, String>(1)?, "titel": r.get::<_, String>(2)?, "wer": r.get::<_, String>(3)?,
                "modell": r.get::<_, String>(4)?, "ein": r.get::<_, i64>(5)?, "cache": r.get::<_, i64>(6)?, "aus": r.get::<_, i64>(7)?,
                "gemessen": r.get::<_, i64>(8)? == 1, "eintraege": r.get::<_, i64>(9)?, "fehler": r.get::<_, Option<String>>(10)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;

    // the user's own conversations of the last 30 days, as learning would have read them
    let ab = chrono::Local::now().timestamp() - 30 * 86_400;
    let (chats, zeichen): (i64, i64) = con.query_row(
        &format!(
            "SELECT count(*), coalesce(sum(min(length(inhalt), ?1)), 0) FROM quellen
             WHERE {} AND inhalt IS NOT NULL AND coalesce(mtime, 0) >= ?2 AND length(inhalt) >= ?3",
            einlesen::verlauf_sql("pfad")
        ),
        params![lesen_zeichen(f) as i64, ab, f.min_zeichen],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let rahmen = geschaetzt(lernen_prompt(f).chars().count() + ANWEISUNG.len());
    let antwort = f.fakten.clamp(1, 15) as u64 * 80;
    let gelesen = if f.je_tag > 0 { chats.min(f.je_tag as i64 * 30) } else { chats };
    let je_chat = if chats > 0 { geschaetzt((zeichen / chats) as usize) + rahmen + antwort } else { 0 };
    let (mut karten, mut karten_token) = (0, 0);
    for (b, _, _) in wartende_bereiche(con)? {
        karten += 1;
        karten_token += geschaetzt(bereich_text(con, &b)?.chars().count() + karte_prompt(f).chars().count() + ANWEISUNG.len()) + f.karte_woerter.clamp(60, 600) as u64 * 2;
    }
    // what the assistant's program adds to every run counts too
    let vorschau = |zuschlag: u64| {
        let je_chat = if chats > 0 { je_chat + zuschlag } else { 0 };
        json!({"chats": gelesen, "je_chat": je_chat, "token": gelesen as u64 * je_chat, "hoechstens": geschaetzt(lesen_zeichen(f)) + rahmen + antwort + zuschlag,
            "karten": karten, "karten_token": karten_token + karten * zuschlag, "karte_hoechstens": 9_000 + zuschlag, "zuschlag": zuschlag})
    };
    Ok(json!({
        "heute": summe(&heute)?, "monat": summe(&monat)?, "gesamt": summe("")?, "laeufe": laeufe,
        "vorschau": {"claude": vorschau(0), "codex": vorschau(CODEX_RAHMEN)},
    }))
}

const ANWEISUNG: &str = "You are a careful note-taking assistant. Follow the instructions exactly.";

fn lesen_zeichen(f: &Feinlernen) -> usize {
    f.lesen_zeichen.clamp(4_000, 400_000) as usize
}

/// One question to the chosen writer. Err = it never got to work; a run that failed on the way
/// comes back as `Lauf` with `fehler`, because it may have used tokens.
pub fn schreiben(e: &Einstellungen, art: &str, frage: &str) -> Result<Lauf> {
    let laenge = frage.chars().count();
    match art {
        ki::CLAUDE => {
            let cli = ki::cli(ki::CLAUDE).ok_or_else(|| anyhow!(nicht_gefunden(ki::CLAUDE)))?;
            let ordner = pfade::helfer_ordner();
            std::fs::create_dir_all(&ordner)?;
            let mut c = std::process::Command::new(cli);
            c.args(["-p", "--model", &e.helfer_claude, "--output-format", "json", "--tools", "", "--no-session-persistence"])
                .args(["--strict-mcp-config", "--setting-sources", "", "--disable-slash-commands"])
                .args(["--system-prompt", ANWEISUNG])
                .current_dir(&ordner)
                .env("NEUROGRAM_AUS", "1");
            let Some((gut, aus, fehler)) = ki::laufen(&mut c, frage, Duration::from_secs(900))? else {
                let spaet = format!("{} hat nach 15 Minuten nicht geantwortet.", programm(ki::CLAUDE));
                return Ok(Lauf { modell: e.helfer_claude.clone(), ein: geschaetzt(laenge + ANWEISUNG.len()), fehler: Some(spaet), ..Default::default() });
            };
            let roh = String::from_utf8_lossy(&aus);
            if let Some(mut l) = claude_antwort(&roh, &e.helfer_claude, laenge + ANWEISUNG.len()) {
                if !gut && l.fehler.is_none() {
                    l.fehler = Some(cli_fehler(ki::CLAUDE, b"", &fehler));
                }
                return Ok(l);
            }
            if !gut {
                bail!("{}", cli_fehler(ki::CLAUDE, &aus, &fehler));
            }
            let text = roh.trim().to_string();
            Ok(Lauf { modell: e.helfer_claude.clone(), ein: geschaetzt(laenge + ANWEISUNG.len()), aus: geschaetzt(text.chars().count()), text, ..Default::default() })
        }
        ki::CODEX => codex_fragen(e, frage),
        "lokal" => {
            if e.lokal_modell.is_empty() {
                bail!("kein lokales Modell eingetragen");
            }
            let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(600))).build().into();
            let anf = json!({"model": e.lokal_modell, "temperature": e.schreiber.temperatur.clamp(0.0, 1.5),
                "messages": [{"role": "user", "content": frage}]});
            let mut anfrage = agent.post(&format!("{}/chat/completions", e.lokal_adresse.trim_end_matches('/'))).header("Content-Type", "application/json");
            if let Some(k) = pfade::entschuetzen(&e.lokal_schluessel).filter(|k| !k.is_empty()) {
                anfrage = anfrage.header("Authorization", &format!("Bearer {k}"));
            }
            let mut r = anfrage.send(anf.to_string()).map_err(|f| anyhow!("Das Sprachmodell unter {} antwortet nicht: {f}", e.lokal_adresse))?;
            let v: Value = serde_json::from_str(&r.body_mut().read_to_string()?)?;
            let text = v["choices"][0]["message"]["content"].as_str().unwrap_or("").trim().to_string();
            let z = |k: &str| v["usage"][k].as_u64().unwrap_or(0);
            let (ein, aus) = (z("prompt_tokens"), z("completion_tokens"));
            let gemessen = ein > 0;
            Ok(Lauf {
                modell: e.lokal_modell.clone(),
                cache: v["usage"]["prompt_tokens_details"]["cached_tokens"].as_u64().unwrap_or(0),
                ein: if gemessen { ein } else { geschaetzt(laenge) },
                aus: if gemessen { aus } else { geschaetzt(text.chars().count()) },
                text,
                gemessen,
                fehler: None,
            })
        }
        lernmodell::EIGEN => {
            let (anweisung, text) = frage.split_once(TRENNER).unwrap_or(("", frage));
            // the facts come as a list; an overview card is plain text
            let form = anweisung.contains("JSON array").then(|| lernmodell::fakten_form(e.schreiber.fakten.clamp(1, 15)));
            let a = lernmodell::schreiben(e, anweisung, text, form.as_ref())?;
            let modell = lernmodell::eintrag(&e.lern_modell).map_or(e.lern_modell.as_str(), |m| m.titel).to_string();
            Ok(Lauf { text: a.text, modell, ein: a.ein, aus: a.aus, cache: 0, gemessen: a.ein > 0, fehler: None })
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

/// Remembers when learning was switched on, and forgets it when it is switched off: conversations
/// from the time in between must not be read (and paid for) after the next switching on.
fn lernen_ab_pflegen(con: &Connection, an: bool) -> Result<()> {
    if an {
        con.execute("INSERT OR IGNORE INTO meta VALUES ('lernen_ab', ?1)", [jetzt()])?;
    } else {
        con.execute("DELETE FROM meta WHERE schluessel='lernen_ab'", [])?;
    }
    Ok(())
}

/// Next finished conversation that was not yet looked at. Only those that went on after learning
/// was switched on: reading everything in afresh gives old ones a new import time, so the time of
/// the conversation's own file counts as well.
fn naechster_chat(con: &Connection) -> Result<Option<(String, String, String)>> {
    let Some((wo, ab, ab_datei)) = wartet_noch(con)? else { return Ok(None) };
    let sql = format!("SELECT pfad, titel, inhalt FROM quellen WHERE {wo} ORDER BY importiert LIMIT 1");
    Ok(con.query_row(&sql, params![ab, ab_datei], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional()?)
}

/// How many conversations wait to be learned from. A conversation leaves this list only together
/// with what was learned from it, in one step: a writer without quota loses none and repeats none.
pub fn wartende_chats(con: &Connection) -> Result<i64> {
    let Some((wo, ab, ab_datei)) = wartet_noch(con)? else { return Ok(0) };
    Ok(con.query_row(&format!("SELECT count(*) FROM quellen WHERE {wo}"), params![ab, ab_datei], |r| r.get(0))?)
}

/// The condition for a conversation to be waiting, with its two values; None = learning is off.
fn wartet_noch(con: &Connection) -> Result<Option<(String, String, i64)>> {
    let Some(ab) = con.query_row("SELECT wert FROM meta WHERE schluessel='lernen_ab'", [], |r| r.get::<_, String>(0)).optional()? else {
        return Ok(None);
    };
    let ab_datei = chrono::NaiveDateTime::parse_from_str(&ab, "%Y-%m-%dT%H:%M:%S")
        .ok()
        .and_then(|t| t.and_local_timezone(chrono::Local).earliest())
        .map(|t| t.timestamp())
        .unwrap_or(0);
    let wo = format!(
        "{} AND importiert >= ?1 AND inhalt IS NOT NULL AND coalesce(mtime, 0) >= ?2 AND pfad NOT IN (SELECT pfad FROM ausgewertet)",
        einlesen::verlauf_sql("pfad")
    );
    Ok(Some((wo, ab, ab_datei)))
}

/// Some versions hand over "limit reached" as if it were the answer. Taken for an answer without
/// facts, the conversation would count as done and never be learned from.
fn abgewiesen(wer: &str, antwort: &str) -> Option<String> {
    if ki::ki(wer).is_none() || antwort.contains('[') || antwort.chars().count() > 300 {
        return None;
    }
    let t = cli_fehler(wer, antwort.as_bytes(), b"");
    matches!(fehler_art(&t).0, "kontingent" | "anmelden").then_some(t)
}

fn lernen(d: &Arc<Dienst>, e: &Einstellungen) -> Result<bool> {
    let f = &e.schreiber;
    let con = crate::db::oeffnen(&d.db)?;
    let Some((pfad, titel, inhalt)) = naechster_chat(&con)? else { return Ok(false) };
    if f.je_tag > 0 {
        let heute: u32 = con.query_row("SELECT count(*) FROM ausgewertet WHERE zeit >= ?1", [&jetzt()[..10]], |r| r.get(0))?;
        if heute >= f.je_tag {
            return Ok(false); // enough for today; the rest waits
        }
    }
    if inhalt.chars().count() < f.min_zeichen as usize {
        // too short to hold anything lasting: mark as looked at, without asking the writer
        d.schreiben(|con| Ok(con.execute("INSERT OR REPLACE INTO ausgewertet VALUES (?1, ?2)", params![pfad, jetzt()]).map(|_| ())?))?;
        return Ok(true);
    }
    status(d, &format!("Lernt aus „{titel}“"));
    let (lauf, antwort) = protokolliert(&con, e, &e.lernen, "lernen", &titel, &format!("{}{TRENNER}{}", lernen_prompt(f), ende(&inhalt, lesen_zeichen(f))))?;
    if let Some(grund) = abgewiesen(&e.lernen, &antwort) {
        bail!("{grund}");
    }
    let start = antwort.find('[').unwrap_or(0);
    let ende_i = antwort.rfind(']').map(|i| i + 1).unwrap_or(antwort.len());
    let fakten: Vec<Value> = serde_json::from_str(&antwort[start..ende_i]).unwrap_or_default();
    let herkunft = format!("Chat: {titel}");
    d.schreiben(|con| {
        let mut n = 0;
        for k in fakten.iter().take(f.fakten.clamp(1, 15) as usize) {
            let (t, b, x) = (k["titel"].as_str().unwrap_or(""), k["bereich"].as_str().unwrap_or(""), k["text"].as_str().unwrap_or(""));
            if !t.is_empty() && !x.is_empty() {
                let (p, _) = einlesen::merken(con, t, &gestempelt(f, x), b, &herkunft)?;
                // written by a model from the conversation: marked as inferred, not as a quote
                crate::merk::eintragen(con, &p, k["art"].as_str().unwrap_or("fakt"), k["wichtig"].as_i64().unwrap_or(2), "gefolgert", &pfad, x, &jetzt())?;
                n += 1;
            }
        }
        con.execute("UPDATE schreiber_laeufe SET eintraege=?1 WHERE id=?2", params![n, lauf])?;
        con.execute("INSERT OR REPLACE INTO ausgewertet VALUES (?1, ?2)", params![pfad, jetzt()])?;
        Ok(())
    })?;
    Ok(true)
}

/// What the learning model makes of a conversation, without keeping anything (`ngr lernmodell`).
pub fn probe(e: &Einstellungen, gespraech: &str) -> Result<Lauf> {
    let f = &e.schreiber;
    schreiben(e, lernmodell::EIGEN, &format!("{}{TRENNER}{}", lernen_prompt(f), ende(gespraech, lesen_zeichen(f))))
}

/// The fact with the date it was learned, when the user wants that.
pub fn gestempelt(f: &Feinlernen, text: &str) -> String {
    if f.stempel { format!("{} (Stand {})", text.trim(), chrono::Local::now().format("%d.%m.%Y")) } else { text.trim().to_string() }
}

/// Area of a document: first folder (own documents: the folder below neurogram/).
fn bereich(pfad: &str) -> Option<String> {
    let p = pfad.strip_prefix(EIGEN).unwrap_or(pfad);
    let (b, _) = p.split_once('/')?;
    Some(b.to_string())
}

/// A card is written anew at most this often (hours): an area in daily use changes all the time.
const KARTE_RUHT_H: i64 = 24;

/// Areas whose card is due: (area, fingerprint, documents). The fingerprint covers what the writer
/// gets to read, so a change deep inside a note does not pay for the same card once more.
pub fn wartende_bereiche(con: &Connection) -> Result<Vec<(String, String, usize)>> {
    let ab = Einstellungen::laden().schreiber.karte_ab.clamp(2, 50) as usize;
    let mut st = con.prepare(
        "SELECT q.pfad, q.hash, q.titel, group_concat(coalesce(a.ueberschrift,''), ' · '), substr(min(CASE WHEN a.nr=0 THEN a.text END), 1, 200)
         FROM quellen q LEFT JOIN abschnitte a ON a.quelle_id=q.id WHERE q.art='wissen' GROUP BY q.id ORDER BY q.pfad",
    )?;
    // (what the writer reads, the whole content as versions up to 0.7.2 compared it)
    let mut je: std::collections::BTreeMap<String, (sha1_smol::Sha1, sha1_smol::Sha1)> = Default::default();
    let mut zahl: std::collections::HashMap<String, usize> = Default::default();
    for z in st.query_map([], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<String>>(4)?))
    })? {
        let (p, h, titel, u, a) = z?;
        let Some(b) = bereich(&p) else { continue };
        if b == KARTEN_BEREICH {
            continue;
        }
        let (neu, alt) = je.entry(b.clone()).or_default();
        neu.update(format!("{p}\n{}\0", karten_zeile(&titel, u, a)).as_bytes());
        alt.update(h.as_bytes());
        *zahl.entry(b).or_default() += 1;
    }
    let frisch = (chrono::Local::now() - chrono::Duration::hours(KARTE_RUHT_H)).format("%Y-%m-%dT%H:%M:%S").to_string();
    let mut aus = Vec::new();
    for (b, (neu, ganz)) in je {
        let n = zahl[&b];
        if n < ab {
            continue; // a card for one or two documents says nothing new
        }
        let fp = format!("2:{}", neu.digest());
        let karte: Option<(Option<String>, Option<String>)> =
            con.query_row("SELECT fingerabdruck, stand FROM karten WHERE bereich=?1", [&b], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
        if let Some((alt, stand)) = karte {
            let alt = alt.unwrap_or_default();
            // a card from before keeps its old fingerprint until it is due: an update rewrites none
            if alt == fp || alt == ganz.digest().to_string() || stand.is_some_and(|s| s > frisch) {
                continue;
            }
        }
        aus.push((b, fp, n));
    }
    Ok(aus)
}

/// What the writer reads of one document for its area's card.
fn karten_zeile(titel: &str, ueberschriften: Option<String>, anfang: Option<String>) -> String {
    format!("## {titel}\n{}\n{}\n\n", ueberschriften.unwrap_or_default().chars().take(300).collect::<String>(), anfang.unwrap_or_default())
}

/// What the writer reads for an area's card: title, headings and first lines of its documents.
fn bereich_text(con: &Connection, b: &str) -> Result<String> {
    let muster = if b.contains('/') { b.to_string() } else { format!("{b}/%") };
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
        let zeile = karten_zeile(&t, u, a);
        if text.len() + zeile.len() > 30_000 {
            break;
        }
        text.push_str(&zeile);
    }
    Ok(text)
}

fn verdichten(d: &Arc<Dienst>, e: &Einstellungen) -> Result<bool> {
    let con = crate::db::oeffnen(&d.db)?;
    let Some((b, fp, _)) = wartende_bereiche(&con)?.into_iter().next() else { return Ok(false) };
    status(d, &format!("Schreibt Übersichtskarte „{b}“"));
    let text = bereich_text(&con, &b)?;
    let (lauf, karte) = protokolliert(&con, e, &e.verdichten, "karte", &b, &format!("{}{TRENNER}{text}", karte_prompt(&e.schreiber)))?;
    if karte.trim().is_empty() {
        bail!("leere Karte");
    }
    let inhalt = format!("# Übersicht: {b}\n\n{}\n\n*Stand {}*", karte.trim(), &jetzt()[..10]);
    d.schreiben(|con| {
        einlesen::eigen_setzen(con, &einlesen::eigen_pfad(KARTEN_BEREICH, &b), &format!("Übersicht: {b}"), Some(&inhalt), "karte", "Verdichten")?;
        con.execute("INSERT OR REPLACE INTO karten VALUES (?1, ?2, ?3)", params![b, fp, jetzt()])?;
        con.execute("UPDATE schreiber_laeufe SET eintraege=1 WHERE id=?1", [lauf])?;
        Ok(())
    })?;
    Ok(true)
}

/// After a failure the helper waits, longer each time: a writer that is not signed in or has no
/// quota left does not get better by being asked every minute.
struct Pause {
    bis: Option<std::time::Instant>,
    fehler: u32,
    text: String,
    seit: Option<std::time::SystemTime>,
}
static PAUSE: std::sync::Mutex<Pause> = std::sync::Mutex::new(Pause { bis: None, fehler: 0, text: String::new(), seit: None });

/// The writer's trouble that still stands, until a step succeeds. The status line alone does not
/// tell: it goes on to "waits until the AI is quiet" while nothing has been solved.
pub fn fehler() -> Option<Value> {
    let p = PAUSE.lock().unwrap();
    (!p.text.is_empty()).then(|| {
        let (art, wer) = fehler_art(&p.text);
        json!({"text": p.text, "art": art, "wer": wer})
    })
}

/// Signed in since the failure? Then waiting for hours would only keep an old message on show.
fn neu_angemeldet(p: &Pause) -> bool {
    let (art, wer) = fehler_art(&p.text);
    art == "anmelden" && p.seit.zip(ki::anmeldung_zeit(wer)).is_some_and(|(seit, neu)| neu > seit)
}

/// Minutes to wait after the n-th failure in a row.
pub fn wartezeit_min(fehler: u32) -> u64 {
    match fehler {
        0 | 1 => 5,
        2 => 15,
        3 => 60,
        4 => 180,
        _ => 360,
    }
}

/// Stops the learning model at the end of a step unless there is probably more to do.
struct Halten(bool);
impl Drop for Halten {
    fn drop(&mut self) {
        if !self.0 {
            lernmodell::beenden();
        }
    }
}

/// Ok(None) = the learning model may start; otherwise what it waits for, or why it can not.
fn eigen_bereit(d: &Dienst) -> Result<Option<String>> {
    let (modelle, name) = (d.e.modelle(), &d.e.lern_modell);
    // after an update of Neurogram the program may be a newer one: fetch it, the model stays
    if lernmodell::programm_fehlt(&modelle, name) {
        lernmodell::holen(&modelle, name, &|_, _| {})?;
    }
    if !lernmodell::da(&modelle, name) {
        return Ok(Some("Das Lernmodell ist noch nicht geladen.".into()));
    }
    if let Some(grund) = d.im_weg() {
        return Ok(Some(format!("Wartet: {grund}")));
    }
    Ok(lernmodell::ruht().then(|| "Wartet: von Hand freigegeben".into()))
}

/// A step failed: say so, and wait longer each time before the next try.
fn gescheitert(d: &Dienst, sofort: bool, text: &str) {
    let mut p = PAUSE.lock().unwrap();
    // the log gets the error once, not once a minute
    if p.text != text {
        pfade::melden(&format!("Helfer: {text}"));
    }
    // trying again by hand does not make the pauses longer
    if !sofort || p.fehler == 0 {
        p.fehler += 1;
    }
    let min = wartezeit_min(p.fehler);
    p.bis = Some(std::time::Instant::now() + Duration::from_secs(60 * min));
    p.text = text.into();
    p.seit = Some(std::time::SystemTime::now());
    let um = chrono::Local::now() + chrono::Duration::minutes(min as i64);
    status(d, &format!("Fehler: {text} Nächster Versuch um {} Uhr.", um.format("%H:%M")));
}

/// When the last go was through (or, before the first one, when the service started).
static FERTIG: std::sync::Mutex<Option<chrono::DateTime<chrono::Local>>> = std::sync::Mutex::new(None);

/// A conversation is taken in once it has been quiet for ten minutes, and the look for it comes
/// every few minutes. The cards wait for that, or they would be written just before they change.
const KARTEN_RUHE: Duration = Duration::from_secs(13 * 60);

/// Is there work with an assistant that no go has followed yet? `ki`: when it last asked something.
fn gearbeitet(con: &Connection, ki: Option<chrono::DateTime<chrono::Local>>, start: chrono::DateTime<chrono::Local>, fertig: Option<chrono::DateTime<chrono::Local>>) -> Result<bool> {
    // conversations count too: not every tool asks Neurogram something on the way
    let gespraech = |ab: chrono::DateTime<chrono::Local>| -> Result<bool> {
        let sql = format!("SELECT EXISTS (SELECT 1 FROM quellen WHERE {} AND mtime > ?1)", einlesen::verlauf_sql("pfad"));
        Ok(con.query_row(&sql, [ab.timestamp()], |r| r.get(0))?)
    };
    let seit = |ab| -> Result<bool> { Ok(ki.is_some_and(|k| k > ab) || gespraech(ab)?) };
    let Some(fertig) = fertig else { return seit(start) };
    if seit(fertig)? {
        return Ok(true);
    }
    // the conversation of that work may only have been taken in after the go
    let Some((wo, ab, ab_datei)) = wartet_noch(con)? else { return Ok(false) };
    let sql = format!("SELECT EXISTS (SELECT 1 FROM quellen WHERE {wo} AND importiert > ?3)");
    Ok(con.query_row(&sql, params![ab, ab_datei, fertig.format("%Y-%m-%dT%H:%M:%S").to_string()], |r| r.get(0))?)
}

/// One step of work if the moment is right (or `sofort`: on request from the window).
/// true = there may be more to do right away.
pub fn ein_schritt(d: &Arc<Dienst>, sofort: bool) -> bool {
    static LAEUFT: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let Ok(_g) = LAEUFT.try_lock() else { return false };
    // remembered sentences: no model, no tokens, so no need to wait for a quiet moment
    if d.e.merksaetze && !d.importiert_gerade() {
        match crate::merk::sichten(d, &d.e) {
            Ok(n) if n > 0 => pfade::melden(&format!("Merksätze: {n} neu erkannt")),
            Ok(_) => {}
            Err(f) => pfade::melden(&format!("Merksätze: {f}")),
        }
    }
    if let Err(f) = crate::db::oeffnen(&d.db).and_then(|con| lernen_ab_pflegen(&con, d.e.lernen != "aus")) {
        pfade::melden(&format!("Helfer: {f}"));
    }
    if d.e.lernen == "aus" && d.e.verdichten == "aus" {
        status(d, "");
        return false;
    }
    if !sofort {
        let mut p = PAUSE.lock().unwrap();
        if neu_angemeldet(&p) {
            *p = Pause { bis: None, fehler: 0, text: String::new(), seit: None };
        }
        if let Some(bis) = p.bis.filter(|b| *b > std::time::Instant::now()) {
            let um = chrono::Local::now() + chrono::Duration::seconds(bis.duration_since(std::time::Instant::now()).as_secs() as i64);
            status(d, &format!("Fehler: {} Nächster Versuch um {} Uhr.", p.text, um.format("%H:%M")));
            return false;
        }
    }
    let eigen = d.e.lernen == lernmodell::EIGEN || d.e.verdichten == lernmodell::EIGEN;
    // whatever ends this step early also ends the model: it holds memory only while it works
    let mut halten = Halten(false);
    // why the learning model can not work right now; the other writer is not held up by that
    let mut ohne_eigen = None;
    if eigen {
        if sofort {
            lernmodell::wecken();
        }
        let allein = [&d.e.lernen, &d.e.verdichten].iter().all(|w| *w == lernmodell::EIGEN || *w == "aus");
        ohne_eigen = match eigen_bereit(d) {
            Ok(grund) => grund,
            Err(f) if allein => {
                gescheitert(d, sofort, &f.to_string());
                return false;
            }
            Err(f) => Some(f.to_string()),
        };
        if let Some(grund) = ohne_eigen.as_ref().filter(|_| allein) {
            status(d, grund);
            return false;
        }
    }
    let ruhe = Duration::from_secs(60 * d.e.ruhe_min.max(1) as u64);
    if !sofort && (d.claude_zuletzt.lock().unwrap().elapsed() < ruhe || d.importiert_gerade()) {
        status(d, "Wartet, bis die KI ruht");
        return false;
    }
    if !sofort {
        let jetzt = chrono::Local::now();
        let ki = d.ki_vor_s().map(|s| jetzt - chrono::Duration::seconds(s as i64));
        let fertig = *FERTIG.lock().unwrap();
        match crate::db::oeffnen(&d.db).and_then(|con| gearbeitet(&con, ki, jetzt - chrono::Duration::seconds(d.start.elapsed().as_secs() as i64), fertig)) {
            Ok(true) => {}
            Ok(false) => {
                status(d, if fertig.is_some() { "Alles aktuell" } else { "Wartet, bis die KI ruht" });
                return false;
            }
            Err(f) => {
                gescheitert(d, sofort, &f.to_string());
                return false;
            }
        }
    }
    // the fine values fresh from the file: the window changes them without a restart
    let mut e = d.e.clone();
    e.schreiber = Einstellungen::laden().schreiber;
    if ohne_eigen.is_some() {
        for w in [&mut e.lernen, &mut e.verdichten] {
            if w == lernmodell::EIGEN {
                *w = "aus".into();
            }
        }
    }
    let (von, bis) = (e.schreiber.von_uhr.min(24), e.schreiber.bis_uhr.min(24));
    if !sofort && von != bis {
        let h = chrono::Timelike::hour(&chrono::Local::now());
        let drin = if von < bis { h >= von && h < bis } else { h >= von || h < bis };
        if !drin {
            status(d, &format!("Wartet auf das Zeitfenster ({von} bis {bis} Uhr)"));
            return false;
        }
    }
    let mut erg = Ok(false);
    if e.lernen != "aus" {
        erg = lernen(d, &e);
    }
    let karten_warten = !sofort && e.lernen != "aus" && d.claude_zuletzt.lock().unwrap().elapsed() < KARTEN_RUHE;
    if matches!(erg, Ok(false)) && e.verdichten != "aus" {
        if karten_warten {
            status(d, "Wartet, bis die KI ruht");
            return false;
        }
        erg = verdichten(d, &e);
    }
    match erg {
        Ok(arbeit) => {
            *PAUSE.lock().unwrap() = Pause { bis: None, fehler: 0, text: String::new(), seit: None };
            halten.0 = arbeit;
            status(d, if arbeit { "Arbeitet" } else { "Alles aktuell" });
            // a writer that could not work now (a game needs the memory) still has its part to do
            if !arbeit && !sofort && ohne_eigen.is_none() {
                *FERTIG.lock().unwrap() = Some(chrono::Local::now());
            }
            arbeit
        }
        // stopped on purpose, nothing is lost: the same conversation comes again
        Err(f) if f.to_string() == lernmodell::UNTERBROCHEN => {
            status(d, lernmodell::UNTERBROCHEN);
            false
        }
        Err(f) => {
            gescheitert(d, sofort, &f.to_string());
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ohne_kontingent_geht_kein_chat_verloren() {
        for t in ["Claude AI usage limit reached|1766430000", "You've hit your limit · resets 5pm", "Credit balance is too low"] {
            assert_eq!(abgewiesen("claude", t).as_deref(), Some(kontingent("claude")), "{t}");
        }
        assert!(abgewiesen("codex", r#"{"type":"usage_limit_reached"}"#).is_some());
        // real answers, also one about limits, and other writers
        assert!(abgewiesen("claude", r#"[{"titel":"Rate limit","text":"100 je Minute"}]"#).is_none());
        assert!(abgewiesen("claude", "[]").is_none() && abgewiesen("claude", "Nichts Dauerhaftes.").is_none());
        assert!(abgewiesen("lokal", "rate limit").is_none());
    }

    #[test]
    fn fehler_auf_der_normalen_ausgabe_wird_gelesen() {
        // the Claude program writes this to its normal output and leaves the error channel empty
        let t = cli_fehler("claude", "Not logged in · Please run /login".as_bytes(), b"");
        assert!(t.contains("nicht angemeldet"), "{t}");
        assert!(t.contains("/login"));
    }

    #[test]
    fn meldungen_werden_richtig_zugeordnet() {
        let art = |t: &str| fehler_art(&cli_fehler("claude", t.as_bytes(), b"")).0;
        for t in ["Not logged in · Please run /login", "Login expired · Please run /login", "Login reached its time limit · Please run /login", "API Error: 401 Invalid authentication credentials"] {
            assert_eq!(art(t), "anmelden", "{t}");
        }
        // a used-up plan and a network hiccup are no reason to sign in again
        for t in ["You've hit your session limit · resets 3pm · /login to switch accounts", "Usage limit reached"] {
            assert_eq!(art(t), "kontingent", "{t}");
        }
        assert_eq!(art("Authentication error · This may be a temporary network issue"), "sonst");
        assert_eq!(fehler_art("Das Sprachmodell unter http://127.0.0.1:11434/v1 antwortet nicht: x").0, "lokal");
    }

    #[test]
    fn leerer_abbruch_hat_einen_text() {
        assert!(!cli_fehler("claude", b"", b"  ").is_empty());
        assert!(cli_fehler("claude", b"", b"boom").contains("boom"));
    }

    #[test]
    fn pausen_wachsen() {
        assert_eq!(wartezeit_min(1), 5);
        assert!(wartezeit_min(2) > wartezeit_min(1));
        assert!(wartezeit_min(3) > wartezeit_min(2));
        assert_eq!(wartezeit_min(9), 360);
    }

    fn speicher() -> (std::path::PathBuf, Connection) {
        static NR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let p = std::env::temp_dir().join(format!("ng-helfer-{}-{}.ng", std::process::id(), NR.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let _ = std::fs::remove_file(&p);
        let con = crate::db::oeffnen(&p).unwrap();
        (p, con)
    }

    fn chat(con: &Connection, name: &str, zeichen: usize, vor_s: i64) {
        con.execute(
            "INSERT INTO quellen(pfad, art, titel, hash, geaendert, importiert, mtime, inhalt) VALUES (?1,'chat',?2,?2,'2026-01-01',?3,?4,?5)",
            params![format!("{}{name}", if name.starts_with("codex") { einlesen::CODEX_PRAEFIX } else { einlesen::VERLAUF_PRAEFIX }), name, jetzt(), chrono::Local::now().timestamp() - vor_s, "ä".repeat(zeichen)],
        )
        .unwrap();
    }

    #[test]
    fn verbrauch_wie_claude_ihn_meldet() {
        let l = claude_antwort(
            r#"{"type":"result","is_error":false,"result":" [] ","usage":{"input_tokens":1,"output_tokens":1},
            "modelUsage":{"claude-haiku-x":{"inputTokens":900,"outputTokens":120,"cacheReadInputTokens":300,"cacheCreationInputTokens":50},"klein":{"inputTokens":10,"outputTokens":5}}}"#,
            "haiku",
            4000,
        )
        .unwrap();
        assert_eq!((l.text.as_str(), l.modell.as_str(), l.ein, l.cache, l.aus, l.gemessen), ("[]", "claude-haiku-x", 1260, 300, 125, true));
        assert!(l.fehler.is_none());
        // older versions: only the sum
        let l = claude_antwort(r#"{"type":"result","result":"x","usage":{"input_tokens":7,"cache_read_input_tokens":3,"output_tokens":2}}"#, "haiku", 40).unwrap();
        assert_eq!((l.ein, l.cache, l.aus, l.gemessen, l.modell.as_str()), (10, 3, 2, true, "haiku"));
        // no count at all: estimated and marked as such
        let l = claude_antwort(r#"{"type":"result","result":"abcd"}"#, "haiku", 40).unwrap();
        assert_eq!((l.ein, l.aus, l.gemessen), (10, 1, false));
        assert!(claude_antwort("[]", "haiku", 1).is_none());
        assert!(claude_antwort("einfach Text", "haiku", 1).is_none());
    }

    #[test]
    fn verbrauch_wie_codex_ihn_meldet() {
        let l = codex_antwort(
            "{\"type\":\"thread.started\",\"thread_id\":\"x\"}\n{\"type\":\"turn.started\"}\n{\"type\":\"error\",\"message\":\"Reconnecting... 1/5\"}\n\
             {\"type\":\"item.completed\",\"item\":{\"id\":\"0\",\"type\":\"agent_message\",\"text\":\"Ich lese.\"}}\n{\"type\":\"item.completed\",\"item\":{\"id\":\"1\",\"type\":\"agent_message\",\"text\":\" [] \"}}\n\
             {\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":5200,\"cached_input_tokens\":1000,\"output_tokens\":90,\"reasoning_output_tokens\":20}}\n",
            "gpt-6-luna",
            4000,
        );
        assert_eq!((l.text.as_str(), l.modell.as_str(), l.ein, l.cache, l.aus, l.gemessen, l.fehler), ("[]", "gpt-6-luna", 5200, 1000, 90, true, None));
        // the real messages of Codex 0.179
        let aus = |m: &str| codex_antwort(&json!({"type": "turn.failed", "error": {"message": m}}).to_string(), "m", 4000);
        let l = aus("unexpected status 401 Unauthorized: Your authentication token has been invalidated. Please try signing in again., url: x");
        assert_eq!((fehler_art(l.fehler.as_deref().unwrap()), l.ein, l.gemessen), (("anmelden", "codex"), 0, true));
        let l = aus("You’ve hit your usage limit. Upgrade to Pro (https://chatgpt.com/explore/pro) or try again at Dec 23rd, 2026 4:26 AM.");
        assert_eq!((fehler_art(l.fehler.as_deref().unwrap()), l.ein), (("kontingent", "codex"), 0));
        // broke off on the way: it may have used tokens, so an estimate stands there
        let l = aus("stream disconnected before completion");
        assert_eq!((l.fehler.as_deref(), l.ein, l.gemessen), (Some("Codex meldet: stream disconnected before completion"), 1000 + CODEX_RAHMEN, false));
        assert!(codex_antwort("", "m", 40).fehler.is_some());
        assert_eq!(fehler_art(&cli_fehler("codex", b"", b"Error: Not logged in. Run `codex login` or set CODEX_API_KEY.")), ("anmelden", "codex"));
    }

    #[test]
    fn kleines_modell_von_codex() {
        let l = r#"WARNING: x
            {"models":[{"slug":"gpt-6.3-astra","visibility":"list","priority":1},{"slug":"gpt-6.2-sol","visibility":"list","priority":2},{"slug":"gpt-6-sol","visibility":"list","priority":7},
            {"slug":"gpt-7-luna","visibility":"hide","priority":0},{"slug":"gpt-5.6-luna","visibility":"list","priority":11},{"slug":"gpt-6-luna","visibility":"list","priority":8}]}"#;
        assert_eq!(codex_modell(l, "sparsam").as_deref(), Some("gpt-6-luna"));
        assert_eq!(codex_modell(l, "gruendlich").as_deref(), Some("gpt-6.2-sol"));
        assert_eq!(codex_modell("Error", "sparsam"), None);
        assert_eq!(codex_modell(r#"{"models":[]}"#, "sparsam"), None);
    }

    #[test]
    fn fehlgeschlagener_lauf_behaelt_seinen_verbrauch() {
        let l = claude_antwort(r#"{"type":"result","is_error":true,"result":"Not logged in","usage":{"input_tokens":0,"output_tokens":0},"modelUsage":{}}"#, "haiku", 40).unwrap();
        assert!(l.fehler.as_deref().unwrap().contains("nicht angemeldet"));
        assert_eq!(l.ein + l.aus, 0);
        let l = claude_antwort(r#"{"type":"result","is_error":true,"subtype":"error_max_turns","usage":{"input_tokens":500,"output_tokens":20}}"#, "haiku", 40).unwrap();
        assert!(l.fehler.is_some());
        assert_eq!((l.ein, l.aus), (500, 20));
    }

    #[test]
    fn protokoll_und_summen() {
        let (p, con) = speicher();
        let l = Lauf { modell: "m".into(), ein: 1000, cache: 200, aus: 50, gemessen: true, ..Default::default() };
        lauf_notieren(&con, "lernen", "Chat A", "claude", &l, 3).unwrap();
        lauf_notieren(&con, "karte", "Projekte", "claude", &Lauf { fehler: Some("kaputt".into()), ..l.clone() }, 0).unwrap();
        lauf_notieren(&con, "lernen", "Chat B", "lokal", &Lauf { gemessen: false, ..l }, 1).unwrap();
        let k = kosten(&con, &Feinlernen::default()).unwrap();
        // the local model never mixes with what Claude used
        assert_eq!(k["gesamt"][0], json!({"wer": "claude", "laeufe": 2, "ein": 2000, "cache": 400, "aus": 100, "eintraege": 3, "fehler": 1, "gemessen": true}));
        assert_eq!(k["gesamt"][1]["wer"], "lokal");
        assert_eq!(k["gesamt"][1]["gemessen"], false);
        assert_eq!(k["heute"], k["gesamt"]);
        assert_eq!(k["laeufe"].as_array().unwrap().len(), 3);
        assert_eq!(k["laeufe"][0]["titel"], "Chat B");
        drop(con);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn vorschau_rechnet_mit_den_eigenen_chats() {
        let (p, con) = speicher();
        chat(&con, "kurz", 4_000, 60);
        chat(&con, "codex-lang", 100_000, 60);
        chat(&con, "alt", 100_000, 40 * 86_400);
        let f = Feinlernen::default();
        let k = kosten(&con, &f).unwrap();
        assert_eq!(k["vorschau"]["claude"]["chats"], 2);
        let je = k["vorschau"]["claude"]["je_chat"].as_u64().unwrap();
        // (4,000 + 40,000 read characters) / 2 / 4, plus the instruction and the answer
        assert!((5_500..7_000).contains(&je), "{je}");
        assert_eq!(k["vorschau"]["claude"]["token"].as_u64().unwrap(), 2 * je);
        // Codex adds its own instructions to every run, and the forecast says so
        assert_eq!(k["vorschau"]["codex"]["je_chat"].as_u64().unwrap(), je + CODEX_RAHMEN);
        assert_eq!(k["vorschau"]["codex"]["token"].as_u64().unwrap(), 2 * (je + CODEX_RAHMEN));
        assert!(k["vorschau"]["claude"]["hoechstens"].as_u64().unwrap() > 10_000);
        let k = kosten(&con, &Feinlernen { min_zeichen: 5_000, ..f }).unwrap();
        assert_eq!(k["vorschau"]["claude"]["chats"], 1);
        drop(con);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn ein_durchgang_nach_der_arbeit() {
        let (p, con) = speicher();
        lernen_ab_pflegen(&con, true).unwrap();
        con.execute("UPDATE meta SET wert='2020-01-01T00:00:00' WHERE schluessel='lernen_ab'", []).unwrap();
        let min = |m: i64| chrono::Local::now() - chrono::Duration::minutes(m);
        let start = min(60);
        // last night's conversation still waits: starting the PC is no reason to begin
        chat(&con, "gestern", 100, 10 * 3600);
        assert!(!gearbeitet(&con, None, start, None).unwrap());
        // worked since the start, by a question or by a conversation of a tool that asks nothing
        assert!(gearbeitet(&con, Some(min(20)), start, None).unwrap());
        chat(&con, "codex-heute", 100, 30 * 60);
        assert!(gearbeitet(&con, None, start, None).unwrap());
        // the go is through: quiet until the next question
        con.execute("UPDATE quellen SET importiert='2020-01-02T00:00:00'", []).unwrap();
        assert!(!gearbeitet(&con, Some(min(20)), start, Some(min(5))).unwrap());
        assert!(gearbeitet(&con, Some(min(2)), start, Some(min(5))).unwrap());
        // taken in only after the go
        con.execute("UPDATE quellen SET importiert=?1 WHERE titel='codex-heute'", [jetzt()]).unwrap();
        assert!(gearbeitet(&con, Some(min(20)), start, Some(min(5))).unwrap());
        drop(con);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn karten_nur_wenn_sich_lesbares_geaendert_hat() {
        let (p, con) = speicher();
        for i in 0..5 {
            con.execute("INSERT INTO quellen(pfad, art, titel, hash, geaendert, importiert) VALUES (?1,'wissen',?2,?2,'2026-01-01','x')", params![format!("Projekte/{i}.md"), format!("n{i}")]).unwrap();
        }
        let warten = || wartende_bereiche(&con).unwrap();
        let karte = |fp: &str, vor_h: i64| {
            let stand = (chrono::Local::now() - chrono::Duration::hours(vor_h)).format("%Y-%m-%dT%H:%M:%S").to_string();
            con.execute("INSERT OR REPLACE INTO karten VALUES ('Projekte', ?1, ?2)", params![fp, stand]).unwrap();
        };
        let fp = warten()[0].1.clone(); // no card yet: due at once
        karte(&fp, 48);
        assert!(warten().is_empty());
        // changed only where the writer does not look
        con.execute("UPDATE quellen SET hash='anders' WHERE titel='n1'", []).unwrap();
        assert!(warten().is_empty());
        // changed visibly: due, but not twice within a day
        con.execute("UPDATE quellen SET titel='neuer Titel' WHERE titel='n1'", []).unwrap();
        assert_eq!(warten().len(), 1);
        karte(&fp, 3);
        assert!(warten().is_empty());
        // a card from an older version with nothing changed since is left alone
        let mut alt = sha1_smol::Sha1::new();
        for h in ["n0", "anders", "n2", "n3", "n4"] {
            alt.update(h.as_bytes());
        }
        karte(&alt.digest().to_string(), 48);
        assert!(warten().is_empty());
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn aus_und_wieder_an_liest_nichts_nach() {
        let (p, con) = speicher();
        lernen_ab_pflegen(&con, true).unwrap();
        con.execute("UPDATE meta SET wert='2020-01-01T00:00:00' WHERE schluessel='lernen_ab'", []).unwrap();
        lernen_ab_pflegen(&con, true).unwrap(); // stays while it is on
        chat(&con, "a", 100, 3600);
        assert!(naechster_chat(&con).unwrap().is_some());
        assert_eq!(wartende_chats(&con).unwrap(), 1);
        con.execute("INSERT INTO ausgewertet SELECT pfad, '' FROM quellen", []).unwrap();
        assert_eq!(wartende_chats(&con).unwrap(), 0);
        con.execute("DELETE FROM ausgewertet", []).unwrap();
        lernen_ab_pflegen(&con, false).unwrap();
        assert!(naechster_chat(&con).unwrap().is_none());
        lernen_ab_pflegen(&con, true).unwrap();
        // the conversation is an hour old, only its import is new
        con.execute("UPDATE quellen SET importiert='2099-01-01T00:00:00'", []).unwrap();
        assert!(naechster_chat(&con).unwrap().is_none());
        chat(&con, "codex-b", 100, -5);
        con.execute("UPDATE quellen SET importiert='2099-01-01T00:00:00'", []).unwrap();
        assert_eq!(naechster_chat(&con).unwrap().unwrap().1, "codex-b");
        drop(con);
        let _ = std::fs::remove_file(p);
    }
}
