//! What the memory keeps by itself, without a language model.
//!
//! - Remembered sentences: lasting wishes and corrections the user states in a conversation
//!   ("from now on ...", "never again ..."), kept word for word together with their source.
//!   The conversation stays as it is; the sentence is a pointer into it, not a replacement.
//! - The core: what the assistant gets at the start of every session. It is put together from
//!   the user's own lines, what was learned, a map of the memory and what changed lately.
use std::sync::{Arc, LazyLock};

use anyhow::Result;
use regex::Regex;
use rusqlite::{Connection, OptionalExtension, params};
use serde::Serialize;

use crate::db::EIGEN;
use crate::dienst::Dienst;
use crate::einlesen;
use crate::pfade::Einstellungen;

/// Kinds of memories. The first two come from the user's own words and belong into the core.
pub const SORTEN: [&str; 7] = ["vorliebe", "korrektur", "entscheidung", "fakt", "ablauf", "erlebnis", "aufgabe"];

/// A lasting wish: the user says how it should be from now on.
static WUNSCH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(\bmerke? dir\b|\bmerkt euch\b|\bab (jetzt|sofort|heute)\b|\bin zukunft\b|\bkünftig\b|\bzukünftig\b|\bnie wieder\b|\bnie mehr\b",
        r"|\bich (will|möchte|moechte|mag) (das |es |hier |da |bitte |auch |aber )?(kein|keine|keinen|keinerlei|nicht|nie|niemals|immer|nur)\b",
        r"|\bbitte (nie|niemals|immer|nicht mehr)\b|\bsollst du (nie|niemals|immer|nicht)\b|\bdu sollst (nie|niemals|immer|nicht)\b",
        r"|\bfrom now on\b|\bgoing forward\b|\bin (the )?future\b|\bnever again\b|\bremember (that|this|to)\b",
        r"|\bi (don't|do not|never|always|only) want\b|\bi('d| would)? prefer\b|\bplease (never|always|don't ever|do not ever)\b)",
    ))
    .unwrap()
});

/// A correction: the user says it again, or says that something was wrong.
static KORREKTUR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)(\bwie oft noch\b|\bschon (so )?(oft|öfter|öfters|mehrfach|mehrmals|x-?mal|\d+ ?-?mal) gesagt\b",
        r"|\bhab(e)? ich (dir )?(doch )?(schon|bereits) gesagt\b|\bich habe dir (doch )?schon\b|\bhab ich doch gesagt\b",
        r"|\bi (already|just) told you\b|\bas i (already )?said\b|\bhow many times\b|\bi said (no|not|don't)\b)",
    ))
    .unwrap()
});

static SATZ: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^.!?\n]+[.!?]*").unwrap());

#[derive(Debug, Clone, PartialEq)]
pub struct Merksatz {
    pub sorte: &'static str,
    pub text: String,
    /// When it was said ("YYYY-MM-DD HH:MM").
    pub zeit: String,
}

/// The user's messages of one stored conversation, as (time, text). A message starts with a
/// heading "## name · time"; Claude's own messages are skipped.
fn nutzer_nachrichten(inhalt: &str) -> Vec<(String, String)> {
    let mut aus: Vec<(String, String)> = Vec::new();
    let mut offen: Option<(bool, String, String)> = None;
    for zeile in inhalt.lines() {
        if let Some((wer, zeit)) = zeile.strip_prefix("## ").and_then(|k| k.rsplit_once(" · ")) {
            if let Some((true, z, t)) = offen.take() {
                aus.push((z, t));
            }
            offen = Some((!matches!(wer.trim(), "Claude" | "Codex"), zeit.trim().to_string(), String::new()));
        } else if let Some((_, _, t)) = offen.as_mut() {
            t.push_str(zeile);
            t.push('\n');
        }
    }
    if let Some((true, z, t)) = offen {
        aus.push((z, t));
    }
    aus
}

fn zeichen(s: &str) -> usize {
    s.chars().count()
}

