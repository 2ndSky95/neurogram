//! The user's standing instruction files (CLAUDE.md, AGENTS.md, GEMINI.md): taken apart so
//! that nothing is lost when a short note about Neurogram takes their place.
//!
//! Every piece of such a file ends up in one of two places: the core (short, general lines
//! that go along with every session of every assistant) or a note in the memory (longer or
//! specific text, found when its topic comes up). The original stays next to it as `.old`.

use crate::anbinden::{self, Orte};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// An instruction file Neurogram knows how to take over.
pub struct Datei {
    pub id: &'static str,
    /// The assistant it belongs to.
    pub name: &'static str,
    pub pfad: PathBuf,
}

pub fn dateien(o: &Orte) -> Vec<Datei> {
    vec![
        Datei { id: "claude", name: "Claude Code", pfad: std::env::var_os("NEUROGRAM_CLAUDE_ORDNER").map(PathBuf::from).unwrap_or_else(|| o.heim.join(".claude")).join("CLAUDE.md") },
        Datei { id: "codex", name: "OpenAI Codex", pfad: o.im_heim(".codex/AGENTS.md") },
        Datei { id: "gemini", name: "Gemini CLI", pfad: o.heim.join(".gemini").join("GEMINI.md") },
    ]
}

fn alt(pfad: &std::path::Path) -> PathBuf {
    let mut n = pfad.file_name().unwrap_or_default().to_os_string();
    n.push(".old");
    pfad.with_file_name(n)
}

fn lesen(pfad: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(pfad).ok().map(|t| t.trim_start_matches('\u{feff}').replace("\r\n", "\n"))
}

/// The user's own part of a file: without our marked block; nothing at all if the whole file is ours.
fn eigenes(text: &str) -> String {
    if text.trim_start().starts_with(crate::claude::MARKE) {
        return String::new();
    }
    anbinden::regeln_ohne(text)
}

/// One piece of an instruction file.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Stueck {
    pub text: String,
    /// The headings above it, outermost first ("Server › Backup"); empty at the top of a file.
    #[serde(default)]
    pub ueberschrift: String,
    /// "kern", "notiz", or "da" (the core already holds this line). The window may also send "weg".
    pub art: String,
    /// The ids of the files it stands in.
    #[serde(default)]
    pub quellen: Vec<String>,
}

fn einzug(zeile: &str) -> usize {
    zeile.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum()
}

/// The text after a list marker ("- ", "* ", "+ ", "1. ", "2) "), if the line starts with one.
fn listenpunkt(zeile: &str) -> Option<&str> {
    let z = zeile.trim_start();
    for m in ["- ", "* ", "+ "] {
        if let Some(r) = z.strip_prefix(m) {
            return Some(r.trim());
        }
    }
    let ziffern = z.chars().take_while(char::is_ascii_digit).count();
    if (1..=3).contains(&ziffern) {
        let rest = &z[ziffern..];
        if let Some(r) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some(r.trim());
        }
    }
    None
}

fn ueberschrift(zeile: &str) -> Option<(usize, &str)> {
    let rauten = zeile.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&rauten) && zeile[rauten..].starts_with(' ') {
        return Some((rauten, zeile[rauten..].trim().trim_end_matches('#').trim()));
    }
    None
}

#[derive(PartialEq)]
enum Block {
    Nichts,
    Punkt,
    Absatz,
    Tabelle,
}

