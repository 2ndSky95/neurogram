//! Background service: keeps the search model and vectors in memory, answers on localhost only.
//!
//! Each Windows user runs their own service. It binds 127.0.0.1 on a free port and writes
//! port + a random key into the user's own data folder; requests without the key are
//! refused, so another user on the same machine cannot read this user's memory.
//! Models load on first use and can be unloaded after a quiet time (setting modell_halten_min).
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::einlesen::{self, Rechner};
use crate::helfer;
use crate::modell::{Einbetter, Netz};
use crate::pfade::{self, Einstellungen};
use crate::suche::{self, Anfrage, Index};

const ABGLEICH: Duration = Duration::from_secs(60);
use crate::client::{VERSION, adresse_datei, anfrage};

fn schluessel_neu() -> String {
    use sha2::{Digest, Sha256};
    use std::hash::{BuildHasher, RandomState};
    let mut h = Sha256::new();
    for _ in 0..4 {
        h.update(RandomState::new().hash_one(std::process::id()).to_le_bytes());
    }
    h.update(format!("{:?}{}", Instant::now(), std::process::id()));
    h.finalize().iter().take(16).map(|b| format!("{b:02x}")).collect()
}

#[derive(Default, Clone, serde::Serialize)]
pub struct Fortschritt {
    pub text: String,
    pub fertig: usize,
    pub gesamt: usize,
    pub laeuft: bool,
}

pub struct Dienst {
    pub e: Einstellungen,
    pub db: PathBuf,
    lesen: Mutex<Connection>,
    index: RwLock<Arc<Index>>,
    einb: Mutex<Option<Arc<Einbetter>>>,
    sort: Mutex<Option<Arc<Netz>>>,
    /// Last search request (any) and last request from Claude (hook or tool).
    benutzt: Mutex<Instant>,
    pub claude_zuletzt: Mutex<Instant>,
    /// Sections each Claude session already got from the automatic injection (not repeated).
    gezeigt: Mutex<std::collections::HashMap<String, std::collections::HashSet<i64>>>,
    /// Why the search model could not be loaded (shown in the window).
    modell_fehler: Mutex<Option<String>>,
    /// Fine values of the search; the window changes them while the service runs.
    fein: RwLock<pfade::Feinsuche>,
    /// The team's server did not answer: when, and why. It is left alone for a minute then.
    geteilt_aus: Arc<Mutex<Option<(Instant, String)>>>,
    import: Mutex<()>,
    fortschritt: Mutex<Fortschritt>,
    pub helfer_text: Mutex<String>,
    letzter_abgleich: Mutex<Option<String>>,
    letzter_fehler: Mutex<Option<String>>,
    start: Instant,
    beenden: AtomicBool,
}

impl Dienst {
    /// The search model, loaded on first use.
    pub fn einbetter(&self) -> Option<Arc<Einbetter>> {
        if self.e.suchmodell.is_empty() {
            return None;
        }
        let mut g = self.einb.lock().unwrap();
        if g.is_none() {
            match Einbetter::fuer(&self.e) {
                Ok(Some(e)) => *g = Some(Arc::new(e)),
                Ok(None) => {}
                Err(f) => {
                    let t = format!("Suchmodell {} nicht geladen: {f}", self.e.suchmodell_name());
                    pfade::melden(&t);
                    *self.modell_fehler.lock().unwrap() = Some(t);
                }
            }
        }
        g.clone()
    }

    fn sortierer(&self) -> Option<Arc<Netz>> {
        if !self.e.nachsortieren || self.e.suchmodell.is_empty() || self.e.sortierer.is_empty() {
            return None;
        }
        let mut g = self.sort.lock().unwrap();
        if g.is_none() {
            match Netz::laden(&self.e.modelle().join(&self.e.sortierer), self.e.grafikkarte, 32, 160) {
                Ok(s) => *g = Some(Arc::new(s)),
                Err(f) => pfade::melden(&format!("Nachsortierer nicht geladen: {f}")),
            }
        }
        g.clone()
    }

