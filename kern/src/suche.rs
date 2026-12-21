//! Hybrid search: keywords (FTS5/BM25) + meaning (vectors) + index aliases, fused with
//! reciprocal rank fusion, then the reranker reads small pieces of the best candidates.
use std::collections::HashMap;
use std::sync::LazyLock;

use anyhow::Result;
use rayon::prelude::*;
use regex::Regex;
use rusqlite::{Connection, params_from_iter};
use serde::Serialize;

use crate::modell::{Einbetter, Netz};
use crate::text;

pub const MODELL_ID: &str = "BAAI/bge-m3";

static WORT2: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\wäöüÄÖÜß.\-]{2,}").unwrap());
static WORT3: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\wäöüÄÖÜß.\-]{3,}").unwrap());

#[derive(Serialize, Clone, Debug, serde::Deserialize)]
pub struct Treffer {
    /// Section number: Claude can fetch the whole section or note with it (tool `lesen`).
    pub id: i64,
    /// Characters of the whole section (the snippet in `text` may be shorter).
    pub ganz: usize,
    pub titel: String,
    pub ueberschrift: Option<String>,
    pub pfad: String,
    pub art: String,
    pub stand: Option<String>,
    pub text: String,
    pub punkte: f64,
    pub sicher: f64,
    /// Name of the team's server when the hit comes from the shared knowledge (its number is negative then).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geteilt: Option<String>,
    /// A further good hit that goes out as a title line only (its text is empty).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub nur_titel: bool,
    /// Characters of the whole note this hit comes from (what reading the file would have cost).
    #[serde(default)]
    pub notiz_zeichen: usize,
    /// How close the section is to the question in meaning (cosine, 0 without a search model).
    #[serde(default)]
    pub naehe: f32,
    /// How close the note as a whole (its index card) is to the question.
    #[serde(default)]
    pub karte: f32,
    /// Fits by meaning, but the search is not sure (below the threshold of the injection).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub vermutet: bool,
}

struct Info {
    text: String,
    ueberschrift: Option<String>,
    titel: String,
    pfad: String,
    art: String,
    geaendert: Option<String>,
    qid: i64,
    genutzt: i64,
    /// Mostly links: comes after the notes it points to.
    linkliste: bool,
}

/// All vectors in memory: one query is one pass over the matrix.
#[derive(Default)]
pub struct Index {
    ids: Vec<i64>,
    ist_chat: Vec<bool>,
    /// Source (note or chat) of every section.
    quelle: Vec<i64>,
    matrix: Vec<f32>,
    dim: usize,
    pos: HashMap<i64, usize>,
    je_quelle: HashMap<i64, Vec<u32>>,
    /// Index cards: one vector per note (title, headings, first lines).
    k_ids: Vec<i64>,
    k_matrix: Vec<f32>,
}

impl Index {
    /// `modell`: vector key of the search model in use; None (keywords only) gives an empty index.
    pub fn laden(con: &Connection, modell: Option<&str>) -> Result<Self> {
        let mut vek: HashMap<String, Vec<u8>> = HashMap::new();
        let Some(modell) = modell else { return Ok(Self::default()) };
        let mut st = con.prepare("SELECT hash, vek FROM vektoren WHERE modell=?1")?;
        for r in st.query_map([modell], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)))? {
            let (h, b) = r?;
            vek.insert(h, b);
        }
        let dim = vek.values().next().map(|b| b.len() / 2).unwrap_or(0);
        let zahlen = |b: &[u8]| b.chunks_exact(2).map(|p| half::f16::from_le_bytes([p[0], p[1]]).to_f32()).collect::<Vec<f32>>();
        let mut i = Self { dim, ..Self::default() };
        let mut st = con.prepare("SELECT a.id, a.hash, q.art, a.quelle_id FROM abschnitte a JOIN quellen q ON q.id=a.quelle_id")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))? {
            let (id, h, art, qid) = r?;
            let Some(b) = vek.get(&h).filter(|b| b.len() == dim * 2) else { continue };
            i.pos.insert(id, i.ids.len());
            i.je_quelle.entry(qid).or_default().push(i.ids.len() as u32);
            i.ids.push(id);
            i.ist_chat.push(art != "wissen");
            i.quelle.push(qid);
            i.matrix.extend(zahlen(b));
        }
        let mut st = con.prepare("SELECT id, karte FROM quellen WHERE art='wissen' AND karte IS NOT NULL")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (qid, h) = r?;
            let Some(b) = vek.get(&h).filter(|b| b.len() == dim * 2) else { continue };
            i.k_ids.push(qid);
            i.k_matrix.extend(zahlen(b));
        }
        Ok(i)
    }

    fn zeile(&self, i: usize) -> &[f32] {
        &self.matrix[i * self.dim..(i + 1) * self.dim]
    }

    /// Source of a section, if it has a vector.
    fn quelle_von(&self, id: i64) -> Option<(i64, bool)> {
        self.pos.get(&id).map(|&i| (self.quelle[i], self.ist_chat[i]))
    }

    /// Notes whose index card fits the question best (source ids with their score).
    fn karten(&self, q: &[f32], k: usize, nur: Option<&[i64]>) -> Vec<(i64, f32)> {
        if self.dim == 0 {
            return vec![];
        }
        let mut sc: Vec<(i64, f32)> = self
            .k_matrix
            .chunks_exact(self.dim)
            .zip(&self.k_ids)
            .filter(|(_, id)| nur.is_none_or(|n| n.contains(id)))
            .map(|(v, &id)| (id, v.iter().zip(q).map(|(a, b)| a * b).sum()))
            .filter(|(_, s)| *s > 0.0)
            .collect();
        sc.sort_by(|a, b| b.1.total_cmp(&a.1));
        sc.truncate(k);
        sc
    }

    /// The sections of one note that fit the question best.
    fn beste_in(&self, qid: i64, q: &[f32], k: usize) -> Vec<i64> {
        let Some(zeilen) = self.je_quelle.get(&qid) else { return vec![] };
        let mut sc: Vec<(usize, f32)> = zeilen.iter().map(|&i| (i as usize, self.zeile(i as usize).iter().zip(q).map(|(a, b)| a * b).sum())).collect();
        sc.sort_by(|a, b| b.1.total_cmp(&a.1));
        sc.into_iter().take(k).map(|(i, _)| self.ids[i]).collect()
    }

    /// What closeness to this question is ordinary: mean and spread over the notes' sections
    /// (every fourth is enough). A hit far above that is about the question; the best of many
    /// thousand sections is always a little above.
    fn ueblich(&self, q: &[f32]) -> (f32, f32) {
        let (mut n, mut summe, mut quadrat) = (0f64, 0f64, 0f64);
        for (i, v) in self.matrix.chunks_exact(self.dim.max(1)).enumerate().step_by(4) {
            if self.ist_chat[i] {
                continue;
            }
            let s: f32 = v.iter().zip(q).map(|(a, b)| a * b).sum();
            n += 1.0;
            summe += s as f64;
            quadrat += (s * s) as f64;
        }
        if n < 20.0 {
            return (0.0, 0.0);
        }
        let m = summe / n;
        (m as f32, (quadrat / n - m * m).max(0.0).sqrt() as f32)
    }

    /// How close a section is to the question (0 without a vector).
    fn naehe(&self, id: i64, q: &[f32]) -> f32 {
        self.pos.get(&id).map(|&i| self.zeile(i).iter().zip(q).map(|(a, b)| a * b).sum()).unwrap_or(0.0)
    }

    /// How close a note's index card is to the question (0 without a card).
    fn karte_naehe(&self, qid: i64, q: &[f32]) -> f32 {
        if self.dim == 0 {
            return 0.0;
        }
        self.k_ids.iter().position(|&k| k == qid).map(|i| self.k_matrix[i * self.dim..(i + 1) * self.dim].iter().zip(q).map(|(a, b)| a * b).sum()).unwrap_or(0.0)
    }

    /// How alike two sections are (0 when one of them has no vector).
    fn aehnlich(&self, a: i64, b: i64) -> f32 {
        match (self.pos.get(&a), self.pos.get(&b)) {
            (Some(&x), Some(&y)) => self.zeile(x).iter().zip(self.zeile(y)).map(|(p, q)| p * q).sum(),
            _ => 0.0,
        }
    }

    pub fn anzahl(&self) -> usize {
        self.ids.len()
    }

    fn vektor(&self, q: &[f32], mit_chats: bool, k: usize) -> Vec<i64> {
        let mut sc: Vec<(usize, f32)> = self
            .matrix
            .par_chunks_exact(self.dim.max(1))
            .enumerate()
            .map(|(i, v)| {
                let s: f32 = v.iter().zip(q).map(|(a, b)| a * b).sum();
                (i, if !mit_chats && self.ist_chat[i] { -1.0 } else { s })
            })
            .collect();
        let k = k.min(sc.len());
        if k == 0 {
            return vec![];
        }
        sc.select_nth_unstable_by(k - 1, |a, b| b.1.total_cmp(&a.1));
        sc.truncate(k);
        sc.sort_by(|a, b| b.1.total_cmp(&a.1));
        sc.into_iter().filter(|(_, s)| *s > 0.0).map(|(i, _)| self.ids[i]).collect()
    }
}