/// Takes a Markdown instruction file apart: (headings above, text) for every list item with
/// its sub-items, every paragraph, every table and every code block.
#[allow(unused_assignments)] // the macro resets the block kind even where the caller sets a new one
pub fn zerlegen(text: &str) -> Vec<(String, String)> {
    let text = eigenes(&text.trim_start_matches('\u{feff}').replace("\r\n", "\n"));
    let zeilen: Vec<&str> = text.lines().collect();
    // a single top heading is the title of the file, not a topic
    let titel_allein = zeilen.iter().filter(|z| ueberschrift(z).is_some_and(|(n, _)| n == 1)).count() == 1;
    let mut aus: Vec<(String, String)> = Vec::new();
    let mut kopf: Vec<(usize, String)> = Vec::new();
    let (mut jetzt, mut block, mut leer, mut zaun) = (String::new(), Block::Nichts, false, false);
    let pfad = |kopf: &Vec<(usize, String)>| kopf.iter().filter(|(n, _)| !(titel_allein && *n == 1)).map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(" › ");
    macro_rules! fertig {
        () => {
            let t = jetzt.trim().replace("**", "").replace("__", "");
            if t.chars().filter(|c| c.is_alphanumeric()).count() >= 4 {
                aus.push((pfad(&kopf), t));
            }
            jetzt.clear();
            block = Block::Nichts;
        };
    }
    let mut i = 0;
    // front matter belongs to the tool, not to the rules
    if zeilen.first().is_some_and(|z| z.trim() == "---") {
        if let Some(ende) = zeilen.iter().skip(1).position(|z| z.trim() == "---") {
            i = ende + 2;
        }
    }
    while i < zeilen.len() {
        let z = zeilen[i];
        i += 1;
        let t = z.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            // a code block stays whole and stays with the text that introduces it
            if !zaun && block == Block::Nichts {
                // "This is how it starts:" and its block are one piece
                if aus.last().is_some_and(|(k, t)| t.ends_with(':') && *k == pfad(&kopf)) {
                    jetzt = aus.pop().map(|(_, t)| t).unwrap_or_default();
                }
                block = Block::Absatz;
            }
            zaun = !zaun;
            jetzt.push('\n');
            jetzt.push_str(z);
            continue;
        }
        if zaun {
            jetzt.push('\n');
            jetzt.push_str(z);
            continue;
        }
        if t.is_empty() {
            if block == Block::Punkt {
                leer = true; // an indented line may still continue the item
            } else {
                fertig!();
            }
            continue;
        }
        if t.starts_with("<!--") && t.ends_with("-->") {
            continue;
        }
        if let Some((n, titel)) = ueberschrift(t) {
            fertig!();
            kopf.retain(|(m, _)| *m < n);
            kopf.push((n, titel.replace("**", "")));
            continue;
        }
        if t.len() >= 3 && (t.chars().all(|c| c == '-') || t.chars().all(|c| c == '*') || t.chars().all(|c| c == '_')) {
            fertig!();
            continue;
        }
        if let Some(p) = listenpunkt(z) {
            if einzug(z) >= 2 && block == Block::Punkt {
                jetzt.push_str(" – ");
                jetzt.push_str(p);
            } else {
                fertig!();
                jetzt.push_str(p);
                block = Block::Punkt;
            }
            leer = false;
            continue;
        }
        if t.starts_with('|') {
            if block != Block::Tabelle {
                fertig!();
                block = Block::Tabelle;
            } else {
                jetzt.push('\n');
            }
            jetzt.push_str(t);
            continue;
        }
        match block {
            // a line under a list item belongs to it while it is indented or follows directly
            Block::Punkt if einzug(z) >= 2 || !leer => {
                jetzt.push(' ');
                jetzt.push_str(t);
            }
            Block::Absatz => {
                jetzt.push(' ');
                jetzt.push_str(t);
            }
            _ => {
                fertig!();
                jetzt.push_str(t);
                block = Block::Absatz;
            }
        }
        leer = false;
    }
    fertig!();
    aus
}

/// Text that names something specific (a path, an address, a table, code) is reference
/// knowledge: the search finds it when it is needed, so it need not ride along every time.
fn speziell(t: &str) -> bool {
    if t.contains("://") || t.contains('\\') || t.contains("```") || t.contains('\n') || t.starts_with('|') {
        return true;
    }
    t.split_whitespace().any(|w| {
        let w = w.trim_matches(|c: char| matches!(c, '`' | '(' | ')' | ',' | ';' | ':' | '"' | '\'' | '.'));
        let teile: Vec<&str> = w.split('.').collect();
        let ip = teile.len() == 4 && teile.iter().all(|t| !t.is_empty() && t.len() <= 3 && t.chars().all(|c| c.is_ascii_digit()));
        let weg = w.len() > 3 && (w.starts_with('/') || w.starts_with("~/") || (w.contains('/') && w.rsplit('/').next().is_some_and(|n| n.contains('.'))));
        ip || weg
    })
}

