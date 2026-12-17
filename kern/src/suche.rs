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
const KANDIDATEN: usize = 24;

static WORT2: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\wäöüÄÖÜß.\-]{2,}").unwrap());
static WORT3: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\wäöüÄÖÜß.\-]{3,}").unwrap());

#[derive(Serialize, Clone, Debug)]
pub struct Treffer {
    pub titel: String,
    pub ueberschrift: Option<String>,
    pub pfad: String,
    pub art: String,
    pub stand: Option<String>,
    pub text: String,
    pub punkte: f64,
    pub sicher: f64,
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
}

/// All vectors in memory: one query is one pass over the matrix.
pub struct Index {
    ids: Vec<i64>,
    ist_chat: Vec<bool>,
    matrix: Vec<f32>,
    dim: usize,
}

impl Index {
    /// `modell`: vector key of the search model in use; None (keywords only) gives an empty index.
    pub fn laden(con: &Connection, modell: Option<&str>) -> Result<Self> {
        let mut vek: HashMap<String, Vec<u8>> = HashMap::new();
        let Some(modell) = modell else { return Ok(Self { ids: vec![], ist_chat: vec![], matrix: vec![], dim: 0 }) };
        let mut st = con.prepare("SELECT hash, vek FROM vektoren WHERE modell=?1")?;
        for r in st.query_map([modell], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?)))? {
            let (h, b) = r?;
            vek.insert(h, b);
        }
        let mut st = con.prepare("SELECT a.id, a.hash, q.art FROM abschnitte a JOIN quellen q ON q.id=a.quelle_id")?;
        let dim = vek.values().next().map(|b| b.len() / 2).unwrap_or(0);
        let (mut ids, mut ist_chat, mut matrix) = (Vec::new(), Vec::new(), Vec::new());
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))? {
            let (id, h, art) = r?;
            let Some(b) = vek.get(&h) else { continue };
            if b.len() != dim * 2 {
                continue;
            }
            ids.push(id);
            ist_chat.push(art != "wissen");
            matrix.extend(b.chunks_exact(2).map(|p| half::f16::from_le_bytes([p[0], p[1]]).to_f32()));
        }
        Ok(Self { ids, ist_chat, matrix, dim })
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
}

pub fn suchen(con: &Connection, idx: &Index, einb: Option<&Einbetter>, sort: Option<&Netz>, a: &Anfrage) -> Result<Vec<Treffer>> {
    let mut reihe: Vec<i64> = Vec::new();
    let mut rrf: HashMap<i64, f64> = HashMap::new();
    let vl = match einb {
        Some(e) if idx.anzahl() > 0 => {
            let q = e.einbetten(&[a.frage.to_string()])?.remove(0);
            if q.len() == idx.dim { idx.vektor(&q, a.mit_chats, 60) } else { vec![] }
        }
        _ => vec![],
    };
    let wl = woerter(con, a.frage, a.mit_chats, 60);
    for liste in [vl, wl] {
        for (rang, id) in liste.into_iter().enumerate() {
            let e = rrf.entry(id).or_insert_with(|| {
                reihe.push(id);
                0.0
            });
            *e += 1.0 / (60.0 + rang as f64);
        }
    }
    if rrf.is_empty() {
        return Ok(vec![]);
    }
    let alias = aliase(con, a.frage);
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
                },
            ))
        })?;
        for z in zeilen {
            let (id, i) = z?;
            info.insert(id, i);
        }
    }
    for (id, i) in &info {
        let p = rrf.get_mut(id).unwrap();
        if let Some(n) = alias.get(&i.qid) {
            *p += 0.01 * *n as f64;
        }
        if i.art != "wissen" {
            *p *= 0.8; // curated knowledge first
        }
        if a.rang {
            *p += 0.002 * (1.0 + i.genutzt as f64).ln();
        }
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
        let (k_zahl, je_kand) = if sort.gpu() { (KANDIDATEN, usize::MAX) } else { (10, 2) };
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
            if a.rang {
                s += (0.02 * (1.0 + i.genutzt as f64).ln()).min(0.08); // often handed to Claude: rises a little
            }
            punkte.insert(id, s - if i.art != "wissen" { 1.0 } else { 0.0 });
        }
        let mut neu = kand.clone();
        neu.sort_by(|x, y| punkte[y].total_cmp(&punkte[x]));
        neu.extend(reihe.iter().skip(k_zahl));
        reihe = neu;
    }

    let mut erg = Vec::new();
    let mut je_quelle: HashMap<i64, usize> = HashMap::new();
    for id in reihe {
        let i = &info[&id];
        let s = sicher.get(&id).copied().unwrap_or(0.0);
        if a.min_punkte.is_some_and(|m| s < m) {
            continue; // not sure enough for automatic injection
        }
        let z = je_quelle.entry(i.qid).or_insert(0);
        if *z >= 2 {
            continue; // at most 2 chunks per note so results stay varied
        }
        *z += 1;
        let t = match bestes.get(&id) {
            Some(&j) => text::um_stueck(&stuecke[&id], j, a.max_zeichen),
            None => text::ausschnitt(&i.text, a.frage, a.max_zeichen),
        };
        erg.push(Treffer {
            titel: i.titel.clone(),
            ueberschrift: i.ueberschrift.clone(),
            pfad: i.pfad.clone(),
            art: i.art.clone(),
            stand: i.geaendert.clone(),
            text: t,
            punkte: (punkte[&id] * 1e4).round() / 1e4,
            sicher: (s * 1e3).round() / 1e3,
        });
        if erg.len() >= a.n {
            break;
        }
    }
    Ok(erg)
}

/// Compact text form for Claude: few tokens, source in one line.
pub fn als_text(tr: &[Treffer]) -> String {
    tr.iter()
        .map(|t| {
            let kopf = match &t.ueberschrift {
                Some(u) if !u.is_empty() => format!("{} › {}", t.titel, text::sauber(u)),
                _ => t.titel.clone(),
            };
            format!("[{kopf}] ({})\n{}", t.stand.as_deref().unwrap_or(""), text::sauber(&t.text))
        })
        .collect::<Vec<_>>()
        .join("\n\n")
}

static LXC_VORN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(lxc|vm|ct)\s?").unwrap());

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