fn woerter(con: &Connection, frage: &str, mit_chats: bool, k: usize) -> Vec<i64> {
    let w: Vec<String> = WORT2.find_iter(frage).map(|m| format!("\"{}\"", m.as_str().replace('"', ""))).collect();
    if w.is_empty() {
        return vec![];
    }
    let sql = format!(
        "SELECT f.rowid FROM abschnitte_fts f JOIN abschnitte a ON a.id=f.rowid JOIN quellen q ON q.id=a.quelle_id
         WHERE abschnitte_fts MATCH ?1 {} ORDER BY bm25(abschnitte_fts, 3.0, 2.0, 1.0) LIMIT ?2",
        if mit_chats { "" } else { "AND q.art='wissen'" }
    );
    let Ok(mut st) = con.prepare_cached(&sql) else { return vec![] };
    st.query_map(rusqlite::params![w.join(" OR "), k as i64], |r| r.get(0))
        .map(|it| it.filter_map(|x| x.ok()).collect())
        .unwrap_or_default()
}

/// Notes whose index entry (Stichwortverzeichnis) shares words with the question.
/// Notes linked with the given ones (in either direction), as source ids.
fn verbundene(con: &Connection, von: &[i64]) -> Vec<i64> {
    let mut aus: Vec<i64> = Vec::new();
    let Ok(mut st) = con.prepare_cached(
        "SELECT d2.quelle_id FROM dinge d1 JOIN verbindungen v ON v.von=d1.id JOIN dinge d2 ON d2.id=v.nach
         WHERE d1.quelle_id=?1 AND d2.quelle_id IS NOT NULL AND v.gueltig_bis IS NULL
         UNION
         SELECT d1.quelle_id FROM dinge d1 JOIN verbindungen v ON v.von=d1.id JOIN dinge d2 ON d2.id=v.nach
         WHERE d2.quelle_id=?1 AND d1.quelle_id IS NOT NULL AND v.gueltig_bis IS NULL",
    ) else {
        return aus;
    };
    for &q in von {
        if let Ok(z) = st.query_map([q], |r| r.get::<_, i64>(0)) {
            for n in z.flatten() {
                if n != q && !von.contains(&n) && !aus.contains(&n) {
                    aus.push(n);
                }
            }
        }
    }
    aus
}

fn aliase(con: &Connection, frage: &str) -> HashMap<i64, usize> {
    let mut wo: Vec<String> = WORT3.find_iter(frage).map(|m| m.as_str().to_lowercase()).collect();
    wo.sort();
    wo.dedup();
    let mut treffer = HashMap::new();
    if wo.is_empty() {
        return treffer;
    }
    let Ok(mut st) = con.prepare("SELECT al.alias, d.quelle_id FROM aliase al JOIN dinge d ON d.id=al.ding_id WHERE d.quelle_id IS NOT NULL") else {
        return treffer;
    };
    let Ok(zeilen) = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) else { return treffer };
    for (alias, qid) in zeilen.flatten() {
        let mut aw: Vec<String> = WORT3.find_iter(&alias.to_lowercase()).map(|m| m.as_str().to_string()).collect();
        aw.sort();
        aw.dedup();
        let n = aw.iter().filter(|a| wo.contains(a)).count();
        if n > 0 {
            let e = treffer.entry(qid).or_insert(0);
            *e = (*e).max(n);
        }
    }
    treffer
}

pub struct Anfrage<'a> {
    pub frage: &'a str,
    pub n: usize,
    pub mit_chats: bool,
    pub max_zeichen: usize,
    pub min_punkte: Option<f64>,
    /// Often-used documents get a small bonus.
    pub rang: bool,
    /// Skip this many hits (paging: "more results").
    pub ab: usize,
    pub fein: &'a crate::pfade::Feinsuche,
    /// Only documents whose path starts with this folder.
    pub ordner: Option<&'a str>,
    /// Only documents changed on or after this day (YYYY-MM-DD).
    pub seit: Option<&'a str>,
    /// Skip the reranker for this request (faster, coarser).
    pub ohne_sortierer: bool,
    /// Up to this many further good hits as a title line only.
    pub titel_mehr: usize,
    /// Characters of text for those further hits (0 = title line only).
    pub titel_zeichen: usize,
}