fn norm(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The longest line the core takes over as it is.
const KERN_ZEICHEN: usize = 280;
/// A line that says "always" or "never" may be longer and may name a path: it is still a rule.
const DAUER_ZEICHEN: usize = 900;
const NEIN_ZEICHEN: usize = 500;

/// All pieces of the given files in reading order, the same line from two files only once,
/// each with a suggestion. `platz` is how many characters of the core may be filled.
pub fn sichten(quellen: &[(&str, String)], im_kern: &[String], mut platz: usize) -> Vec<Stueck> {
    let schon: std::collections::HashSet<String> = im_kern.iter().map(|z| norm(z)).collect();
    let mut aus: Vec<Stueck> = Vec::new();
    let mut ort: BTreeMap<String, usize> = BTreeMap::new();
    for (id, text) in quellen {
        for (kopf, t) in zerlegen(text) {
            let n = norm(&t);
            if let Some(&i) = ort.get(&n) {
                if !aus[i].quellen.iter().any(|q| q == id) {
                    aus[i].quellen.push(id.to_string());
                }
                continue;
            }
            let art = if schon.contains(&n) { "da" } else { "notiz" };
            ort.insert(n, aus.len());
            aus.push(Stueck { text: t, ueberschrift: kopf, art: art.into(), quellen: vec![id.to_string()] });
        }
    }
    // The core has limited room, so it is filled in order of how sure a piece is a standing
    // rule: first what says "always / never / every", then prohibitions, then short general lines.
    for stufe in [2u8, 1, 0] {
        for s in aus.iter_mut().filter(|s| s.art == "notiz") {
            let zeichen = s.text.chars().count();
            if rang(&s.text) == Some(stufe) && zeichen <= platz {
                platz -= zeichen;
                s.art = "kern".into();
            }
        }
    }
    aus
}

/// Words that say a line holds always ("always", "never", "every"), in the languages of the windows.
const DAUER: &[&str] = &[
    "immer", "nie", "niemals", "stets", "grundsätzlich", "ausnahmslos", "künftig", "ab jetzt",
    "always", "never", "from now on", "must",
    "toujours", "jamais", "siempre", "nunca", "jamás", "sempre", "altijd", "nooit",
    "zawsze", "nigdy", "vždy", "vždycky", "nikdy", "alltid", "aldrig", "altid", "aldri", "aina", "ei koskaan", "her zaman", "asla", "daima",
    "всегда", "никогда", "завжди", "ніколи", "πάντα", "ποτέ", "mindig", "soha", "mereu", "întotdeauna", "niciodată",
    "selalu", "tidak pernah", "jangan", "luôn", "không bao giờ", "हमेशा", "सदैव", "دائما", "دائمًا", "أبدا", "أبدًا",
];
/// The same for writing without spaces between words.
const DAUER_TEIL: &[&str] = &["必ず", "常に", "絶対", "決して", "항상", "절대", "언제나", "总是", "始终", "务必", "永远", "绝不", "總是", "始終", "務必", "永遠", "絕不", "一律"];
/// "Every": a rule ("before every commit") or a plain fact ("every night at three"). It
/// counts only where the line names no address or path.
const JEDE: &[&str] = &[
    "jede", "jeder", "jedes", "jedem", "jeden", "every", "each time", "chaque", "cada", "ogni", "elke", "iedere", "każdy", "każda", "każde",
    "každý", "každá", "každé", "varje", "hver", "hvert", "jokainen", "каждый", "каждая", "каждое", "кожен", "кожна", "кожне", "κάθε",
    "minden", "fiecare", "setiap", "mỗi", "mọi", "हर",
];
const JEDE_TEIL: &[&str] = &["毎回", "매번", "每次"];
/// Prohibitions: a weaker sign of a standing rule.
const NEIN: &[&str] = &[
    "nicht", "kein", "keine", "keinen", "keinem", "keiner", "keinerlei", "not", "no", "don t", "avoid", "pas", "aucun", "aucune", "ningún", "ninguna", "evita",
    "non", "nessun", "nessuna", "não", "nenhum", "nenhuma", "niet", "geen", "žádný", "žádná", "žádné", "inte", "ingen", "inga", "ikke", "älä",
    "değil", "нельзя", "нет", "не", "ні", "μην", "μη", "όχι", "nem", "nu", "tidak", "bukan", "không", "đừng", "नहीं", "मत", "لا", "ليس",
];
const NEIN_TEIL: &[&str] = &["ない", "禁止", "不要", "不能", "不可", "请勿", "請勿", "마세요", "금지"];

/// How sure a piece is a standing rule that belongs into the core: 2 it says so itself,
/// 1 it forbids something, 0 it is short and general. None: reference knowledge, better a note.
fn rang(t: &str) -> Option<u8> {
    // tables, code and whole blocks are looked up, not followed
    if t.contains("```") || t.contains('\n') || t.starts_with('|') {
        return None;
    }
    let klein = t.to_lowercase();
    let worte: String = format!(" {} ", klein.chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" "));
    let hat = |liste: &[&str], teile: &[&str]| liste.iter().any(|w| worte.contains(&format!(" {w} "))) || teile.iter().any(|w| klein.contains(w));
    let zeichen = t.chars().count();
    if (hat(DAUER, DAUER_TEIL) || (!speziell(t) && hat(JEDE, JEDE_TEIL))) && zeichen <= DAUER_ZEICHEN {
        Some(2)
    } else if hat(NEIN, NEIN_TEIL) && zeichen <= NEIN_ZEICHEN {
        Some(1)
    } else if !speziell(t) && zeichen <= KERN_ZEICHEN {
        Some(0)
    } else {
        None
    }
}