/// Lasting wishes and corrections in the user's messages of one conversation, newest last.
/// Deliberately strict: a sentence must say that it is meant to last. Pasted material (long
/// messages, code, logs) is not a wish.
pub fn merksaetze(inhalt: &str) -> Vec<Merksatz> {
    let mut aus = Vec::new();
    for (zeit, roh) in nutzer_nachrichten(inhalt) {
        let text = roh.trim();
        let n = zeichen(text);
        if !(12..=900).contains(&n) || text.contains("```") || text.starts_with('<') || text.lines().count() > 14 {
            continue;
        }
        let (wunsch, korr) = (WUNSCH.find(text), KORREKTUR.find(text));
        let Some(stelle) = wunsch.or(korr) else { continue };
        // The sentence that says it. A short one takes its neighbour along (it often holds
        // what "remember that" points at); the rest of the message is a different matter.
        let saetze: Vec<(usize, &str)> = SATZ.find_iter(text).map(|m| (m.start(), m.as_str().trim())).filter(|(_, s)| !s.is_empty()).collect();
        if saetze.is_empty() {
            continue;
        }
        let i = saetze.iter().rposition(|(a, _)| *a <= stelle.start()).unwrap_or(0);
        let mut teil = saetze[i].1.to_string();
        if zeichen(&teil) < 45 && i > 0 && !saetze[i - 1].1.ends_with('?') {
            teil = format!("{} {teil}", saetze[i - 1].1);
        }
        // a line that stops at a comma or colon goes on in the next one
        let mut j = i;
        while (teil.ends_with(',') || teil.ends_with(':')) && j + 1 < saetze.len() && zeichen(&teil) < 320 {
            j += 1;
            teil = format!("{teil} {}", saetze[j].1);
        }
        if zeichen(&teil) < 45 && j + 1 < saetze.len() && !saetze[j + 1].1.ends_with('?') {
            teil = format!("{teil} {}", saetze[j + 1].1);
        }
        let teil = teil.split_whitespace().collect::<Vec<_>>().join(" ");
        let satz: String = if zeichen(&teil) > 320 { teil.chars().take(320).collect() } else { teil };
        if zeichen(&satz) < 12 || !hat_inhalt(&satz) {
            continue;
        }
        aus.push(Merksatz { sorte: if korr.is_some() { "korrektur" } else { "vorliebe" }, text: satz, zeit });
    }
    aus
}

/// Words that carry no content of their own in a wish.
const LEER: [&str; 40] = [
    "merk", "merke", "merkt", "euch", "bitte", "danke", "okay", "also", "auch", "aber", "noch", "dann", "jetzt", "immer", "nicht", "kein", "keine", "keinen",
    "dies", "diese", "dieses", "sein", "kann", "soll", "sollst", "will", "möchte", "wieder", "mehr", "zukunft", "künftig", "zukünftig", "sofort", "heute",
    "remember", "that", "this", "please", "from", "want",
];

/// A wish must say what it is about: "remember that" alone points at something the sentence
/// does not hold.
fn hat_inhalt(satz: &str) -> bool {
    satz.split(|c: char| !c.is_alphanumeric()).filter(|w| zeichen(w) >= 4 && !LEER.contains(&w.to_lowercase().as_str())).count() >= 2
}

/// Said again with a few words more or less: the same memory.
fn schon_da(bekannt: &std::collections::HashSet<String>, n: &str) -> bool {
    bekannt.contains(n) || (n.len() >= 24 && bekannt.iter().any(|b| b.len() >= 24 && (b.contains(n) || n.contains(b.as_str()))))
}

/// The same sentence said twice is one memory: letters and digits only, lower case.
pub fn norm(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn titel_aus(text: &str) -> String {
    let mut t = String::new();
    for w in text.split_whitespace().take(7) {
        if zeichen(&t) + zeichen(w) > 46 {
            break;
        }
        if !t.is_empty() {
            t.push(' ');
        }
        t.push_str(w);
    }
    let t = t.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    if t.is_empty() { "Merksatz".into() } else { t }
}

fn jetzt() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn tag(zeit: &str) -> String {
    // "YYYY-MM-DD ..." -> "DD.MM.YYYY"
    let z: Vec<&str> = zeit.get(..10).unwrap_or("").split('-').collect();
    if z.len() == 3 { format!("{}.{}.{}", z[2], z[1], z[0]) } else { String::new() }
}

/// Bereich (folder below neurogram/) of a kind of memory.
pub fn bereich_von(sorte: &str) -> &'static str {
    match sorte {
        "vorliebe" => "Vorlieben",
        "korrektur" => "Korrekturen",
        "entscheidung" => "Entscheidungen",
        "ablauf" => "Abläufe",
        "erlebnis" => "Erlebnisse",
        "aufgabe" => "Aufgaben",
        _ => "Gemerkt",
    }
}