    fn index_neu(&self, con: &Connection) -> Result<()> {
        let id = self.e.vektor_id();
        *self.index.write().unwrap() = Arc::new(Index::laden(con, id.as_deref())?);
        Ok(())
    }

    /// What the importer needs to turn sections into vectors.
    fn rechner<'a>(&self, einb: &'a Option<Arc<Einbetter>>) -> Rechner<'a> {
        let gpu = einb.as_ref().is_some_and(|x| x.geraet() == "Grafikkarte");
        Rechner { modelle: self.e.modelle(), modell: self.e.suchmodell.clone(), id: self.e.vektor_id().unwrap_or_default(), gpu, abfrage: einb.as_deref() }
    }

    fn abgleichen(&self, alles_neu: bool) -> Result<(einlesen::Ergebnis, Vec<String>)> {
        // A panic in an earlier run must not lock the importer for good.
        let _sperre = self.import.lock().unwrap_or_else(|p| p.into_inner());
        let meldungen = Mutex::new(Vec::new());
        let melden = |t: &str, f: usize, g: usize| {
            meldungen.lock().unwrap_or_else(|p| p.into_inner()).push(t.to_string());
            *self.fortschritt.lock().unwrap_or_else(|p| p.into_inner()) = Fortschritt { text: t.into(), fertig: f, gesamt: g, laeuft: true };
        };
        let lauf = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<einlesen::Ergebnis> {
            let con = crate::db::oeffnen(&self.db)?;
            let einb = self.einbetter();
            let r = self.rechner(&einb);
            let erg = einlesen::importieren(&con, &self.e, &r, alles_neu, &melden)?;
            if erg.neu > 0 || erg.entfernt > 0 || erg.vektoren > 0 || alles_neu {
                self.index_neu(&con)?;
                pfade::melden(&format!("Abgleich: {erg:?}"));
            }
            Ok(erg)
        }));
        self.fortschritt.lock().unwrap_or_else(|p| p.into_inner()).laeuft = false;
        let erg = match lauf {
            Ok(r) => r,
            Err(p) => {
                let t = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
                Err(anyhow::anyhow!("interner Fehler: {t}"))
            }
        };
        let erg = match erg {
            Ok(e) => e,
            Err(f) => {
                *self.letzter_fehler.lock().unwrap_or_else(|p| p.into_inner()) = Some(f.to_string());
                return Err(f);
            }
        };
        *self.letzter_fehler.lock().unwrap_or_else(|p| p.into_inner()) = None;
        *self.letzter_abgleich.lock().unwrap() = Some(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        Ok((erg, meldungen.into_inner().unwrap_or_else(|p| p.into_inner())))
    }

    /// After own documents changed: vectors for the new text, then a fresh index.
    pub fn nachziehen(&self, con: &Connection) -> Result<()> {
        let einb = self.einbetter();
        let r = self.rechner(&einb);
        einlesen::vektoren_berechnen(con, &r, &|_, _, _| {})?;
        self.index_neu(con)
    }

    /// Runs `f` on a writing connection while no import runs, then updates vectors and index.
    pub fn schreiben<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        let _sperre = self.import.lock().unwrap();
        let con = crate::db::oeffnen(&self.db)?;
        let t = f(&con)?;
        self.nachziehen(&con)?;
        Ok(t)
    }

    pub fn importiert_gerade(&self) -> bool {
        self.fortschritt.lock().unwrap().laeuft
    }

    fn status(&self) -> Result<Value> {
        let con = self.lesen.lock().unwrap();
        let mut quellen = serde_json::Map::new();
        let mut st = con.prepare("SELECT art, COUNT(*) FROM quellen GROUP BY art")?;
        for r in st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
            let (a, n) = r?;
            quellen.insert(a, n.into());
        }
        let zahl = |sql: &str| con.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0);
        let letzter: Option<String> =
            con.query_row("SELECT wert FROM meta WHERE schluessel='letzter_import'", [], |r| r.get(0)).ok();
        let einb = self.einb.lock().unwrap().as_ref().map(|e| e.geraet());
        Ok(json!({
            "version": VERSION,
            "laeuft_seit_s": self.start.elapsed().as_secs(),
            "suchmodell": self.e.suchmodell,
            "suchmodell_name": self.e.suchmodell_name(),
            "modell_fehler": *self.modell_fehler.lock().unwrap(),
            "geraet": einb,
            "geladen": einb.is_some(),
            "nachsortierer": self.sort.lock().unwrap().as_ref().map(|s| s.geraet),
            "datenbank": self.db,
            "notizen": self.e.notizen,
            "quellen": quellen,
            "eigene": zahl("SELECT COUNT(*) FROM quellen WHERE pfad LIKE 'neurogram/%'"),
            "abschnitte": zahl("SELECT COUNT(*) FROM abschnitte"),
            "abschnitte_im_speicher": self.index.read().unwrap().anzahl(),
            "dinge": zahl("SELECT COUNT(*) FROM dinge"),
            "verbindungen": zahl("SELECT COUNT(*) FROM verbindungen"),
            "kern": zahl("SELECT COUNT(*) FROM kern"),
            "geteilt": self.geteilt().map(|s| json!({"name": s.name, "suchen": s.suchen, "schreiben": s.schreiben, "fehler": self.geteilt_aus.lock().unwrap().as_ref().map(|(_, f)| f.clone())})),
            "gelernt_neu": zahl("SELECT COUNT(*) FROM gelernt WHERE zurueck=0 AND art IN ('neu','geaendert') AND zeit > date('now','-7 day')"),
            "letzter_abgleich": *self.letzter_abgleich.lock().unwrap(),
            "letzter_fehler": *self.letzter_fehler.lock().unwrap(),
            "letzter_import": letzter,
            "fortschritt": *self.fortschritt.lock().unwrap(),
            "helfer": *self.helfer_text.lock().unwrap(),
            "einblenden_ab": self.e.einblenden_ab,
        }))
    }

    /// The team's server, when this user has one set up.
    fn geteilt(&self) -> Option<&pfade::Geteilt> {
        self.e.server.as_ref().filter(|s| !s.adresse.trim().is_empty())
    }

    /// Passes a request on to the team's server (shared notes carry negative numbers here).
    fn weiter(&self, pfad: &str, d: &Value, schreibt: bool) -> Result<Value> {
        let s = self.geteilt().ok_or_else(|| anyhow!("Es ist kein Server für geteiltes Wissen eingerichtet."))?;
        if schreibt && !s.schreiben {
            return Err(anyhow!("Schreiben ins geteilte Wissen ist in den Einstellungen ausgeschaltet."));
        }
        let mut d = d.clone();
        if let Some(n) = d["nr"].as_i64() {
            d["nr"] = (-n).into();
        }
        crate::server::fragen(s, pfad, &d, Duration::from_secs(60))
    }

    pub(crate) fn bearbeiten(self: &Arc<Self>, pfad: &str, d: &Value) -> Result<Value> {
        let s = |k: &str| d[k].as_str().unwrap_or("").to_string();
        match pfad {
            "/status" => self.status(),
            "/suche" => {
                let t = Instant::now();
                *self.benutzt.lock().unwrap() = Instant::now();
                let von_claude = d["claude"].as_bool().unwrap_or(false);
                if von_claude {
                    *self.claude_zuletzt.lock().unwrap() = Instant::now();
                }
                // the saved fine values; a request may bring its own (trying out in the window)
                let mut fein = self.fein.read().unwrap().clone();
                if let Some(eigen) = d["fein"].as_object() {
                    let mut v = serde_json::to_value(&fein)?;
                    for (k, w) in eigen {
                        v[k] = w.clone();
                    }
                    fein = serde_json::from_value(v)?;
                }
                let a = Anfrage {
                    frage: d["frage"].as_str().unwrap_or(""),
                    n: d["n"].as_u64().unwrap_or(5).clamp(1, 20) as usize,
                    mit_chats: d["chats"].as_bool().unwrap_or(false),
                    max_zeichen: d["max_zeichen"].as_u64().unwrap_or(600) as usize,
                    min_punkte: d["min_punkte"].as_f64(),
                    rang: self.e.rang_nutzung,
                    ab: d["ab"].as_u64().unwrap_or(0) as usize,
                    fein: &fein,
                    ordner: d["ordner"].as_str().filter(|o| !o.is_empty()),
                    seit: d["seit"].as_str().filter(|o| !o.is_empty()),
                    ohne_sortierer: d["schnell"].as_bool().unwrap_or(false),
                };
                // the team's server is asked at the same time; it must not slow the own search down
                let pause = self.geteilt_aus.lock().unwrap().as_ref().is_some_and(|(t, _)| t.elapsed() < Duration::from_secs(60));
                let fern = self.geteilt().filter(|s| s.suchen && !pause && a.ab == 0 && a.ordner.is_none() && d["nur_lokal"].as_bool() != Some(true)).cloned().map(|s| {
                    let anf = json!({"frage": a.frage, "n": a.n.min(3), "max_zeichen": a.max_zeichen, "min_punkte": a.min_punkte, "seit": a.seit});
                    let (hin, her) = std::sync::mpsc::channel();
                    let aus = self.geteilt_aus.clone();
                    std::thread::spawn(move || {
                        match crate::server::fragen(&s, "/suche", &anf, Duration::from_secs(4)) {
                            Ok(v) => {
                                *aus.lock().unwrap() = None;
                                let tr: Vec<suche::Treffer> = serde_json::from_value(v["treffer"].clone()).unwrap_or_default();
                                let _ = hin.send(tr.into_iter().map(|mut t| { t.id = -t.id; t.geteilt = Some(s.name.clone()); t }).collect::<Vec<_>>());
                            }
                            Err(f) => {
                                pfade::melden(&format!("Geteiltes Wissen nicht erreichbar, eine Minute Pause: {f}"));
                                *aus.lock().unwrap() = Some((Instant::now(), f.to_string()));
                            }
                        }
                    });
                    her
                });
                let idx = self.index.read().unwrap().clone();
                let einb = self.einbetter();
                let sort = self.sortierer();
                let con = self.lesen.lock().unwrap();
                let fund = suche::suchen(&con, &idx, einb.as_deref(), sort.as_deref(), &a)?;
                let mut tr = fund.treffer;
                if von_claude && !tr.is_empty() {
                    // Handed to Claude: counts towards the rank of the document.
                    let j = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
                    let mut gezaehlt = std::collections::HashSet::new();
                    for x in &tr {
                        if gezaehlt.insert(x.pfad.clone()) {
                            let _ = con.execute(
                                "INSERT INTO nutzung(pfad, zaehler, zuletzt) VALUES (?1, 1, ?2)
                                 ON CONFLICT(pfad) DO UPDATE SET zaehler=zaehler+1, zuletzt=?2",
                                rusqlite::params![x.pfad, j],
                            );
                        }
                    }
                }
                // Automatic injection (has a session): strong hits with text, weak ones as a title
                // line, and nothing twice in one session. Tools get every hit with its text.
                let sitzung = d["sitzung"].as_str().filter(|x| !x.is_empty());
                let mut alle = self.gezeigt.lock().unwrap();
                let schon = sitzung.and_then(|x| alle.get(x)).cloned();
                let form = suche::Form {
                    stark: if sitzung.is_some() && self.e.einblenden_sparsam { fein.stark } else { 0.0 },
                    gezeigt: schon.as_ref(),
                    weitere: fund.weitere,
                    hinweis: d["hinweis"].as_bool().unwrap_or(false),
                };
                let (mut text, mut mit_text) = suche::als_text_mit(&tr, &form);
                // shared knowledge: its own block below, so Claude sees where a hit comes from
                // the own answer waits for the server only a moment
                let fremd: Vec<suche::Treffer> = fern.and_then(|f| f.recv_timeout(Duration::from_millis(1200)).ok()).unwrap_or_default();
                if !fremd.is_empty() {
                    let f2 = suche::Form { stark: form.stark, gezeigt: form.gezeigt, weitere: 0, hinweis: false };
                    let (t2, m2) = suche::als_text_mit(&fremd, &f2);
                    if !t2.is_empty() {
                        text.push_str(&format!("{}Geteiltes Wissen ({}):\n{t2}", if text.is_empty() { "" } else { "\n" }, fremd[0].geteilt.as_deref().unwrap_or("Server")));
                    }
                    mit_text.extend(m2);
                    tr.extend(fremd);
                }
                if let Some(x) = sitzung {
                    if alle.len() > 60 && !alle.contains_key(x) {
                        alle.clear(); // old sessions: start over rather than grow for ever
                    }
                    alle.entry(x.to_string()).or_default().extend(mit_text);
                }
                Ok(json!({"text": text, "treffer": tr, "weitere": fund.weitere, "ms": t.elapsed().as_millis() as u64}))
            }
            "/lesen" => {
                *self.claude_zuletzt.lock().unwrap() = Instant::now();
                let nr = d["nr"].as_i64().ok_or_else(|| anyhow!("nr fehlt"))?;
                if nr < 0 {
                    return self.weiter("/lesen", d, false);
                }
                let umfang = d["umfang"].as_str().filter(|u| !u.is_empty()).unwrap_or("abschnitt");
                let max = d["max_zeichen"].as_u64().unwrap_or(if umfang == "notiz" { 8000 } else { 4000 }) as usize;
                let con = self.lesen.lock().unwrap();
                match suche::lesen(&con, nr, umfang, max)? {
                    Some((pfad, text)) => {
                        let j = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
                        let _ = con.execute(
                            "INSERT INTO nutzung(pfad, zaehler, zuletzt) VALUES (?1, 1, ?2)
                             ON CONFLICT(pfad) DO UPDATE SET zaehler=zaehler+1, zuletzt=?2",
                            rusqlite::params![pfad, j],
                        );
                        Ok(json!({"text": text}))
                    }
                    None => Ok(json!({"text": "Diesen Abschnitt gibt es nicht mehr (die Notiz wurde geändert). Bitte neu suchen."})),
                }
            }
            "/fein" => {
                // the window saved new fine values: use them from now on
                *self.fein.write().unwrap() = serde_json::from_value(d["suche"].clone())?;
                Ok(json!({"ok": true}))
            }
            "/anbieter_pruefen" => {
                // one question and one text through the address the window is setting up
                let a: pfade::Anbieter = serde_json::from_value(d["anbieter"].clone())?;
                let (zahlen, ms) = crate::fern::pruefen(&a)?;
                Ok(json!({"zahlen": zahlen, "ms": ms}))
            }
            "/anbieter_modelle" => {
                let a: pfade::Anbieter = serde_json::from_value(d["anbieter"].clone())?;
                let mut probe = a.clone();
                if probe.modell.trim().is_empty() {
                    probe.modell = "-".into(); // the list needs no model yet
                }
                Ok(json!({"modelle": crate::fern::Fern::neu(&probe)?.modelle()?}))
            }
            "/sitzung" => {
                // a session started, was cleared or compacted: it may get everything again
                if let Some(x) = d["sitzung"].as_str() {
                    self.gezeigt.lock().unwrap().remove(x);
                }
                Ok(json!({"ok": true}))
            }
            "/merken" => {
                *self.claude_zuletzt.lock().unwrap() = Instant::now();
                let text = s("text");
                if text.trim().is_empty() {
                    return Err(anyhow!("text fehlt"));
                }
                if d["geteilt"].as_bool() == Some(true) {
                    // for everyone: the team's server keeps it
                    let mut r = self.weiter("/merken", &json!({"titel": s("titel"), "text": text, "bereich": s("bereich")}), true)?;
                    r["geteilt"] = true.into();
                    return Ok(r);
                }
                if d["kern"].as_bool().unwrap_or(false) {
                    let con = crate::db::oeffnen(&self.db)?;
                    let j = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
                    con.execute("INSERT INTO kern(text, nr, angelegt) VALUES (?1, (SELECT coalesce(max(nr),0)+1 FROM kern), ?2)", rusqlite::params![text.trim(), j])?;
                    return Ok(json!({"kern": true}));
                }
                let titel = s("titel");
                let titel = if titel.trim().is_empty() { text.chars().take(60).collect() } else { titel };
                let text = helfer::gestempelt(&Einstellungen::laden().schreiber, &text);
                let (p, neu) = self.schreiben(|con| einlesen::merken(con, &titel, &text, &s("bereich"), &s("herkunft")))?;
                Ok(json!({"pfad": p, "neu": neu}))
            }
            "/aendern" | "/loeschen" if d["nr"].as_i64().is_some_and(|n| n < 0) => self.weiter(pfad, d, true),
            "/server_pruefen" => {
                // the window tests the address and token it is setting up
                let s: pfade::Geteilt = serde_json::from_value(d["server"].clone())?;
                crate::server::fragen(&s, "/status", &json!({}), Duration::from_secs(8))
            }
            "/aendern" => {
                *self.claude_zuletzt.lock().unwrap() = Instant::now();
                let p = self.schreiben(|con| einlesen::aendern(con, &self.e, &s("pfad"), d["nr"].as_i64(), &s("titel"), &s("alt"), &s("neu"), &s("herkunft")))?;
                Ok(json!({"pfad": p}))
            }
            "/loeschen" => {
                *self.claude_zuletzt.lock().unwrap() = Instant::now();
                let p = self.schreiben(|con| einlesen::loeschen(con, &self.e, &s("pfad"), d["nr"].as_i64(), &s("titel"), &s("herkunft")))?;
                Ok(json!({"pfad": p}))
            }
            "/ausgeben" => {
                // the knowledge as Markdown files: all of it into a folder, or only what differs back into the notes folder
                let ziel = PathBuf::from(s("ordner"));
                if !ziel.is_dir() {
                    return Err(anyhow!("Den Ordner gibt es nicht: {}", ziel.display()));
                }
                let con = crate::db::oeffnen(&self.db)?;
                Ok(json!({"geschrieben": einlesen::ausgeben(&con, &ziel, d["alle"].as_bool().unwrap_or(true))?}))
            }
            "/umstieg" => {
                // what switching the place of the knowledge would touch
                let con = self.lesen.lock().unwrap();
                let zahl = |sql: &str| con.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0);
                let abweichend = match &self.e.notizen {
                    Some(n) if n.is_dir() => Some(einlesen::abweichende(&con, n)?.len()),
                    _ => None,
                };
                Ok(json!({
                    "ort": self.e.wissen_ort,
                    "notizen": zahl(&format!("SELECT count(*) FROM quellen WHERE art='wissen' AND pfad NOT LIKE '{}%'", crate::db::EIGEN)),
                    "eigene": zahl(&format!("SELECT count(*) FROM quellen WHERE art='wissen' AND pfad LIKE '{}%'", crate::db::EIGEN)),
                    "ohne_text": zahl("SELECT count(*) FROM quellen WHERE art='wissen' AND inhalt IS NULL"),
                    "abweichend": abweichend,
                }))
            }
            "/kern" => {
                let con = self.lesen.lock().unwrap();
                let mut st = con.prepare("SELECT text FROM kern ORDER BY nr, id")?;
                let zeilen: Vec<String> = st.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
                // ~4 characters per token: stop at the budget.
                let mut rest = self.e.kern_token as usize * 4;
                let mut aus = Vec::new();
                for z in zeilen {
                    if z.chars().count() > rest {
                        break;
                    }
                    rest -= z.chars().count();
                    aus.push(format!("- {z}"));
                }
                Ok(json!({"text": aus.join("\n")}))
            }
            "/zuruecknehmen" => {
                let id = d["id"].as_i64().ok_or_else(|| anyhow!("id fehlt"))?;
                self.schreiben(|con| einlesen::zuruecknehmen(con, id))?;
                Ok(json!({"ok": true}))
            }
            "/helfer" => {
                let w = self.clone();
                std::thread::spawn(move || helfer::ein_schritt(&w, true));
                Ok(json!({"ok": true}))
            }
            "/karten" => {
                let con = self.lesen.lock().unwrap();
                let wartet: Vec<Value> =
                    helfer::wartende_bereiche(&con)?.into_iter().map(|(b, _, n)| json!({"bereich": b, "dokumente": n})).collect();
                let mut st = con.prepare("SELECT bereich, stand FROM karten ORDER BY bereich")?;
                let fertig: Vec<Value> =
                    st.query_map([], |r| Ok(json!({"bereich": r.get::<_, String>(0)?, "stand": r.get::<_, Option<String>>(1)?})))?.collect::<rusqlite::Result<_>>()?;
                Ok(json!({"wartet": wartet, "fertig": fertig, "helfer": *self.helfer_text.lock().unwrap()}))
            }
            "/bauteil" => suche::bauteil(&self.lesen.lock().unwrap(), d["name"].as_str().unwrap_or("")),
            "/verbindungen" => suche::verbindungen(&self.lesen.lock().unwrap(), d["name"].as_str().unwrap_or("")),
            "/import" => {
                let (erg, meldungen) = self.abgleichen(d["neu"].as_bool().unwrap_or(false))?;
                Ok(json!({"ergebnis": erg, "meldungen": meldungen}))
            }
            "/beenden" => {
                self.beenden.store(true, Ordering::SeqCst);
                Ok(json!({"ok": true}))
            }
            _ => Err(anyhow!("unbekannt")),
        }
    }
}