/// A section that is mostly a list of links (generated "old chats" lists, link indexes): it
/// names many topics, so it matches many questions, yet answers none of them.
pub(crate) fn linkliste(text: &str) -> bool {
    let zeilen: Vec<&str> = text.lines().map(str::trim).filter(|z| !z.is_empty() && !z.starts_with("<!--")).collect();
    let mit_link = zeilen.iter().filter(|z| z.contains("[[")).count();
    if mit_link < 3 || mit_link * 10 < zeilen.len() * 6 {
        return false;
    }
    // what is left once the links are taken out: a real note still says something of its own
    let ohne = LINK.replace_all(text, "");
    let eigen = ohne.chars().filter(|c| c.is_alphabetic()).count();
    eigen * 2 < text.chars().filter(|c| c.is_alphabetic()).count()
}

static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[[^\]]*\]\]").unwrap());

/// Days since a document date like 2026-12-19 (also with a time behind it).
fn alter_tage(stand: &str) -> Option<f64> {
    let d = chrono::NaiveDate::parse_from_str(stand.get(..10)?, "%Y-%m-%d").ok()?;
    Some((chrono::Local::now().date_naive() - d).num_days().max(0) as f64)
}

// Measured with BGE-M3 on 103 questions with known answers and 20 messages that have nothing
// to do with the memory (20.12.2026). The values are spreads above the ordinary closeness, so
// they carry over to other search models better than plain cosine values would.
/// From here a hit counts as "probably about the question" when the reranker is not sure.
const VERMUTET_AB: f64 = 3.0;
/// The same without a reranker, where nothing else weeds out chance hits.
const VERMUTET_OHNE: f64 = 3.5;
/// Without a reranker: from here a hit is handed over with its text (at the default threshold).
const OHNE_SORTIERER_AB: f64 = 4.0;

/// Words that do not say what a question is about. Only the keyword search without any model
/// needs them: there the words of the question are all it has to judge a hit by.
const FUELLWORT: [&str; 72] = [
    "welche", "welcher", "welches", "welchen", "welchem", "wieso", "warum", "weshalb", "wann", "woher", "wohin", "wofür", "womit", "wieviel", "viel", "viele",
    "habe", "hast", "haben", "hatte", "wird", "werden", "wurde", "kann", "kannst", "können", "muss", "musst", "soll", "sollte", "gibt", "geht", "macht", "mache",
    "eine", "einen", "einem", "einer", "eines", "mein", "meine", "meinen", "meinem", "meiner", "dein", "deine", "diese", "dieser", "dieses", "diesem",
    "nicht", "noch", "auch", "oder", "aber", "denn", "dass", "über", "unter", "beim", "sich", "mich", "what", "which", "when", "where", "does", "have", "with", "about",
    "your", "there",
];

/// What a question names, in lower case: its words without the ones every question has.
fn inhaltswoerter(frage: &str) -> Vec<String> {
    let mut w: Vec<String> = WORT3
        .find_iter(&frage.to_lowercase())
        .map(|m| m.as_str().trim_matches(|c| c == '.' || c == '-').to_string())
        .filter(|w| w.chars().count() >= 4 && !FUELLWORT.contains(&w.as_str()))
        .collect();
    w.sort();
    w.dedup();
    w
}

/// Share of those words a text holds (as a word or the start of one: "backup" finds "Backups").
fn deckung(woerter: &[String], text: &str) -> f64 {
    if woerter.is_empty() {
        return 0.0;
    }
    let t = text.to_lowercase();
    woerter.iter().filter(|w| t.contains(w.as_str())).count() as f64 / woerter.len() as f64
}

/// Hits plus how many more good ones were left out.
pub struct Fund {
    pub treffer: Vec<Treffer>,
    pub weitere: usize,
    /// Ordinary closeness to this question (mean, spread); (0, 0) without a search model.
    pub ueblich: (f32, f32),
}