/// Notes what kind of memory a note of Neurogram's own is, how important, and how it came about
/// ("woertlich": read from the source word for word, "gefolgert": written by a model).
pub fn eintragen(con: &Connection, pfad: &str, sorte: &str, gewicht: i64, wie: &str, quelle: &str, text: &str, zeit: &str) -> Result<()> {
    let sorte = if SORTEN.contains(&sorte) { sorte } else { "fakt" };
    con.execute(
        "INSERT INTO merksaetze(pfad, sorte, gewicht, wie, quelle, text, norm, zeit) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
         ON CONFLICT(pfad) DO UPDATE SET sorte=?2, gewicht=?3, wie=?4, quelle=?5, text=?6, norm=?7, zeit=?8",
        params![pfad, sorte, gewicht.clamp(1, 3), wie, quelle, text, norm(text), zeit],
    )?;
    Ok(())
}

/// Looks through finished conversations for remembered sentences. No model, no tokens.
/// Returns how many were kept.
pub fn sichten(d: &Arc<Dienst>, e: &Einstellungen) -> Result<usize> {
    let con = crate::db::oeffnen(&d.db)?;
    let tage = e.schreiber.rueckblick_tage.clamp(1, 3650) as i64;
    let ab = (chrono::Local::now() - chrono::Duration::days(tage)).format("%Y-%m-%d").to_string();
    let chats: Vec<(String, String, String, String)> = {
        let mut st = con.prepare(&format!(
            "SELECT q.pfad, q.titel, q.inhalt, q.hash FROM quellen q LEFT JOIN gesichtet g ON g.pfad=q.pfad
             WHERE {} AND q.inhalt IS NOT NULL AND coalesce(q.geaendert,'') >= ?1 AND (g.hash IS NULL OR g.hash<>q.hash)
             ORDER BY q.geaendert DESC LIMIT 60",
            einlesen::verlauf_sql("q.pfad")
        ))?;
        st.query_map(params![ab], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<rusqlite::Result<_>>()?
    };
    if chats.is_empty() {
        return Ok(0);
    }
    // what is already known (also what the user threw out: it must not come back)
    let mut bekannt: std::collections::HashSet<String> = {
        let mut st = con.prepare("SELECT norm FROM merksaetze")?;
        st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?
    };
    let mut neu: Vec<(Merksatz, String, String)> = Vec::new();
    for (pfad, titel, inhalt, _) in &chats {
        let mut gefunden = merksaetze(inhalt);
        // the last word counts: at most three from one conversation, the newest
        let ab = gefunden.len().saturating_sub(3);
        for m in gefunden.drain(ab..) {
            let n = norm(&m.text);
            if !schon_da(&bekannt, &n) {
                bekannt.insert(n);
                neu.push((m, pfad.clone(), titel.clone()));
            }
        }
    }
    let schreiben = |con: &Connection| -> Result<usize> {
        let mut n = 0;
        for (m, chat, chat_titel) in &neu {
            let titel = titel_aus(&m.text);
            let mut pfad = einlesen::eigen_pfad(bereich_von(m.sorte), &titel);
            let mut nr = 2;
            while con.query_row("SELECT 1 FROM quellen WHERE pfad=?1", [&pfad], |_| Ok(())).optional()?.is_some() {
                pfad = einlesen::eigen_pfad(bereich_von(m.sorte), &format!("{titel} {nr}"));
                nr += 1;
            }
            let inhalt = format!("# {titel}\n\n> {}\n\nGesagt am {} im Gespräch „{}“. Wörtlich übernommen.", m.text, tag(&m.zeit), chat_titel.trim());
            einlesen::eigen_setzen(con, &pfad, &titel, Some(&inhalt), "neu", &format!("Merksatz aus: {}", chat_titel.trim()))?;
            eintragen(con, &pfad, m.sorte, if m.sorte == "korrektur" { 3 } else { 2 }, "woertlich", chat, &m.text, &m.zeit)?;
            n += 1;
        }
        let j = jetzt();
        for (pfad, _, _, hash) in &chats {
            con.execute("INSERT OR REPLACE INTO gesichtet(pfad, hash, zeit) VALUES (?1,?2,?3)", params![pfad, hash, j])?;
        }
        Ok(n)
    };
    // only a real change needs new vectors and a fresh index
    if neu.is_empty() { schreiben(&con) } else { d.schreiben(schreiben) }
}

// --- the core -------------------------------------------------------------------------------

#[derive(Serialize, Debug)]
pub struct Teil {
    /// "eigen", "gelernt", "karte" or "neu".
    pub name: &'static str,
    pub titel: &'static str,
    pub zeilen: Vec<String>,
}

fn bereich(pfad: &str) -> String {
    let p = pfad.strip_prefix(EIGEN).unwrap_or(pfad);
    p.split_once('/').map(|x| x.0.to_string()).unwrap_or_else(|| "Allgemein".into())
}

/// Fills `zeilen` while the budget (in characters) lasts; returns what is left of it.
fn fuellen(ziel: &mut Vec<String>, zeilen: impl IntoIterator<Item = String>, mut rest: usize) -> usize {
    for z in zeilen {
        let n = zeichen(&z) + 3;
        if n > rest {
            break;
        }
        rest -= n;
        ziel.push(z);
    }
    rest
}

const GELERNT: &str = "Said by the user (still valid)";
const KARTE: &str = "Map of the memory (details with recall)";
const NEU: &str = "Recently changed";

/// Fills one part with a heading: at most `anteil` for its lines, and never more than `rest`
/// together with the heading. Returns what is left of `rest`.
fn teil_fuellen(ziel: &mut Vec<String>, titel: &str, zeilen: Vec<String>, anteil: usize, rest: usize) -> usize {
    let platz = anteil.min(rest.saturating_sub(kopf_zeichen(titel)));
    let uebrig = fuellen(ziel, zeilen, platz);
    if ziel.is_empty() { rest } else { rest - kopf_zeichen(titel) - (platz - uebrig) }
}

/// What a part's heading takes in `kern_text`: the title, ":" and the line break.
fn kopf_zeichen(titel: &str) -> usize {
    zeichen(titel) + 2
}

/// The core as parts, each within its share of the token budget, headings included.
pub fn kern(con: &Connection, e: &Einstellungen) -> Result<Vec<Teil>> {
    let gesamt = e.kern_token.clamp(100, 20_000) as usize * 4;
    let mut rest = gesamt;
    let mut teile = Vec::new();

    // 1. the user's own lines: always first, always whole
    let mut eigen = Vec::new();
    let zeilen: Vec<String> = con.prepare("SELECT text FROM kern ORDER BY nr, id")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    rest = fuellen(&mut eigen, zeilen, rest);
    teile.push(Teil { name: "eigen", titel: "The user's own lines", zeilen: eigen });

    // 2. what the user said should last: pinned first, then wishes and corrections, newest first
    let mut gelernt = Vec::new();
    if e.kern_gelernt {
        let mut st = con.prepare(
            "SELECT m.text, m.zeit, m.sorte FROM merksaetze m WHERE m.kern >= 0 AND EXISTS (SELECT 1 FROM quellen q WHERE q.pfad=m.pfad)
             AND (m.kern = 1 OR (m.sorte IN ('vorliebe','korrektur') AND m.gewicht >= 2))
             ORDER BY m.kern DESC, m.gewicht DESC, m.zeit DESC LIMIT 60",
        )?;
        let zeilen: Vec<String> = st
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .filter_map(|z| z.ok())
            .map(|(t, z)| {
                let t: String = if zeichen(&t) > 260 { format!("{}…", t.chars().take(260).collect::<String>()) } else { t };
                let d = tag(&z);
                if d.is_empty() { t } else { format!("{t} ({d})") }
            })
            .collect();
        rest = teil_fuellen(&mut gelernt, GELERNT, zeilen, gesamt * 45 / 100, rest);
    }
    teile.push(Teil { name: "gelernt", titel: GELERNT, zeilen: gelernt });

    // 3. a map of the memory: which areas there are and their most important notes
    let mut karte = Vec::new();
    if e.kern_karte {
        let mut st = con.prepare(
            "SELECT q.pfad, q.titel, coalesce(n.zaehler,0) * 3 + (SELECT count(*) FROM dinge d JOIN verbindungen v ON v.nach=d.id WHERE d.quelle_id=q.id)
             FROM quellen q LEFT JOIN nutzung n ON n.pfad=q.pfad WHERE q.art='wissen'",
        )?;
        let mut je: std::collections::BTreeMap<String, Vec<(i64, String)>> = Default::default();
        for z in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))? {
            let (p, t, w) = z?;
            let b = bereich(&p);
            if p.starts_with(EIGEN) && matches!(b.as_str(), "Übersicht" | "Vorlieben" | "Korrekturen") {
                continue;
            }
            je.entry(b).or_default().push((w, t));
        }
        let mut bereiche: Vec<(String, Vec<(i64, String)>)> = je.into_iter().collect();
        bereiche.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
        let zeilen: Vec<String> = bereiche
            .into_iter()
            .take(14)
            .map(|(b, mut n)| {
                let zahl = n.len();
                n.sort_by(|x, y| y.0.cmp(&x.0).then(x.1.cmp(&y.1)));
                let oben: Vec<String> = n.into_iter().take(5).map(|x| x.1).collect();
                format!("{b} ({zahl}): {}{}", oben.join(", "), if zahl > 5 { ", …" } else { "" })
            })
            .collect();
        rest = teil_fuellen(&mut karte, KARTE, zeilen, gesamt * 30 / 100, rest);
    }
    teile.push(Teil { name: "karte", titel: KARTE, zeilen: karte });

    // 4. what changed in the last two weeks
    let mut neu = Vec::new();
    if e.kern_neu {
        let ab = (chrono::Local::now() - chrono::Duration::days(14)).format("%Y-%m-%d").to_string();
        let mut st = con.prepare(
            "SELECT titel, geaendert FROM quellen WHERE art='wissen' AND geaendert >= ?1 AND pfad NOT LIKE 'neurogram/Übersicht/%'
             AND pfad NOT LIKE 'neurogram/Vorlieben/%' AND pfad NOT LIKE 'neurogram/Korrekturen/%' ORDER BY geaendert DESC, titel LIMIT 12",
        )?;
        let zeilen: Vec<String> = st
            .query_map([ab], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            .filter_map(|z| z.ok())
            .map(|(t, g)| format!("{t} ({})", tag(&g).get(..6).unwrap_or("")))
            .collect();
        teil_fuellen(&mut neu, NEU, zeilen, gesamt * 12 / 100, rest);
    }
    teile.push(Teil { name: "neu", titel: NEU, zeilen: neu });
    Ok(teile)
}