/// Is the assistant this file belongs to connected to Neurogram? Only then does a short note
/// about the memory make sense in place of the user's own rules.
pub fn verbunden(o: &Orte, id: &str) -> bool {
    if id == "claude" {
        return crate::claude::verbunden();
    }
    anbinden::stand(o).as_array().is_some_and(|l| l.iter().any(|w| w["id"] == id && w["verbunden"] == true))
}

/// What the window shows before anything is changed.
pub fn stand(o: &Orte, im_kern: &[String], platz: usize) -> Value {
    let mut liste = Vec::new();
    let mut quellen = Vec::new();
    for d in dateien(o) {
        let text = lesen(&d.pfad);
        let eigen = text.as_deref().map(eigenes).unwrap_or_default();
        let unsere = text.is_some() && eigen.trim().is_empty();
        liste.push(json!({
            "id": d.id,
            "name": d.name,
            "datei": d.pfad.file_name().map(|n| n.to_string_lossy().to_string()),
            "pfad": d.pfad.components().collect::<PathBuf>(),
            "vorhanden": text.is_some(),
            "unsere": unsere,
            "alt_vorhanden": alt(&d.pfad).is_file(),
            "verbunden": verbunden(o, d.id),
            "zeichen": eigen.chars().count(),
        }));
        if !eigen.trim().is_empty() {
            quellen.push((d.id, eigen));
        }
    }
    json!({ "dateien": liste, "stuecke": sichten(&quellen, im_kern, platz) })
}

/// The notes the pieces marked "notiz" become: one per file and heading, as (title, text, file name).
pub fn notizen(o: &Orte, stuecke: &[Stueck]) -> Vec<(String, String, String)> {
    let namen: BTreeMap<&str, String> = dateien(o).iter().map(|d| (d.id, d.pfad.file_name().unwrap_or_default().to_string_lossy().to_string())).collect();
    let mut aus: Vec<(String, String, String)> = Vec::new();
    for s in stuecke.iter().filter(|s| s.art == "notiz") {
        let datei = s.quellen.first().and_then(|q| namen.get(q.as_str())).cloned().unwrap_or_else(|| "Regeln".into());
        let titel = if s.ueberschrift.is_empty() { datei.clone() } else { s.ueberschrift.clone() };
        // tables and code keep their lines; everything else becomes a list item
        let zeile = if s.text.contains('\n') || s.text.starts_with('|') { s.text.clone() } else { format!("- {}", s.text) };
        match aus.iter_mut().find(|(t, _, d)| *t == titel && *d == datei) {
            Some((_, text, _)) => {
                text.push_str(if zeile.contains('\n') || text.ends_with("```") { "\n\n" } else { "\n" });
                text.push_str(&zeile);
            }
            None => aus.push((titel, zeile, datei)),
        }
    }
    aus
}