pub fn suchen(con: &Connection, idx: &Index, einb: Option<&Einbetter>, sort: Option<&Netz>, a: &Anfrage) -> Result<Fund> {
    let fein = a.fein;
    let sort = sort.filter(|_| !a.ohne_sortierer);
    let mut reihe: Vec<i64> = Vec::new();
    let mut rrf: HashMap<i64, f64> = HashMap::new();
    // a filter thins the lists out afterwards, so they start wider
    let breite = (fein.breite.clamp(10, 400) as usize) * if a.ordner.is_some() || a.seit.is_some() { 4 } else { 1 };
    // meaning against words: 1 = equal, 2 = meaning only, 0 = words only
    let gb = fein.bedeutung.clamp(0.0, 2.0);
    // a list with weight 0 is not asked at all: "words only" really means only those
    let qv: Option<Vec<f32>> = match einb {
        Some(e) if idx.anzahl() > 0 && gb > 0.0 => Some(e.frage(a.frage)?).filter(|q| q.len() == idx.dim),
        _ => None,
    };
    let vl = qv.as_ref().map(|q| idx.vektor(q, a.mit_chats, breite)).unwrap_or_default();
    let wl = if gb < 2.0 || vl.is_empty() { woerter(con, a.frage, a.mit_chats, breite) } else { vec![] };
    let alias = aliase(con, a.frage);
    // how well each note fits the question as a whole: 1 for the best index card, falling to 0
    let mut als_ganzes: HashMap<i64, f64> = HashMap::new();
    if let (Some(q), true) = (&qv, fein.karten_bonus > 0.0) {
        for (j, (n, _)) in idx.karten(q, 12, None).into_iter().enumerate() {
            als_ganzes.insert(n, 1.0 - j as f64 / 12.0);
        }
    }
    let mut listen = vec![(vl, gb), (wl, 2.0 - gb)];
    if let Some(q) = &qv {
        // index cards: the notes the question is about as a whole, each with its best sections.
        // First the best section of every note, then the second best.
        if fein.karten > 0 {
            let je: Vec<Vec<i64>> = idx.karten(q, fein.karten.min(20) as usize, None).iter().map(|(n, _)| idx.beste_in(*n, q, 2)).collect();
            let kl: Vec<i64> = (0..2).flat_map(|r| je.iter().filter_map(move |j| j.get(r).copied())).collect();
            listen.push((kl, 1.0));
        }
        // notes whose index entry shares words with the question bring their best section along
        if fein.stichwort > 0.0 {
            let mut al: Vec<(&i64, &usize)> = alias.iter().collect();
            al.sort_by(|x, y| y.1.cmp(x.1).then(x.0.cmp(y.0)));
            let sl: Vec<i64> = al.into_iter().take(6).flat_map(|(n, _)| idx.beste_in(*n, q, 1)).collect();
            listen.push((sl, fein.stichwort.clamp(0.0, 2.0)));
        }
    }
    for (liste, gewicht) in listen {
        for (rang, id) in liste.into_iter().enumerate() {
            let e = rrf.entry(id).or_insert_with(|| {
                reihe.push(id);
                0.0
            });
            *e += gewicht / (60.0 + rang as f64);
        }
    }
    if rrf.is_empty() {
        return Ok(Fund { treffer: vec![], weitere: 0, ueblich: (0.0, 0.0) });
    }
    // Linked notes of the best hits come along as candidates: what belongs together is found
    // together. Which of a hub's many links, the index cards decide; whether a candidate stays,
    // the reranker.
    if let (Some(q), true) = (&qv, fein.nachbarn > 0) {
        reihe.sort_by(|x, y| rrf[y].total_cmp(&rrf[x]));
        let mut oben: Vec<i64> = Vec::new();
        for id in reihe.iter().take(10) {
            if let Some((qid, false)) = idx.quelle_von(*id) {
                if !oben.contains(&qid) {
                    oben.push(qid);
                }
            }
            if oben.len() >= 3 {
                break;
            }
        }
        let nah = verbundene(con, &oben);
        for (j, (n, _)) in idx.karten(q, fein.nachbarn.min(12) as usize, Some(&nah)).into_iter().enumerate() {
            for id in idx.beste_in(n, q, 1) {
                let e = rrf.entry(id).or_insert_with(|| {
                    reihe.push(id);
                    0.0
                });
                *e += 0.6 / (66.0 + j as f64);
            }
        }
    }
    let sql = format!(
        "SELECT a.id, a.text, a.ueberschrift, q.titel, q.pfad, q.art, q.geaendert, q.id, coalesce(n.zaehler, 0) FROM abschnitte a
         JOIN quellen q ON q.id=a.quelle_id LEFT JOIN nutzung n ON n.pfad=q.pfad WHERE a.id IN ({})",
        vec!["?"; reihe.len()].join(",")
    );
    let mut info: HashMap<i64, Info> = HashMap::new();
    {
        let mut st = con.prepare(&sql)?;
        let zeilen = st.query_map(params_from_iter(reihe.iter()), |r| {
            Ok((
                r.get::<_, i64>(0)?,
                Info {
                    text: r.get(1)?,
                    ueberschrift: r.get(2)?,
                    titel: r.get(3)?,
                    pfad: r.get(4)?,
                    art: r.get(5)?,
                    geaendert: r.get(6)?,
                    qid: r.get(7)?,
                    genutzt: r.get(8)?,
                    linkliste: false,
                },
            ))
        })?;
        for z in zeilen {
            let (id, mut i) = z?;
            i.linkliste = linkliste(&i.text);
            info.insert(id, i);
        }
    }
    if a.ordner.is_some() || a.seit.is_some() {
        let ordner = a.ordner.map(|o| format!("{}/", o.trim_matches('/')));
        info.retain(|_, i| ordner.as_ref().is_none_or(|o| i.pfad.starts_with(o.as_str())) && a.seit.is_none_or(|s| i.geaendert.as_deref().is_some_and(|g| g >= s)));
    }
    let chats = fein.chats.clamp(0.5, 1.0);
    // changed in the last weeks: a bonus that fades over about two months
    let frisch = |i: &Info| if fein.neues > 0.0 { i.geaendert.as_deref().and_then(alter_tage).map(|t| fein.neues.min(1.0) * (-t / 60.0).exp()).unwrap_or(0.0) } else { 0.0 };
    for (id, i) in &info {
        let p = rrf.get_mut(id).unwrap();
        if let Some(n) = alias.get(&i.qid) {
            *p += 0.01 * *n as f64;
        }
        if i.art != "wissen" {
            *p *= chats; // curated knowledge first
        }
        if i.linkliste {
            *p *= 0.5;
        }
        if a.rang {
            *p += 0.002 * (1.0 + i.genutzt as f64).ln();
        }
        *p += 0.01 * frisch(i);
    }
    reihe.retain(|id| info.contains_key(id));
    reihe.sort_by(|x, y| rrf[y].total_cmp(&rrf[x]));
    let mut punkte = rrf.clone();
    let mut sicher: HashMap<i64, f64> = HashMap::new();
    let mut stuecke: HashMap<i64, Vec<String>> = HashMap::new();
    let mut bestes: HashMap<i64, usize> = HashMap::new();

    if let Some(sort) = sort {
        // On the processor the reranker costs ~0.2 s per pair: fewer candidates, and per candidate
        // only the 2 pieces sharing most words with the question.
        let kandidaten = fein.kandidaten.clamp(4, 100) as usize;
        let (k_zahl, je_kand) = if sort.gpu() { (kandidaten, usize::MAX) } else { (kandidaten.min(10), 2) };
        let fragewoerter: Vec<String> = WORT3.find_iter(&a.frage.to_lowercase()).map(|m| m.as_str().to_string()).collect();
        let kand: Vec<i64> = reihe.iter().take(k_zahl).copied().collect();
        let (mut paare, mut wem) = (Vec::new(), Vec::new());
        for &id in &kand {
            let i = &info[&id];
            let kopf = format!("{} › {}\n", i.titel, i.ueberschrift.as_deref().unwrap_or(""));
            let st = text::stuecke(&i.text, 350);
            let mut wahl: Vec<usize> = (0..st.len()).collect();
            if wahl.len() > je_kand {
                let treffer = |t: &str| {
                    let t = t.to_lowercase();
                    fragewoerter.iter().filter(|w| t.contains(w.as_str())).count()
                };
                wahl.sort_by_key(|&j| std::cmp::Reverse(treffer(&st[j])));
                wahl.truncate(je_kand);
            }
            for j in wahl {
                let s = &st[j];
                paare.push((a.frage.to_string(), format!("{kopf}{s}")));
                wem.push((id, j));
            }
            stuecke.insert(id, st);
        }
        let sc = sort.bewerten(&paare)?;
        for ((id, j), s) in wem.into_iter().zip(sc) {
            let s = s as f64;
            if s > *sicher.get(&id).unwrap_or(&-1.0) {
                sicher.insert(id, s);
                bestes.insert(id, j);
            }
        }
        for &id in &kand {
            let i = &info[&id];
            let mut s = sicher.get(&id).copied().unwrap_or(0.0) + if alias.contains_key(&i.qid) { 0.05 } else { 0.0 };
            let ganz = als_ganzes.get(&i.qid).copied().unwrap_or(0.0);
            // the note as a whole fits too: counts in proportion to the verdict on the section
            s += fein.karten_bonus.clamp(0.0, 2.0) * ganz * sicher.get(&id).copied().unwrap_or(0.0).clamp(0.0, 1.0);
            if a.rang {
                s += (0.02 * (1.0 + i.genutzt as f64).ln()).min(0.08); // often handed to Claude: rises a little
            }
            s += 0.1 * frisch(i);
            if i.linkliste {
                // a list of links is at best a pointer: the note it points to should come first
                s *= 0.4;
                if let Some(x) = sicher.get_mut(&id) {
                    *x *= 0.4;
                }
            }
            // chats after curated notes: with the default (0.8) always, with 1 not at all
            punkte.insert(id, s - if i.art != "wissen" { (1.0 - chats) * 5.0 } else { 0.0 });
        }
        let mut neu = kand.clone();
        neu.sort_by(|x, y| punkte[y].total_cmp(&punkte[x]));
        neu.extend(reihe.iter().skip(k_zahl));
        reihe = neu;
    }

    let mut erg = Vec::new();
    let mut quellen: Vec<i64> = Vec::new();
    let (mut uebersprungen, mut weitere, mut voll, mut vermutete) = (0usize, 0usize, 0usize, 0usize);
    let mut je_quelle: HashMap<i64, usize> = HashMap::new();
    let mut gewaehlt: Vec<i64> = Vec::new();
    let doppelt = fein.doppelt.clamp(0.0, 1.0) as f32;
    // How far above the ordinary a hit is in meaning, in spreads of this question's own
    // closeness to all notes. That tells "about the question" from "the best of many".
    let (mitte, streuung) = qv.as_ref().map(|q| idx.ueblich(q)).unwrap_or((0.0, 0.0));
    let abstand = |id: i64, qid: i64| -> f64 {
        match &qv {
            Some(q) if streuung > 0.0 => ((idx.naehe(id, q).max(idx.karte_naehe(qid, q)) - mitte) / streuung) as f64,
            _ => 0.0,
        }
    };
    // no model at all: only the words of the question can say whether a hit is about it
    let nur_worte = if qv.is_none() && sort.is_none() { inhaltswoerter(a.frage) } else { vec![] };
    // Round 0: what the search is sure about. Round 1 (automatic injection only): what fits by
    // meaning though the reranker did not say so; a question put in other words often ends there.
    for runde in 0..2 {
        if runde == 1 && (a.min_punkte.is_none() || a.ab > 0 || fein.vermutet == "aus") {
            break;
        }
        for &id in &reihe {
            let i = &info[&id];
            let s = sicher.get(&id).copied().unwrap_or(0.0);
            // without a reranker the meaning alone has to carry it, so it has to be clearer
            let sicher_genug = a.min_punkte.is_none_or(|m| {
                if sort.is_some() {
                    s >= m
                } else if qv.is_some() {
                    abstand(id, i.qid) >= OHNE_SORTIERER_AB + (m - 0.3) * 4.0
                } else {
                    // at least two of its words, and the more of them the higher the threshold is set
                    let d = deckung(&nur_worte, &format!("{} {} {}", i.titel, i.ueberschrift.as_deref().unwrap_or(""), i.text));
                    nur_worte.len() >= 2 && d * nur_worte.len() as f64 >= 1.9 && d >= (0.6 + (m - 0.3)).clamp(0.34, 1.0)
                }
            });
            if (runde == 0) != sicher_genug {
                continue;
            }
            if runde == 1 && (vermutete >= 3 || (sort.is_some() && s < 0.01) || abstand(id, i.qid) < if sort.is_some() { VERMUTET_AB } else { VERMUTET_OHNE }) {
                continue;
            }
            let z = je_quelle.entry(i.qid).or_insert(0);
            if *z >= fein.je_notiz.clamp(1, 10) as usize {
                continue; // few chunks per note so results stay varied
            }
            // the same thing twice costs tokens and tells nothing new (chats repeat a lot)
            if doppelt > 0.0 && gewaehlt.iter().any(|&g| info[&g].text == i.text || idx.aehnlich(g, id) >= doppelt) {
                continue;
            }
            *z += 1;
            gewaehlt.push(id);
            if uebersprungen < a.ab {
                uebersprungen += 1;
                continue;
            }
            let vermutet = runde == 1;
            let nur_titel = if vermutet {
                vermutete += 1;
                match fein.vermutet.as_str() {
                    // with a short text while there is room among the full hits
                    "text" => voll >= a.n,
                    // nothing sure at all: the best guess brings a short text, so there is
                    // something to go on without asking again
                    "erster" => voll > 0,
                    _ => true,
                }
            } else {
                voll >= a.n
            };
            if vermutet {
                if !nur_titel {
                    voll += 1;
                }
            } else if nur_titel {
                // left out, but worth asking for: the reranker (if any) found it at least plausible
                if !(sort.is_none() && weitere < 20 || s >= 0.2) {
                    continue;
                }
                weitere += 1;
                if erg.iter().filter(|t: &&Treffer| t.nur_titel).count() >= a.titel_mehr {
                    continue;
                }
            } else {
                voll += 1;
            }
            let laenge = if vermutet { (a.max_zeichen / 2).max(160) } else { a.max_zeichen };
            let t = match bestes.get(&id) {
                _ if nur_titel && a.titel_zeichen == 0 => String::new(),
                Some(&j) if nur_titel => text::um_stueck(&stuecke[&id], j, a.titel_zeichen),
                None if nur_titel => text::ausschnitt(&i.text, a.frage, a.titel_zeichen),
                Some(&j) => text::um_stueck(&stuecke[&id], j, laenge),
                None => text::ausschnitt(&i.text, a.frage, laenge),
            };
            quellen.push(i.qid);
            erg.push(Treffer {
                id,
                ganz: text::laenge(&i.text),
                titel: i.titel.clone(),
                ueberschrift: i.ueberschrift.clone(),
                pfad: i.pfad.clone(),
                art: i.art.clone(),
                stand: i.geaendert.clone(),
                text: t,
                punkte: (punkte[&id] * 1e4).round() / 1e4,
                sicher: (s * 1e3).round() / 1e3,
                geteilt: None,
                nur_titel,
                notiz_zeichen: 0,
                naehe: qv.as_ref().map(|q| idx.naehe(id, q)).unwrap_or(0.0),
                karte: qv.as_ref().map(|q| idx.karte_naehe(i.qid, q)).unwrap_or(0.0),
                vermutet,
            });
        }
    }
    // what the whole notes would have cost: only for the few that go out
    if !erg.is_empty() {
        let mut st = con.prepare_cached("SELECT length(coalesce(inhalt, '')) FROM quellen WHERE id=?1")?;
        let mut laengen: HashMap<i64, usize> = HashMap::new();
        for (t, q) in erg.iter_mut().zip(&quellen) {
            let l = match laengen.get(q) {
                Some(l) => *l,
                None => st.query_row([q], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize,
            };
            laengen.insert(*q, l);
            t.notiz_zeichen = l.max(t.ganz);
        }
    }
    Ok(Fund { treffer: erg, weitere, ueblich: (mitte, streuung) })
}

/// How the hits are written out for Claude.
pub struct Form<'a> {
    /// Hits below this confidence are listed as one line only (0 = every hit with its text).
    pub stark: f64,
    /// Sections this session already got: listed as one line, not repeated.
    pub gezeigt: Option<&'a std::collections::HashSet<i64>>,
    /// Good hits that were left out (for the "more" line).
    pub weitere: usize,
    /// Add the line that says how to get more (tools only, not the automatic injection).
    pub hinweis: bool,
}