/// Runs the service until /beenden. Blocks.
pub fn starten() -> Result<()> {
    starten_mit(None)
}

/// The service; with `offen` it also answers over the network (`ngr server`).
pub fn starten_mit(offen: Option<crate::server::Offen>) -> Result<()> {
    let e = Einstellungen::laden();
    let t = Instant::now();
    // Only one service per user. An OS file lock is taken before anything heavy is loaded, so a
    // second start exits at once even while the first is still loading its models (it does not
    // answer /status yet then). The lock is held until the process ends; Windows releases it then.
    let _ = std::fs::create_dir_all(pfade::daten());
    let sperre = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(pfade::daten().join(".dienst"))?;
    if sperre.try_lock().is_err() {
        return Err(anyhow!("Dienst läuft schon"));
    }
    std::mem::forget(sperre);
    if anfrage("/status", &json!({}), Duration::from_secs(2)).is_ok() {
        return Err(anyhow!("Dienst läuft schon"));
    }
    if e.datenbank.is_none() {
        pfade::datei_umziehen();
    }
    let db = e.datenbank();
    let con = crate::db::oeffnen(&db)?;
    let d = Arc::new(Dienst {
        e: e.clone(),
        db,
        lesen: Mutex::new(con),
        index: RwLock::new(Arc::new(Index::laden(&crate::db::oeffnen(&e.datenbank())?, None)?)),
        einb: Mutex::new(None),
        sort: Mutex::new(None),
        benutzt: Mutex::new(Instant::now()),
        claude_zuletzt: Mutex::new(Instant::now()),
        gezeigt: Mutex::new(Default::default()),
        modell_fehler: Mutex::new(None),
        fein: RwLock::new(e.suche.clone()),
        geteilt_aus: Arc::new(Mutex::new(None)),
        import: Mutex::new(()),
        fortschritt: Mutex::new(Fortschritt::default()),
        helfer_text: Mutex::new(String::new()),
        letzter_abgleich: Mutex::new(None),
        letzter_fehler: Mutex::new(None),
        start: Instant::now(),
        beenden: AtomicBool::new(false),
    });
    d.index_neu(&d.lesen.lock().unwrap())?;
    // Load models now, so the first question is fast.
    let geraet = d.einbetter().map(|x| x.geraet()).unwrap_or("ohne Modell");
    d.sortierer();
    pfade::melden(&format!("Dienst {VERSION}: {} Abschnitte, {} {geraet} ({:?})", d.index.read().unwrap().anzahl(), e.suchmodell_name(), t.elapsed()));

    let server = tiny_http::Server::http(("127.0.0.1", e.port()))
        .or_else(|_| tiny_http::Server::http(("127.0.0.1", 0)))
        .map_err(|f| anyhow!("{f}"))?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    let schluessel = schluessel_neu();
    std::fs::write(adresse_datei(), json!({"port": port, "schluessel": schluessel, "pid": std::process::id()}).to_string())?;

    if let Some(o) = &offen {
        crate::server::lauschen(d.clone(), o)?;
    }

    // Watcher: keeps the memory in step with the notes and conversations.
    let w = d.clone();
    std::thread::spawn(move || {
        loop {
            if let Err(f) = w.abgleichen(false) {
                pfade::melden(&format!("Abgleich fehlgeschlagen: {f}"));
            }
            std::thread::sleep(ABGLEICH);
        }
    });
    // Unload models after the chosen quiet time (frees graphics memory).
    if e.modell_halten_min > 0 {
        let w = d.clone();
        std::thread::spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(30));
                let ruhig = w.benutzt.lock().unwrap().elapsed() > Duration::from_secs(60 * w.e.modell_halten_min as u64);
                if ruhig && !w.importiert_gerade() && w.einb.lock().unwrap().is_some() {
                    *w.einb.lock().unwrap() = None;
                    *w.sort.lock().unwrap() = None;
                    pfade::melden("Suchmodelle entladen (Ruhezeit)");
                }
            }
        });
    }
    // Helper: learning from finished chats and overview cards, only while Claude is quiet.
    let w = d.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_secs(60));
            helfer::ein_schritt(&w, false);
        }
    });

    let server = Arc::new(server);
    let mut faeden = Vec::new();
    for _ in 0..4 {
        let (s, d, k) = (server.clone(), d.clone(), schluessel.clone());
        faeden.push(std::thread::spawn(move || {
            for mut anf in s.incoming_requests() {
                let erlaubt = anf.headers().iter().any(|h| h.field.equiv("X-Neurogram") && h.value.as_str() == k);
                let mut koerper = String::new();
                let _ = anf.as_reader().take(1 << 20).read_to_string(&mut koerper);
                let (code, antwort) = if !erlaubt {
                    (403, json!({"fehler": "nicht erlaubt"}))
                } else {
                    let daten: Value = serde_json::from_str(&koerper).unwrap_or(json!({}));
                    match d.bearbeiten(anf.url(), &daten) {
                        Ok(v) => (200, v),
                        Err(f) => (500, json!({"fehler": f.to_string()})),
                    }
                };
                let h = tiny_http::Header::from_bytes("Content-Type", "application/json; charset=utf-8").unwrap();
                let _ = anf.respond(tiny_http::Response::from_string(antwort.to_string()).with_header(h).with_status_code(code));
                if d.beenden.load(Ordering::SeqCst) {
                    s.unblock();
                    let _ = std::fs::remove_file(adresse_datei());
                    std::process::exit(0);
                }
            }
        }));
    }
    for f in faeden {
        let _ = f.join();
    }
    Ok(())
}