/// The core as the text the assistant gets.
pub fn kern_text(teile: &[Teil]) -> String {
    let mut aus = String::new();
    for t in teile.iter().filter(|t| !t.zeilen.is_empty()) {
        if t.name == "neu" {
            aus.push_str(&format!("{}: {}\n", t.titel, t.zeilen.join(", ")));
            continue;
        }
        if t.name != "eigen" {
            aus.push_str(&format!("{}:\n", t.titel));
        }
        for z in &t.zeilen {
            aus.push_str(&format!("- {z}\n"));
        }
    }
    aus.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(nachrichten: &[(&str, &str)]) -> String {
        nachrichten.iter().map(|(wer, t)| format!("## {wer} · 2026-12-03 14:05\n\n{t}")).collect::<Vec<_>>().join("\n\n")
    }

    #[test]
    fn wunsch_wird_erkannt() {
        let c = chat(&[("Anna", "Ab jetzt bitte alle Antworten auf Deutsch."), ("Claude", "Gern, ab jetzt auf Deutsch.")]);
        let m = merksaetze(&c);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].sorte, "vorliebe");
        assert_eq!(m[0].text, "Ab jetzt bitte alle Antworten auf Deutsch.");
        assert_eq!(m[0].zeit, "2026-12-03 14:05");
    }

    #[test]
    fn korrektur_wird_erkannt() {
        let m = merksaetze(&chat(&[("Anna", "Ich habe dir schon öfter gesagt, ich will keinen Text auf dem Hintergrund.")]));
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].sorte, "korrektur");
    }

    #[test]
    fn englisch_wird_erkannt() {
        let m = merksaetze(&chat(&[("Sam", "From now on, use tabs instead of spaces in this repo."), ("Sam", "I prefer short commit messages.")]));
        assert_eq!(m.len(), 2);
    }

    #[test]
    fn nur_der_satz_der_es_sagt() {
        let m = merksaetze(&chat(&[("Anna", "Bunt soll es sein. Und lose Notizen dürfen auch zukünftig nicht mehr entstehen, bitte immer verknüpfen. Wo ist eigentlich die Liste von gestern?")]));
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].text, "Und lose Notizen dürfen auch zukünftig nicht mehr entstehen, bitte immer verknüpfen.");
    }

    #[test]
    fn zeile_mit_komma_geht_weiter() {
        let m = merksaetze(&chat(&[("Anna", "Merk dir, dass das schneller gehen muss,\nam besten ohne Neuladen und ohne Titel. Was kostet das?")]));
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].text, "Merk dir, dass das schneller gehen muss, am besten ohne Neuladen und ohne Titel.");
    }

    #[test]
    fn ohne_inhalt_kein_merksatz() {
        assert!(merksaetze(&chat(&[("Anna", "Okay danke, merk dir das für die Zukunft.")])).is_empty());
        assert!(merksaetze(&chat(&[("Anna", "Merk dir das bitte.")])).is_empty());
    }

    #[test]
    fn fast_gleich_ist_gleich() {
        let mut b = std::collections::HashSet::new();
        b.insert(norm("Mit Pausen, merk dir das, also Stellen nur mit Beat."));
        assert!(schon_da(&b, &norm("mit pausen merk dir das also stellen nur mit beat")));
        assert!(schon_da(&b, &norm("Mit Pausen, merk dir das, also Stellen nur mit Beat. Und mehr Bass.")));
        assert!(!schon_da(&b, &norm("Ab jetzt bitte alle Antworten auf Deutsch.")));
    }

    #[test]
    fn gewoehnliches_bleibt_draussen() {
        let c = chat(&[
            ("Anna", "Das passiert immer, wenn ich das Fenster öffne."),
            ("Anna", "Bau bitte die Suche um und miss das Ergebnis."),
            ("Codex", "Ab jetzt antworte ich immer auf Deutsch und kurz."),
            ("Claude", "Ab jetzt läuft der Dienst. Merk dir das nicht."),
            ("Anna", "```\nab jetzt\n```"),
        ]);
        assert!(merksaetze(&c).is_empty(), "{:?}", merksaetze(&c));
    }

    #[test]
    fn lange_nachricht_nur_der_satz_davor_und_der_satz() {
        let fuell = "Hier steht sehr viel anderes, das nichts zur Sache tut. ".repeat(8);
        let m = merksaetze(&chat(&[("Anna", &format!("{fuell}Gib den Bildschirm sofort wieder frei. Bitte merk dir das."))]));
        assert_eq!(m.len(), 1);
        assert!(m[0].text.ends_with("Gib den Bildschirm sofort wieder frei. Bitte merk dir das."), "{}", m[0].text);
        assert!(zeichen(&m[0].text) <= 420);
    }

    #[test]
    fn gleiches_ist_gleich() {
        assert_eq!(norm("Ab jetzt: Deutsch!"), norm("ab jetzt deutsch"));
    }

    #[test]
    fn kern_bleibt_in_seiner_grenze() {
        let p = std::env::temp_dir().join(format!("ng-kern-{}.ng", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let con = crate::db::oeffnen(&p).unwrap();
        for i in 0..200 {
            let (pfad, titel) = (format!("Bereich {}/{i}.md", i % 14), format!("Eine Notiz mit längerem Namen {i}"));
            con.execute("INSERT INTO quellen(pfad, art, titel, hash, geaendert, importiert) VALUES (?1,'wissen',?2,'x',?3,'x')", params![pfad, titel, jetzt()]).unwrap();
            eintragen(&con, &pfad, "vorliebe", 3, "woertlich", "", &format!("Wunsch {i}: bitte {}", "sehr ".repeat(i % 7)), &jetzt()).unwrap();
        }
        for (i, own) in ["Erste eigene Zeile. ".repeat(20), "Zweite eigene Zeile. ".repeat(20)].iter().enumerate() {
            con.execute("INSERT INTO kern(nr, text) VALUES (?1, ?2)", params![i as i64, own.trim()]).unwrap();
        }
        for token in [100, 300, 500, 800, 1500, 3000] {
            let e = Einstellungen { kern_token: token, ..Default::default() };
            let n = zeichen(&kern_text(&kern(&con, &e).unwrap()));
            assert!(n <= token as usize * 4, "{n} of {}", token * 4);
        }
        drop(con);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn titel_ist_kurz() {
        assert_eq!(titel_aus("Ab jetzt bitte alle Antworten auf Deutsch, und zwar immer."), "Ab jetzt bitte alle Antworten auf Deutsch");
    }
}