fn kopf(t: &Treffer) -> String {
    let mut k = format!("#{} {}", t.id, t.titel);
    if let Some(u) = t.ueberschrift.as_deref().filter(|u| !u.is_empty()) {
        k.push_str(" › ");
        k.push_str(&text::sauber(u));
    }
    let mut klammer: Vec<String> = Vec::new();
    if t.art != "wissen" {
        klammer.push("Chat".into());
    } else if t.pfad.starts_with(crate::db::EIGEN) {
        klammer.push("gemerkt".into());
    }
    if let Some(s) = t.stand.as_deref().filter(|s| !s.is_empty()) {
        klammer.push(s.chars().take(10).collect());
    }
    // an uncertain hit stands under its own heading; "2 %" next to it would only mislead
    if t.sicher > 0.0 && !t.vermutet {
        klammer.push(format!("{} %", (t.sicher * 100.0).round()));
    }
    if klammer.is_empty() { k } else { format!("{k} ({})", klammer.join(", ")) }
}

/// Most characters a further hit shows under its head line.
pub const KURZ_ZEICHEN: usize = 180;

/// A further hit: its head line, and its short text (if any) indented below it.
fn mit_kurz(t: &Treffer) -> String {
    let s = text::sauber(&t.text);
    let mut s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() > KURZ_ZEICHEN {
        s = format!("{}…", s.chars().take(KURZ_ZEICHEN).collect::<String>().trim_end());
    }
    if s.is_empty() { kopf(t) } else { format!("{}\n  {s}", kopf(t)) }
}