/// The file's own text moves to `<name>.old`; a short note about Neurogram takes its place.
pub fn ersetzen(o: &Orte, id: &str, datenbank: bool) -> Result<()> {
    let Some(d) = dateien(o).into_iter().find(|d| d.id == id) else { bail!("Diese Datei kennt Neurogram nicht: {id}") };
    let Some(text) = lesen(&d.pfad) else { return Ok(()) }; // nothing there: nothing is created
    let eigen = eigenes(&text);
    if !eigen.trim().is_empty() {
        let a = alt(&d.pfad);
        if a.exists() {
            bail!("Es gibt schon eine {}. Bitte zuerst ansehen und wegräumen: {}", a.file_name().unwrap_or_default().to_string_lossy(), a.display());
        }
        // the copy holds exactly what the user wrote, byte for byte where nothing of ours was in it
        if anbinden::regeln_ohne(&text) == text {
            std::fs::copy(&d.pfad, &a)?;
        } else {
            std::fs::write(&a, &eigen)?;
        }
    }
    let neu = if id == "claude" { crate::claude::anweisung_text(datenbank) } else { format!("{}\n", anbinden::REGELN) };
    anbinden::schreiben(&d.pfad, &neu)
}

/// The user's earlier file comes back. A file the user has written anew is left alone.
pub fn zurueck(o: &Orte, id: &str) -> Result<()> {
    let Some(d) = dateien(o).into_iter().find(|d| d.id == id) else { bail!("Diese Datei kennt Neurogram nicht: {id}") };
    let Some(text) = lesen(&d.pfad) else { return Ok(()) };
    if !eigenes(&text).trim().is_empty() {
        return Ok(());
    }
    let a = alt(&d.pfad);
    if id == "claude" {
        if a.is_file() {
            std::fs::rename(&a, &d.pfad)?;
        } else {
            std::fs::remove_file(&d.pfad)?;
        }
        return Ok(());
    }
    // Codex and Gemini keep our note below what comes back, as it was when they were connected
    if a.is_file() {
        let frueher = lesen(&a).unwrap_or_default();
        anbinden::schreiben(&d.pfad, &format!("{}\n\n{}\n", frueher.trim_end(), anbinden::REGELN))?;
        std::fs::remove_file(&a)?;
    }
    Ok(())
}