/// Compact text form for Claude: one head line per hit (number, source, date, confidence), then
/// the snippet. Weak or already shown hits cost one line; Claude fetches them by number if needed.
pub fn als_text(tr: &[Treffer], f: &Form) -> String {
    als_text_mit(tr, f).0
}

/// Like `als_text`, and also the numbers of the sections that went out with their text (a hit
/// that was only a title line may still come with its text later in the session).
pub fn als_text_mit(tr: &[Treffer], f: &Form) -> (String, Vec<i64>) {
    let mut mit_text = Vec::new();
    // without a reranker there is no score to tell strong from weak: every hit keeps its text
    let bewertet = tr.iter().any(|t| t.sicher > 0.0);
    let (mut voll, mut kurz): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let (mut vag, mut vag_kurz): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    for t in tr {
        if t.vermutet {
            if f.gezeigt.is_some_and(|g| g.contains(&t.id)) {
                vag_kurz.push(kopf(t));
            } else if t.nur_titel {
                vag_kurz.push(mit_kurz(t));
            } else {
                let l = text::laenge(&t.text);
                let rest = if t.ganz > l + 40 { format!(" [{l} von {} Zeichen]", t.ganz) } else { String::new() };
                vag.push(format!("{}{rest}\n{}", kopf(t), text::sauber(&t.text)));
                mit_text.push(t.id);
            }
        } else if t.nur_titel {
            kurz.push(mit_kurz(t));
        } else if f.gezeigt.is_some_and(|g| g.contains(&t.id)) {
            kurz.push(format!("{} · schon gezeigt", kopf(t)));
        } else if bewertet && t.sicher < f.stark && !voll.is_empty() {
            kurz.push(mit_kurz(t));
        } else {
            let s = text::sauber(&t.text);
            let l = text::laenge(&t.text);
            let rest = if t.ganz > l + 40 { format!(" [{l} von {} Zeichen]", t.ganz) } else { String::new() };
            voll.push(format!("{}{rest}\n{s}", kopf(t)));
            mit_text.push(t.id);
        }
    }
    let mut aus = voll.join("\n\n");
    if !kurz.is_empty() {
        if !aus.is_empty() {
            aus.push_str("\n\n");
        }
        aus.push_str(if kurz.iter().any(|k| k.contains('\n')) { "Auch passend (kurz):\n" } else { "Auch passend (nur Titel):\n" });
        aus.push_str(&kurz.join("\n"));
    }
    if !vag.is_empty() || !vag_kurz.is_empty() {
        if !aus.is_empty() {
            aus.push_str("\n\n");
        }
        aus.push_str(if vag.is_empty() && !vag_kurz.iter().any(|k| k.contains('\n')) { "Vielleicht passend (nicht sicher, nur Titel):\n" } else { "Vielleicht passend (nicht sicher):\n" });
        aus.push_str(&vag.join("\n\n"));
        if !vag.is_empty() && !vag_kurz.is_empty() {
            aus.push_str("\n");
        }
        aus.push_str(&vag_kurz.join("\n"));
    }
    if f.hinweis && !tr.is_empty() {
        aus.push_str("\n\n");
        if f.weitere > 0 {
            aus.push_str(&format!("{} weitere Treffer: erinnern mit ab={}. ", f.weitere, tr.iter().filter(|t| !t.nur_titel).count()));
        }
        aus.push_str("Mehr Text: lesen(nr) = ganzer Abschnitt, umfang \"umfeld\", \"notiz\" oder \"gliederung\" (Überschriften einer langen Notiz mit ihren Nummern).");
    }
    (aus, mit_text)
}

/// Which of the note paths a name means: the whole path or the file name, with or without
/// ".md", upper and lower case alike. Err lists the paths if several fit.
pub fn notiz_zu<'a>(pfade: &'a [String], name: &str) -> std::result::Result<Option<&'a str>, Vec<&'a str>> {
    let glatt = |s: &str| {
        let s = s.trim().replace('\\', "/").to_lowercase();
        let s = s.trim_matches('/').to_string();
        s.strip_suffix(".md").map(str::to_string).unwrap_or(s)
    };
    let n = glatt(name);
    if n.is_empty() {
        return Ok(None);
    }
    if let Some(p) = pfade.iter().find(|p| glatt(p) == n) {
        return Ok(Some(p));
    }
    let ende = format!("/{n}");
    let passend: Vec<&str> = pfade.iter().filter(|p| glatt(p).ends_with(&ende)).map(String::as_str).collect();
    match passend.len() {
        0 => Ok(None),
        1 => Ok(Some(passend[0])),
        _ => Err(passend),
    }
}

/// The number of the first section of the note a name means (see `notiz_zu`).
pub fn nummer_zu(con: &Connection, name: &str) -> Result<std::result::Result<Option<i64>, Vec<String>>> {
    let pfade: Vec<String> = con.prepare("SELECT pfad FROM quellen WHERE art='wissen' ORDER BY pfad")?.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(match notiz_zu(&pfade, name) {
        Ok(Some(p)) => {
            use rusqlite::OptionalExtension;
            Ok(con.query_row("SELECT a.id FROM abschnitte a JOIN quellen q ON q.id=a.quelle_id WHERE q.pfad=?1 ORDER BY a.nr LIMIT 1", [p], |r| r.get(0)).optional()?)
        }
        Ok(None) => Ok(None),
        Err(viele) => Err(viele.into_iter().map(str::to_string).collect()),
    })
}

/// The whole section, the section with its neighbours, or the whole note, by section number.
pub fn lesen(con: &Connection, nr: i64, umfang: &str, max_zeichen: usize) -> Result<Option<(String, String)>> {
    use rusqlite::OptionalExtension;
    let Some((qid, pos, ue, txt, titel, pfad, stand, inhalt)) = con
        .query_row(
            "SELECT a.quelle_id, a.nr, a.ueberschrift, a.text, q.titel, q.pfad, q.geaendert, q.inhalt
             FROM abschnitte a JOIN quellen q ON q.id=a.quelle_id WHERE a.id=?1",
            [nr],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, Option<String>>(7)?,
                ))
            },
        )
        .optional()?
    else {
        return Ok(None);
    };
    if umfang == "gliederung" {
        // the headings of the note with the number of their first section: the assistant reads
        // the one part it needs instead of the whole note
        let mut st = con.prepare("SELECT id, coalesce(ueberschrift, ''), length(text) FROM abschnitte WHERE quelle_id=?1 ORDER BY nr")?;
        let mut zeilen: Vec<(i64, String, i64)> = Vec::new();
        for z in st.query_map([qid], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))? {
            let (id, u, l) = z?;
            match zeilen.last_mut() {
                Some(letzte) if letzte.1 == u => letzte.2 += l,
                _ => zeilen.push((id, u, l)),
            }
        }
        let gesamt: i64 = zeilen.iter().map(|z| z.2).sum();
        let mut t = format!("{titel} ({pfad}, {gesamt} Zeichen) – Gliederung:\n");
        for (id, u, l) in zeilen.iter().take(120) {
            t.push_str(&format!("#{id} {} ({l} Zeichen)\n", if u.is_empty() { "(Anfang)" } else { u }));
        }
        t.push_str("Einen Teil holen: lesen(nr) mit der #Nummer.");
        return Ok(Some((pfad, t)));
    }
    let mut kopf = titel.clone();
    let koerper = match umfang {
        "notiz" => inhalt.unwrap_or(txt),
        "umfeld" => {
            let mut st = con.prepare("SELECT ueberschrift, text FROM abschnitte WHERE quelle_id=?1 AND nr BETWEEN ?2 AND ?3 ORDER BY nr")?;
            let teile: Vec<(Option<String>, String)> =
                st.query_map(rusqlite::params![qid, pos - 1, pos + 1], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
            let mut t = String::new();
            let mut letzte = String::new();
            for (u, x) in teile {
                let u = u.unwrap_or_default();
                if !u.is_empty() && u != letzte {
                    t.push_str(&format!("## {u}\n"));
                    letzte = u;
                }
                t.push_str(&x);
                t.push_str("\n\n");
            }
            t
        }
        _ => {
            if let Some(u) = ue.filter(|u| !u.is_empty()) {
                kopf.push_str(" › ");
                kopf.push_str(&text::sauber(&u));
            }
            txt
        }
    };
    let ganz = text::laenge(&koerper);
    let mut t = text::sauber(&koerper);
    if ganz > max_zeichen {
        t = format!("{} …\n[gekürzt: {max_zeichen} von {ganz} Zeichen. Mit umfang=gliederung die Teile ansehen und einzeln lesen.]", text::anfang(&t, max_zeichen));
    }
    Ok(Some((pfad.clone(), format!("{kopf} ({}{})\n{t}", pfad, stand.map(|s| format!(", {}", s.chars().take(10).collect::<String>())).unwrap_or_default()))))
}

static LXC_VORN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(lxc|vm|ct)\s?").unwrap());
static FAKT_FRAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\b(ip|ips|adresse|address|lxc|vm|ct|container|nummer|number|id)\b").unwrap());

/// Known values of the things a question names, one line each. Only when the question asks
/// for such a value (address, number): a line that answers nothing would only cost tokens.
pub fn fakten(con: &Connection, frage: &str) -> Vec<String> {
    if !FAKT_FRAGE.is_match(frage) {
        return vec![];
    }
    let klein = format!(" {} ", WORT2.find_iter(&frage.to_lowercase()).map(|m| m.as_str().to_string()).collect::<Vec<_>>().join(" "));
    let Ok(mut st) = con.prepare_cached(
        "SELECT d.id, d.name, group_concat(DISTINCT b.eigenschaft || ' ' || b.wert) FROM dinge d JOIN bauteile b ON b.ding_id=d.id
         WHERE b.gueltig_bis IS NULL GROUP BY d.id HAVING count(DISTINCT b.eigenschaft || b.wert) <= 6",
    ) else {
        return vec![];
    };
    let Ok(zeilen) = st.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, String>(2)?))) else { return vec![] };
    let mut aus: Vec<String> = Vec::new();
    for (name, werte) in zeilen.flatten() {
        let n = name.to_lowercase();
        if n.chars().count() >= 3 && klein.contains(&format!(" {n} ")) {
            aus.push(format!("{name}: {}", werte.replace(',', ", ")));
        }
        if aus.len() >= 3 {
            break;
        }
    }
    aus
}