/// Before uninstalling: the user's own instructions are back where they were, and nothing of
/// ours is left. What the user wrote into the file since then stays, below the earlier text.
pub fn entfernen(o: &Orte, id: &str) -> Result<()> {
    let Some(d) = dateien(o).into_iter().find(|d| d.id == id) else { bail!("Diese Datei kennt Neurogram nicht: {id}") };
    let Some(text) = lesen(&d.pfad) else { return Ok(()) };
    // only a file that Neurogram had taken over starts with our text
    let dazu = if id == "claude" && text.trim_start().starts_with(crate::claude::MARKE) {
        crate::claude::anweisung_ohne(&text)
    } else if id != "claude" && text.trim_start().starts_with(anbinden::R_ANFANG) {
        anbinden::regeln_ohne(&text)
    } else if id != "claude" {
        return anbinden::regeln_setzen(&d.pfad, false);
    } else {
        return Ok(());
    };
    let (a, dazu) = (alt(&d.pfad), dazu.trim());
    let link = d.pfad.is_symlink();
    if dazu.is_empty() && !link {
        if a.is_file() { std::fs::rename(&a, &d.pfad)? } else { std::fs::remove_file(&d.pfad)? }
        return Ok(());
    }
    let frueher = lesen(&a).unwrap_or_default();
    let neu = [frueher.trim_end(), dazu].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join("\n\n");
    anbinden::schreiben(&d.pfad, &if neu.is_empty() { neu } else { neu + "\n" })?;
    let _ = std::fs::remove_file(&a);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEISPIEL: &str = "# Meine Regeln\n\nImmer auf **Deutsch** antworten,\nauch in Zwischenmeldungen.\n\n- Kurz antworten.\n- Vor dem Löschen fragen:\n  - Dateien\n  - Datenbanken\n1. Tests vor dem Commit laufen lassen.\n2) Keine Passwörter aufschreiben.\n\n## Server\n\n- Der Server heißt `kiste` und steht unter 192.168.1.20.\n- Sicherung nach /mnt/backup/taeglich jede Nacht.\n\n| Dienst | Port |\n|---|---|\n| Web | 8080 |\n\n### Start\n\nSo startet er:\n\n```bash\nsudo systemctl start web\n```\n\n<!-- neurogram:anfang -->\n## Memory: Neurogram\n- unser Hinweis\n<!-- neurogram:ende -->\n";

    #[test]
    fn alles_wird_gefunden() {
        let s = zerlegen(BEISPIEL);
        let texte: Vec<&str> = s.iter().map(|(_, t)| t.as_str()).collect();
        assert_eq!(texte[0], "Immer auf Deutsch antworten, auch in Zwischenmeldungen.");
        assert_eq!(texte[1], "Kurz antworten.");
        assert_eq!(texte[2], "Vor dem Löschen fragen: – Dateien – Datenbanken");
        assert_eq!(texte[3], "Tests vor dem Commit laufen lassen.");
        assert_eq!(texte[4], "Keine Passwörter aufschreiben.");
        assert_eq!(s[5], ("Server".into(), "Der Server heißt `kiste` und steht unter 192.168.1.20.".into()));
        assert!(texte[7].starts_with("| Dienst | Port |\n|---|---|\n| Web | 8080 |"));
        assert_eq!(s[8].0, "Server › Start");
        assert!(texte[8].starts_with("So startet er:") && texte[8].contains("```bash\nsudo systemctl start web\n```"));
        assert_eq!(s.len(), 9, "our own block is not the user's text: {texte:?}");
        // a file that is ours from the first line holds nothing of the user's
        assert!(zerlegen(&crate::claude::anweisung_text(true)).is_empty());
    }

    #[test]
    fn vorschlag_und_doppeltes() {
        let zwei = "- kurz antworten\n- Nur in der zweiten Datei.\n".to_string();
        let s = sichten(&[("claude", BEISPIEL.to_string()), ("codex", zwei)], &["Keine Passwörter aufschreiben.".to_string()], 10_000);
        let von = |t: &str| s.iter().find(|x| x.text.starts_with(t)).unwrap();
        assert_eq!(von("Immer auf Deutsch").art, "kern");
        assert_eq!(von("Kurz antworten").quellen, vec!["claude", "codex"], "the same line from two files comes once");
        assert_eq!(von("Keine Passwörter").art, "da");
        assert_eq!(von("Der Server heißt").art, "notiz", "an address is looked up, not carried along");
        assert_eq!(von("Sicherung nach").art, "notiz");
        assert_eq!(von("| Dienst").art, "notiz");
        assert_eq!(von("Nur in der zweiten").quellen, vec!["codex"]);
        // no room in the core: everything becomes a note instead of being cut off
        assert!(sichten(&[("claude", BEISPIEL.to_string())], &[], 30).iter().filter(|x| x.art == "kern").count() <= 1);
    }

    #[test]
    fn dauer_regeln_bleiben_im_kern() {
        let lang = format!("Sprache: alles für die Nutzerin bleibt Deutsch, {} Das gilt immer, auch in `C:\\\\Ordner\\\\Datei.md`.", "auch Knöpfe und Zwischenmeldungen. ".repeat(9));
        assert!(lang.chars().count() > 300);
        let text = format!("- {lang}\n- Neues Wissen in die Datenbank schreiben, nicht in `C:\\\\Alt\\\\memory`.\n- Der Server steht unter 192.0.2.10.\n- Kurz antworten.\n- Every button label must be English.\n- ボタンは必ず日本語にする。\n");
        let s = sichten(&[("claude", text.clone())], &[], 10_000);
        let von = |t: &str| s.iter().find(|x| x.text.starts_with(t)).unwrap();
        assert_eq!(von("Sprache:").art, "kern", "a long line that says 'always' is still a rule");
        assert_eq!(von("Neues Wissen").art, "kern", "a prohibition with a path is still a rule");
        assert_eq!(von("Der Server").art, "notiz");
        assert_eq!(von("Every button").art, "kern");
        assert_eq!(von("ボタン").art, "kern");
        // little room: the lines that say they always hold come first
        let eng = sichten(&[("claude", "- Kurz antworten.\n- Ruhig bleiben.\n- Immer auf Deutsch antworten.\n".to_string())], &[], 32);
        assert_eq!(eng.iter().filter(|x| x.art == "kern").map(|x| x.text.as_str()).collect::<Vec<_>>(), vec!["Immer auf Deutsch antworten."]);
    }

    #[test]
    fn tauschen_und_zurueck() {
        let ordner = std::env::temp_dir().join(format!("ng-regeln-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(ordner.join(".codex")).unwrap();
        let o = Orte::unter(&ordner);
        let p = ordner.join(".codex").join("AGENTS.md");
        let eigen = "# Regeln\n\n- kurz antworten\n";
        std::fs::write(&p, format!("{eigen}\n{}\n", anbinden::REGELN)).unwrap();

        let st = stand(&o, &[], 1000);
        let codex = st["dateien"].as_array().unwrap().iter().find(|d| d["id"] == "codex").unwrap().clone();
        assert_eq!((codex["vorhanden"].as_bool(), codex["unsere"].as_bool()), (Some(true), Some(false)));
        assert_eq!(st["stuecke"].as_array().unwrap().iter().filter(|s| s["quellen"][0] == "codex").count(), 1);

        ersetzen(&o, "codex", true).unwrap();
        assert_eq!(std::fs::read_to_string(ordner.join(".codex").join("AGENTS.md.old")).unwrap(), eigen);
        assert_eq!(std::fs::read_to_string(&p).unwrap(), format!("{}\n", anbinden::REGELN));
        ersetzen(&o, "codex", true).unwrap(); // a second time changes nothing
        assert_eq!(std::fs::read_to_string(ordner.join(".codex").join("AGENTS.md.old")).unwrap(), eigen);
        assert_eq!(stand(&o, &[], 1000)["dateien"].as_array().unwrap().iter().find(|d| d["id"] == "codex").unwrap()["unsere"], true);

        zurueck(&o, "codex").unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), format!("{}\n\n{}\n", eigen.trim_end(), anbinden::REGELN));
        assert!(!ordner.join(".codex").join("AGENTS.md.old").exists());

        // an old copy in the way: refuse rather than overwrite it
        std::fs::write(ordner.join(".codex").join("AGENTS.md.old"), "älter").unwrap();
        assert!(ersetzen(&o, "codex", true).is_err());
        assert!(std::fs::read_to_string(&p).unwrap().starts_with("# Regeln"));
        // a file that does not exist is not created
        ersetzen(&o, "gemini", true).unwrap();
        assert!(!ordner.join(".gemini").join("GEMINI.md").exists());

        let n = notizen(&o, &sichten(&[("codex", BEISPIEL.to_string())], &[], 0));
        assert_eq!(n[0].0, "AGENTS.md");
        assert!(n[0].1.starts_with("- Immer auf Deutsch antworten"));
        assert!(n.iter().any(|(t, text, _)| t == "Server" && text.contains("| Web | 8080 |") && text.contains("- Sicherung nach")));
        let _ = std::fs::remove_dir_all(&ordner);
    }
}