/// Structured facts for a thing, or which things carry a value (IP, LXC number).
pub fn bauteil(con: &Connection, name: &str) -> Result<serde_json::Value> {
    use rusqlite::OptionalExtension;
    let mut d: Option<(i64, String)> =
        con.query_row("SELECT id, name FROM dinge WHERE name=?1", [name], |r| Ok((r.get(0)?, r.get(1)?))).optional()?;
    if d.is_none() {
        d = con
            .query_row(
                "SELECT d.id, d.name FROM aliase al JOIN dinge d ON d.id=al.ding_id WHERE al.alias LIKE ?1 LIMIT 1",
                [format!("%{name}%")],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
    }
    let mut aus = serde_json::Map::new();
    if let Some((id, n)) = d {
        aus.insert("ding".into(), n.into());
        let mut st = con.prepare("SELECT DISTINCT eigenschaft || ' ' || wert FROM bauteile WHERE ding_id=?1 AND gueltig_bis IS NULL ORDER BY 1")?;
        let werte: Vec<String> = st.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        aus.insert("werte".into(), werte.into());
        let mut st = con.prepare("SELECT alias FROM aliase WHERE ding_id=?1")?;
        let al: Vec<String> = st.query_map([id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        aus.insert("stichwoerter".into(), al.into());
    }
    let wert = LXC_VORN.replace(name.trim(), "").into_owned();
    let mut st = con.prepare("SELECT DISTINCT d.name FROM bauteile b JOIN dinge d ON d.id=b.ding_id WHERE b.wert=?1 ORDER BY 1 LIMIT 15")?;
    let wo: Vec<String> = st.query_map([wert], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    aus.insert("wo_vorkommt".into(), wo.into());
    Ok(aus.into())
}

/// Graph neighbours of a note: what it links to and what links to it.
pub fn verbindungen(con: &Connection, name: &str) -> Result<serde_json::Value> {
    use rusqlite::OptionalExtension;
    let Some((id, n)) =
        con.query_row("SELECT id, name FROM dinge WHERE name=?1", [name], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).optional()?
    else {
        return Ok(serde_json::json!({}));
    };
    let liste = |sql: &str| -> Result<Vec<serde_json::Value>> {
        let mut st = con.prepare(sql)?;
        let v = st
            .query_map([id], |r| Ok(serde_json::json!({"name": r.get::<_, String>(0)?, "art": r.get::<_, String>(1)?})))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(v)
    };
    Ok(serde_json::json!({
        "ding": n,
        "zeigt_auf": liste("SELECT DISTINCT d.name, v.art FROM verbindungen v JOIN dinge d ON d.id=v.nach WHERE v.von=?1 AND v.gueltig_bis IS NULL")?,
        "wird_verlinkt_von": liste("SELECT DISTINCT d.name, v.art FROM verbindungen v JOIN dinge d ON d.id=v.von WHERE v.nach=?1 AND v.gueltig_bis IS NULL")?,
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    fn notiz_ueber_ihren_namen() {
        use super::notiz_zu;
        let pfade: Vec<String> = ["Start.md", "Regeln/Ablauf.md", "Haus/Plan.md", "Garten/Plan.md", "Ich/Vorlieben.md"].iter().map(|s| s.to_string()).collect();
        assert_eq!(notiz_zu(&pfade, "Start.md"), Ok(Some("Start.md")));
        assert_eq!(notiz_zu(&pfade, "start"), Ok(Some("Start.md")));
        assert_eq!(notiz_zu(&pfade, "Regeln\\Ablauf.md"), Ok(Some("Regeln/Ablauf.md")));
        assert_eq!(notiz_zu(&pfade, "vorlieben"), Ok(Some("Ich/Vorlieben.md")), "the file name alone is enough when only one note has it");
        assert_eq!(notiz_zu(&pfade, "Plan.md"), Err(vec!["Haus/Plan.md", "Garten/Plan.md"]));
        assert_eq!(notiz_zu(&pfade, "Fehlt.md"), Ok(None));
        assert_eq!(notiz_zu(&pfade, "art.md"), Ok(None), "only whole names count, not the end of one");
    }

    use super::*;

    fn treffer(id: i64, titel: &str, text: &str, sicher: f64) -> Treffer {
        Treffer {
            id,
            ganz: text.chars().count(),
            titel: titel.into(),
            ueberschrift: None,
            pfad: format!("{titel}.md"),
            art: "wissen".into(),
            stand: None,
            text: text.into(),
            punkte: sicher,
            sicher,
            geteilt: None,
            nur_titel: text.is_empty(),
            notiz_zeichen: 0,
            naehe: 0.0,
            karte: 0.0,
            vermutet: false,
        }
    }

    #[test]
    fn vermutetes_steht_getrennt() {
        let form = Form { stark: 0.0, gezeigt: None, weitere: 0, hinweis: false };
        let sicher = treffer(1, "Heizung", "Die Therme wird im Oktober gewartet.", 0.8);
        let vag_titel = Treffer { vermutet: true, ..treffer(2, "Keller", "", 0.02) };
        let vag_text = Treffer { vermutet: true, ..treffer(3, "Dach", "Die Rinne wird im Herbst gereinigt.", 0.03) };

        let (t, mit) = als_text_mit(&[sicher.clone(), vag_titel.clone()], &form);
        assert!(t.starts_with("#1 Heizung (80 %)\nDie Therme"), "{t}");
        assert!(t.ends_with("Vielleicht passend (nicht sicher, nur Titel):\n#2 Keller"), "{t}");
        assert_eq!(mit, vec![1]);

        // nothing sure at all: the uncertain ones still come, clearly marked
        let (t, mit) = als_text_mit(&[vag_text, vag_titel], &form);
        assert_eq!(t, "Vielleicht passend (nicht sicher):\n#3 Dach\nDie Rinne wird im Herbst gereinigt.\n#2 Keller");
        assert_eq!(mit, vec![3]);
    }

    #[test]
    fn linklisten_erkennen() {
        let liste = "Alle 4 Chats: [[Chats zu x]]\n- 02.09.2026 (umzug): [[Chats/A/2026-09-02 NVMe|NVMe]]\n- 29.08.2026 (umzug): [[Chats/A/2026-08-29 HDD|HDD]]\n- 20.08.2026 (umzug): [[Chats/B/2026-08-20 MS-A2|MS-A2]]\n<!-- /chats-auto -->";
        assert!(linkliste(liste));
        let notiz = "- 24TB-HDD am MS-A2 hängt per USB als /dev/sda, ext4 mit noatime gemountet auf /mnt/hdd24 [[msa2-speicher]]\n- SMART nur über smartctl -d sat, siehe [[msa2-migration]]\n- Boot-NVMe ist eine Kingston mit 1 TB, Backups laufen nachts [[Backups]]";
        assert!(!linkliste(notiz), "a note with links but its own words is no list");
        assert!(!linkliste("Kurzer Text ohne Links."));
    }

    #[test]
    fn weitere_treffer_mit_kurztext() {
        let form = Form { stark: 0.0, gezeigt: None, weitere: 0, hinweis: false };
        let voll = treffer(1, "Heizung", "Die Therme wird im Oktober gewartet.", 0.8);
        let kurz = Treffer { nur_titel: true, ..treffer(2, "Keller", &"Der Keller wird entfeuchtet. ".repeat(20), 0.4) };
        let (t, mit) = als_text_mit(&[voll, kurz], &form);
        assert!(t.contains("Auch passend (kurz):\n#2 Keller (40 %)\n  Der Keller wird entfeuchtet."), "{t}");
        let zeile = t.lines().last().unwrap();
        assert!(zeile.chars().count() <= KURZ_ZEICHEN + 3 && zeile.ends_with('…'), "{zeile}");
        assert_eq!(mit, vec![1], "a short text does not count as shown");
    }

    #[test]
    fn worte_der_frage() {
        let w = inhaltswoerter("Wie richte ich das Backup für meine Notizen ein?");
        assert_eq!(w, vec!["backup", "notizen", "richte"]);
        assert!((deckung(&w, "Die Backups der Notizen laufen nachts.") - 2.0 / 3.0).abs() < 1e-9);
        assert_eq!(deckung(&w, "Der Drucker steht im Flur."), 0.0);
        assert_eq!(deckung(&[], "egal"), 0.0);
        assert!(inhaltswoerter("Was ist das?").is_empty());
    }

    #[test]
    fn uebliche_naehe() {
        // 40 sections pointing the same way and one that points elsewhere
        let mut i = Index { dim: 2, ..Index::default() };
        for n in 0..80 {
            i.ids.push(n);
            i.ist_chat.push(false);
            i.quelle.push(n);
            i.pos.insert(n, n as usize);
            i.matrix.extend(if n == 4 { [0.0, 1.0] } else { [1.0, 0.0] });
        }
        let (m, s) = i.ueblich(&[1.0, 0.0]);
        assert!(m > 0.9 && s > 0.0 && s < 0.3, "{m} {s}");
        assert_eq!(Index::default().ueblich(&[]), (0.0, 0.0));
        assert_eq!(i.naehe(4, &[0.0, 1.0]), 1.0);
        assert_eq!(i.naehe(999, &[0.0, 1.0]), 0.0);
    }
}
