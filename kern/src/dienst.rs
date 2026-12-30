//! Background service: keeps the search model and vectors in memory, answers on localhost only.
//!
//! Each Windows user runs their own service. It binds 127.0.0.1 on a free port and writes
//! port + a random key into the user's own data folder; requests without the key are
//! refused, so another user on the same machine cannot read this user's memory.
//! Models load at the start, with a coding tool or on first use (setting modell_laden) and give
//! their memory back after a quiet time or while a game needs it (see the memory keeper below).
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::einlesen::{self, Rechner};
use crate::helfer;
use crate::modell::{Einbetter, Netz, Takt};
use crate::pfade::{self, Einstellungen};
use crate::suche::{self, Anfrage, Index};

const ABGLEICH: Duration = Duration::from_secs(60);
/// "kurz": the models leave the memory this long after the last question. One message often
/// brings several searches within seconds, and loading costs more than searching.
const KURZ_HALTEN: Duration = Duration::from_secs(20);
/// Reading in much at once: after this long what is done so far becomes searchable.
const RUNDE: Duration = Duration::from_secs(180);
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
    /// Why the models are not in memory right now (None while they are).
    ruht: Mutex<Option<Ruht>>,
    /// What the memory keeper saw last on this PC (coding tools, a game in the way).
    umfeld: Mutex<crate::system::Umfeld>,
    /// The device the search model ran on last.
    geraet_zuletzt: Mutex<String>,
    helfer_laeuft: AtomicBool,
    /// Last use of a model (any) and last request from Claude (hook or tool).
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
    /// How many wait to write while an import runs: it lets them in after its next batch.
    schreiber_warten: AtomicUsize,
    fortschritt: Mutex<Fortschritt>,
    pub helfer_text: Mutex<String>,
    letzter_abgleich: Mutex<Option<String>>,
    letzter_fehler: Mutex<Option<String>>,
    pub start: Instant,
    beenden: AtomicBool,
}

/// Why the models were put to rest; decides what wakes them again.
#[derive(Clone, PartialEq)]
enum Ruht {
    /// never loaded yet: the user wants them only when needed
    Wartet(&'static str),
    /// unused for the chosen quiet time
    Ruhe,
    /// "kurz": given back right after the search
    Kurz,
    /// a game or a named program needed the memory
    ImWeg(String),
    /// the user pressed "free memory now"
    Hand,
}

impl Ruht {
    fn text(&self) -> String {
        match self {
            Ruht::Wartet(t) => t.to_string(),
            Ruht::Ruhe => "Ruhezeit".into(),
            Ruht::Kurz => "nach der Suche gleich freigegeben".into(),
            Ruht::ImWeg(t) => t.clone(),
            Ruht::Hand => "von Hand freigegeben".into(),
        }
    }
}

/// The graphics card went away under a loaded model (driver update, standby, a hung device).
/// Its sessions are dead then and every further call fails until they are loaded afresh.
fn geraet_verloren(f: &anyhow::Error) -> bool {
    let t = format!("{f:#}");
    ["887A", "DmlExecutionProvider", "DXGI_ERROR", "device removed", "device hung"].iter().any(|m| t.contains(m))
}

/// The graphics card's memory, with what the learning model holds in its own process.
fn speicher() -> Option<crate::grafikspeicher::Stand> {
    let mut s = crate::grafikspeicher::lesen()?;
    s.eigen_mb = (s.eigen_mb + crate::lernmodell::grafik_mb()).min(s.gesamt_mb);
    Some(s)
}

/// Adds one request to today's usage. Never fails the request it counts.
fn zaehlen(con: &Connection, art: &str, treffer: usize, zeichen: usize, ganz: usize) {
    let _ = con.execute(
        "INSERT INTO verbrauch(tag, art, anfragen, treffer, zeichen, ganz) VALUES (?1, ?2, 1, ?3, ?4, ?5)
         ON CONFLICT(tag, art) DO UPDATE SET anfragen=anfragen+1, treffer=treffer+?3, zeichen=zeichen+?4, ganz=ganz+?5",
        rusqlite::params![chrono::Local::now().format("%Y-%m-%d").to_string(), art, treffer as i64, zeichen as i64, ganz.max(zeichen) as i64],
    );
}

impl Dienst {
    /// The search model, loaded on first use.
    pub fn einbetter(&self) -> Option<Arc<Einbetter>> {
        if self.e.suchmodell.is_empty() {
            return None;
        }
        *self.benutzt.lock().unwrap() = Instant::now();
        let mut g = self.einb.lock().unwrap();
        if g.is_none() {
            match Einbetter::fuer(&self.e) {
                Ok(Some(e)) => {
                    // it works again: an earlier failure is over
                    *self.modell_fehler.lock().unwrap() = None;
                    *self.geraet_zuletzt.lock().unwrap() = e.geraet().to_string();
                    *g = Some(Arc::new(e));
                    *self.ruht.lock().unwrap() = None;
                }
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

    /// The search model only if it is in memory. The check that runs every minute must not wake
    /// a model that was put to rest to free memory.
    fn einbetter_wach(&self) -> Option<Arc<Einbetter>> {
        self.einb.lock().unwrap().clone()
    }

    /// Seconds since an assistant last asked something; None while none has since the start.
    pub fn ki_vor_s(&self) -> Option<u64> {
        let z = *self.claude_zuletzt.lock().unwrap();
        (z > self.start).then(|| z.elapsed().as_secs())
    }

    fn geladen(&self) -> bool {
        self.einb.lock().unwrap().is_some() || self.sort.lock().unwrap().is_some()
    }

    /// Gives the models' memory back; the next request loads them again.
    fn entladen(&self, grund: Ruht) -> bool {
        let einb = self.einb.lock().unwrap_or_else(|p| p.into_inner()).take().is_some();
        let sort = self.sort.lock().unwrap_or_else(|p| p.into_inner()).take().is_some();
        if einb || sort {
            crate::system::speicher_zurueck();
            pfade::melden(&format!("Suchmodelle entladen ({})", grund.text()));
            *self.ruht.lock().unwrap() = Some(grund);
        }
        einb || sort
    }

    fn sortierer(&self) -> Option<Arc<Netz>> {
        if !self.e.sortiert() {
            return None;
        }
        let mut g = self.sort.lock().unwrap();
        if g.is_none() {
            match Netz::laden(&self.e.modelle().join(&self.e.sortierer), self.e.grafikkarte, 32, 160, 0) {
                Ok(s) => *g = Some(Arc::new(s)),
                Err(f) => pfade::melden(&format!("Nachsortierer nicht geladen: {f}")),
            }
        }
        g.clone()
    }

    /// After a lost graphics card: forget the loaded models, the next use loads them again
    /// (on the processor if the card stays away). Returns whether that was the reason.
    fn modelle_neu(&self, f: &anyhow::Error) -> bool {
        if !geraet_verloren(f) {
            return false;
        }
        pfade::melden("Die Grafikkarte hat die Modelle verloren. Sie werden neu geladen.");
        *self.einb.lock().unwrap_or_else(|p| p.into_inner()) = None;
        *self.sort.lock().unwrap_or_else(|p| p.into_inner()) = None;
        true
    }

    fn index_neu(&self, con: &Connection) -> Result<()> {
        let id = self.e.vektor_id();
        *self.index.write().unwrap() = Arc::new(Index::laden(con, id.as_deref())?);
        Ok(())
    }

    /// What the importer needs to turn sections into vectors.
    fn rechner<'a>(&self, einb: &'a Option<Arc<Einbetter>>, halt: &'a dyn Fn() -> bool) -> Rechner<'a> {
        // Not in memory: the importer loads what it needs itself, on the device the model ran on
        // last, but never on the graphics card while a game needs it.
        let gpu = match einb {
            Some(x) => x.geraet() == "Grafikkarte",
            None => *self.geraet_zuletzt.lock().unwrap() == "Grafikkarte" && self.umfeld.lock().unwrap().im_weg.is_none(),
        };
        Rechner { modelle: self.e.modelle(), modell: self.e.suchmodell.clone(), id: self.e.vektor_id().unwrap_or_default(), gpu, abfrage: einb.as_deref(), takt: if self.e.volle_leistung() { Takt::VOLL } else { Takt::HINTERGRUND }, hoechstens: usize::MAX, schon: 0, halt }
    }

    /// Reads in what is new. Much at once goes in rounds: in between, what is done so far
    /// becomes searchable and whoever wants to write a note gets the database.
    fn abgleichen(&self, alles_neu: bool) -> Result<(einlesen::Ergebnis, Vec<String>)> {
        let mut summe = einlesen::Ergebnis::default();
        let mut meldungen = Vec::new();
        let mut erste = true;
        loop {
            let (r, m) = self.runde(alles_neu && erste, summe.vektoren)?;
            meldungen.extend(m);
            summe = einlesen::Ergebnis {
                neu: summe.neu + r.neu,
                entfernt: summe.entfernt + r.entfernt,
                gleich: if erste { r.gleich } else { summe.gleich },
                vektoren: summe.vektoren + r.vektoren,
                offen: r.offen,
            };
            erste = false;
            if r.offen == 0 {
                return Ok((summe, meldungen));
            }
            // Slow reading can last for hours. A game that starts meanwhile gets the machine to
            // itself, and as nothing is running then, the memory keeper can free the models too.
            while self.einlesen_ruht() {
                self.fortschritt.lock().unwrap_or_else(|p| p.into_inner()).laeuft = false;
                std::thread::sleep(Duration::from_secs(5));
            }
            // the lock is not fair: without a gap the next round would take it again at once
            std::thread::sleep(Duration::from_millis(300));
        }
    }

    fn einlesen_ruht(&self) -> bool {
        !self.e.volle_leistung() && self.im_weg().is_some()
    }

    fn runde(&self, alles_neu: bool, schon: usize) -> Result<(einlesen::Ergebnis, Vec<String>)> {
        // A panic in an earlier run must not lock the importer for good.
        let _sperre = self.import.lock().unwrap_or_else(|p| p.into_inner());
        let meldungen = Mutex::new(Vec::new());
        let melden = |t: &str, f: usize, g: usize| {
            meldungen.lock().unwrap_or_else(|p| p.into_inner()).push(t.to_string());
            *self.fortschritt.lock().unwrap_or_else(|p| p.into_inner()) = Fortschritt { text: t.into(), fertig: f, gesamt: g, laeuft: true };
        };
        let beginn = Instant::now();
        let halt = || self.schreiber_warten.load(Ordering::SeqCst) > 0 || beginn.elapsed() > RUNDE || self.einlesen_ruht();
        let lauf = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<einlesen::Ergebnis> {
            let con = crate::db::oeffnen(&self.db)?;
            // a model behind an address costs no memory here; a local one stays at rest
            let einb = if alles_neu || self.e.suchmodell == pfade::FERN { self.einbetter() } else { self.einbetter_wach() };
            let r = Rechner { schon, ..self.rechner(&einb, &halt) };
            let erg = einlesen::importieren(&con, &self.e, &r, alles_neu, &melden)?;
            if erg.neu > 0 || erg.entfernt > 0 || erg.vektoren > 0 || alles_neu {
                self.index_neu(&con)?;
                pfade::melden(&format!("Abgleich: {erg:?}"));
            }
            Ok(erg)
        }));
        if matches!(&lauf, Ok(Ok(e)) if e.vektoren > 0) {
            crate::system::speicher_zurueck();
        }
        // more to come: it still counts as running
        self.fortschritt.lock().unwrap_or_else(|p| p.into_inner()).laeuft = matches!(&lauf, Ok(Ok(e)) if e.offen > 0);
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
        if erg.offen > 0 {
            return Ok((erg, meldungen.into_inner().unwrap_or_else(|p| p.into_inner())));
        }
        *self.letzter_abgleich.lock().unwrap() = Some(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        Ok((erg, meldungen.into_inner().unwrap_or_else(|p| p.into_inner())))
    }

    /// After own documents changed: vectors for the new text, then a fresh index.
    pub fn nachziehen(&self, con: &Connection) -> Result<()> {
        let einb = self.einbetter();
        // While much is being read in, only the newest: that is what was just written.
        let hoechstens = if self.importiert_gerade() { 16 } else { usize::MAX };
        let takt = if self.e.volle_leistung() { Takt::VOLL } else { Takt::frage() }; // somebody waits
        let r = Rechner { hoechstens, takt, ..self.rechner(&einb, &|| false) };
        einlesen::vektoren_berechnen(con, &r, &|_, _, _| {})?;
        self.index_neu(con)
    }

    /// Runs `f` on a writing connection while no import runs, then updates vectors and index.
    pub fn schreiben<T>(&self, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
        self.schreiber_warten.fetch_add(1, Ordering::SeqCst);
        let sperre = self.import.lock();
        self.schreiber_warten.fetch_sub(1, Ordering::SeqCst);
        let _sperre = sperre.unwrap_or_else(|p| p.into_inner());
        let con = crate::db::oeffnen(&self.db)?;
        let t = f(&con)?;
        if let Err(f) = self.nachziehen(&con) {
            // what was written stays and is found by its words; its vectors follow with the next
            // run of the watcher. An error here would make the assistant save it a second time.
            if !self.modelle_neu(&f) {
                pfade::melden(&format!("Geschrieben, aber noch ohne Vektoren: {f}"));
            }
            if let Err(f) = self.index_neu(&con) {
                pfade::melden(&format!("Geschrieben, aber der Suchindex ist noch alt: {f}"));
            }
        }
        Ok(t)
    }

    /// A game or a program the user named that needs the memory right now.
    pub fn im_weg(&self) -> Option<String> {
        self.umfeld.lock().unwrap().im_weg.clone()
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
            "ruht": self.ruht.lock().unwrap().as_ref().map(|r| r.text()),
            "umfeld": *self.umfeld.lock().unwrap(),
            "speicher": speicher(),
            "lernmodell": crate::lernmodell::laeuft(),
            "ki_vor_s": self.ki_vor_s(),
            "helfer_laeuft": self.helfer_laeuft.load(Ordering::Relaxed),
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
            "helfer_fehler": helfer::fehler().map(|mut f| {
                if f["art"] == "kontingent" {
                    f["wartend"] = json!(helfer::wartende_chats(&con).unwrap_or(0));
                }
                f
            }),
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
            // what the program asks for in the background: no look into the database
            "/umfeld" => Ok(json!({
                "umfeld": *self.umfeld.lock().unwrap(),
                "geladen": self.geladen(),
                "speicher": speicher(),
            })),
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
                    // the assistant gets pointers to further hits; the window asks for them itself
                    titel_mehr: d["titel_mehr"].as_u64().map(|x| x as usize).unwrap_or(if von_claude { fein.titel_mehr.min(10) as usize } else { 0 }),
                    // a few words of each further hit say more than its title, for little
                    titel_zeichen: if von_claude { suche::KURZ_ZEICHEN } else { 0 },
                };
                // the team's server is asked at the same time; it must not slow the own search down
                let pause = self.geteilt_aus.lock().unwrap().as_ref().is_some_and(|(t, _)| t.elapsed() < Duration::from_secs(60));
                let fern = self.geteilt().filter(|s| s.suchen && !pause && a.ab == 0 && a.ordner.is_none() && d["nur_lokal"].as_bool() != Some(true)).cloned().map(|s| {
                    let anf = json!({"frage": a.frage, "n": a.n.min(s.anzahl.clamp(1, 20)), "max_zeichen": a.max_zeichen, "min_punkte": a.min_punkte, "seit": a.seit});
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
                let fund = match suche::suchen(&con, &idx, einb.as_deref(), sort.as_deref(), &a) {
                    Ok(f) => f,
                    Err(f) if self.modelle_neu(&f) => {
                        let (einb, sort) = (self.einbetter(), self.sortierer());
                        suche::suchen(&con, &idx, einb.as_deref(), sort.as_deref(), &a)?
                    }
                    Err(f) => return Err(f),
                };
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
                if fein.fakten && von_claude && a.ab == 0 {
                    let f = suche::fakten(&con, a.frage);
                    if !f.is_empty() {
                        text = format!("Bekannte Werte: {}\n\n{text}", f.join(" · "));
                    }
                }
                // whole notes against what was handed over: the saving this search made
                let mut notizen: std::collections::HashMap<&str, usize> = Default::default();
                for x in tr.iter().filter(|x| !x.nur_titel) {
                    notizen.insert(x.pfad.as_str(), x.notiz_zeichen);
                }
                let ganz: usize = notizen.values().sum();
                if von_claude {
                    zaehlen(&con, if sitzung.is_some() { "einblenden" } else { "werkzeug" }, tr.iter().filter(|x| !x.nur_titel).count(), text.chars().count(), ganz);
                }
                // shared knowledge: its own block below, so Claude sees where a hit comes from
                // the own answer waits for the server only a moment
                let mut fremd: Vec<suche::Treffer> = fern.and_then(|f| f.recv_timeout(Duration::from_millis(1200)).ok()).unwrap_or_default();
                // The same thing twice costs tokens and tells nothing new. On the user's own server
                // lie the notes this device sent there: what the device has itself, it has already
                // searched, so the server adds only what is missing here.
                let eigen_server = self.geteilt().is_some_and(|g| g.art == "eigen");
                fremd.retain(|f| {
                    let gleich = tr.iter().any(|t| (t.titel == f.titel && t.ueberschrift == f.ueberschrift) || (!f.text.is_empty() && t.text == f.text));
                    let hier = eigen_server && {
                        let ohne = f.pfad.strip_prefix(crate::db::EIGEN).unwrap_or(&f.pfad);
                        con.query_row("SELECT 1 FROM quellen WHERE pfad=?1 OR pfad=?2", rusqlite::params![ohne, f.pfad], |_| Ok(())).is_ok()
                    };
                    !gleich && !hier
                });
                if !fremd.is_empty() {
                    let f2 = suche::Form { stark: form.stark, gezeigt: form.gezeigt, weitere: 0, hinweis: false };
                    let (t2, m2) = suche::als_text_mit(&fremd, &f2);
                    if !t2.is_empty() {
                        let eigen = self.geteilt().is_some_and(|g| g.art == "eigen");
                        text.push_str(&format!("{}{} ({}):\n{t2}", if text.is_empty() { "" } else { "\n" }, if eigen { "Von deinem Server" } else { "Geteiltes Wissen" }, fremd[0].geteilt.as_deref().unwrap_or("Server")));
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
                Ok(json!({"text": text, "treffer": tr, "weitere": fund.weitere, "ganz": ganz, "ms": t.elapsed().as_millis() as u64, "ueblich": [fund.ueblich.0, fund.ueblich.1]}))
            }
            "/lesen" => {
                *self.claude_zuletzt.lock().unwrap() = Instant::now();
                // a note by its name ("Start.md") instead of a hit number: the whole note by default
                let name = d["pfad"].as_str().map(str::trim).filter(|p| !p.is_empty());
                let nr = match (d["nr"].as_i64(), name) {
                    (Some(nr), _) => nr,
                    (None, Some(name)) => match suche::nummer_zu(&self.lesen.lock().unwrap(), name)? {
                        Ok(Some(nr)) => nr,
                        Ok(None) => return Ok(json!({"text": format!("No note has this name: {name}. Please search with recall.")})),
                        Err(viele) => return Ok(json!({"text": format!("Several notes have this name, please give the whole path:\n{}", viele.join("\n"))})),
                    },
                    (None, None) => return Err(anyhow!("Which note? Please give number (the #number of a hit) or path.")),
                };
                if nr < 0 {
                    return self.weiter("/lesen", d, false);
                }
                let umfang = d["umfang"].as_str().filter(|u| !u.is_empty()).unwrap_or(if d["nr"].is_null() { "notiz" } else { "abschnitt" });
                // a note asked for by its name is wanted whole: more room than for a hit that is read on
                let max = d["max_zeichen"].as_u64().unwrap_or(if d["nr"].is_null() { 24_000 } else if umfang == "notiz" { 8000 } else { 4000 }) as usize;
                let con = self.lesen.lock().unwrap();
                match suche::lesen(&con, nr, umfang, max)? {
                    Some((pfad, text)) => {
                        let j = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
                        let _ = con.execute(
                            "INSERT INTO nutzung(pfad, zaehler, zuletzt) VALUES (?1, 1, ?2)
                             ON CONFLICT(pfad) DO UPDATE SET zaehler=zaehler+1, zuletzt=?2",
                            rusqlite::params![pfad, j],
                        );
                        let ganz: i64 = con.query_row("SELECT length(coalesce(inhalt, '')) FROM quellen WHERE pfad=?1", [&pfad], |r| r.get(0)).unwrap_or(0);
                        zaehlen(&con, "lesen", 1, text.chars().count(), (ganz as usize).max(text.chars().count()));
                        Ok(json!({"text": text}))
                    }
                    None => Ok(json!({"text": "This section no longer exists (the note was changed). Please search again."})),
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
                // one's own server keeps what is remembered, so every device knows it; without
                // the server it is kept here instead of being lost
                let eigener = self.geteilt().is_some_and(|g| g.art == "eigen" && g.schreiben) && d["lokal"].as_bool() != Some(true) && !d["kern"].as_bool().unwrap_or(false);
                if d["geteilt"].as_bool() == Some(true) || eigener {
                    match self.weiter("/merken", &json!({"titel": s("titel"), "text": text, "bereich": s("bereich"), "art": s("art"), "wichtig": d["wichtig"]}), true) {
                        Ok(mut r) => {
                            r["geteilt"] = true.into();
                            return Ok(r);
                        }
                        Err(f) if eigener && d["geteilt"].as_bool() != Some(true) => pfade::melden(&format!("Server nicht erreichbar, hier gemerkt: {f}")),
                        Err(f) => return Err(f),
                    }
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
                // a kind without an area files itself: wishes with wishes, procedures with procedures
                let sorte = s("art");
                let bereich = if s("bereich").trim().is_empty() && !sorte.is_empty() { crate::merk::bereich_von(&sorte).to_string() } else { s("bereich") };
                let (p, neu) = self.schreiben(|con| {
                    let (p, neu) = einlesen::merken(con, &titel, &text, &bereich, &s("herkunft"))?;
                    if !sorte.is_empty() {
                        let j = chrono::Local::now().format("%Y-%m-%d %H:%M").to_string();
                        crate::merk::eintragen(con, &p, &sorte, d["wichtig"].as_i64().unwrap_or(2), "gefolgert", &s("herkunft"), text.trim(), &j)?;
                    }
                    Ok((p, neu))
                })?;
                Ok(json!({"pfad": p, "neu": neu}))
            }
            "/aendern" | "/loeschen" if d["nr"].as_i64().is_some_and(|n| n < 0) => self.weiter(pfad, d, true),
            "/server_pruefen" => {
                // the window tests the address and token it is setting up
                let s: pfade::Geteilt = serde_json::from_value(d["server"].clone())?;
                let r = crate::server::fragen(&s, "/status", &json!({}), Duration::from_secs(8))?;
                if self.geteilt().is_some_and(|g| g.adresse == s.adresse) {
                    *self.geteilt_aus.lock().unwrap() = None; // it answers again
                }
                Ok(r)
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
                // the window tries its own switches before saving them
                let mut e = self.e.clone();
                for (k, ziel) in [("gelernt", &mut e.kern_gelernt), ("karte", &mut e.kern_karte), ("neu", &mut e.kern_neu)] {
                    if let Some(w) = d[k].as_bool() {
                        *ziel = w;
                    }
                }
                if let Some(t) = d["token"].as_u64() {
                    e.kern_token = t as u32;
                }
                let con = self.lesen.lock().unwrap();
                let teile = crate::merk::kern(&con, &e)?;
                let text = crate::merk::kern_text(&teile);
                if d["claude"].as_bool() == Some(true) && !text.is_empty() {
                    zaehlen(&con, "kern", teile.iter().map(|t| t.zeilen.len()).sum(), text.chars().count(), text.chars().count());
                }
                Ok(json!({"text": text, "teile": teile}))
            }
            // a device hands whole notes over (its own server, or this service itself)
            "/ablegen" => {
                let leer = Vec::new();
                let notizen = d["notizen"].as_array().unwrap_or(&leer);
                if notizen.len() > 200 {
                    return Err(anyhow!("Höchstens 200 Notizen auf einmal."));
                }
                let herkunft = s("herkunft");
                let (neu, gleich, aus) = self.schreiben(|con| {
                    let (mut neu, mut gleich, mut aus) = (0u32, 0u32, 0u32);
                    for n in notizen {
                        let (pfad, inhalt) = (n["pfad"].as_str().unwrap_or(""), n["inhalt"].as_str().unwrap_or(""));
                        let Some(ziel) = einlesen::abgelegt_pfad(pfad).filter(|_| !inhalt.trim().is_empty()) else {
                            aus += 1;
                            continue;
                        };
                        let titel = n["titel"].as_str().filter(|t| !t.trim().is_empty()).map(str::to_string)
                            .unwrap_or_else(|| ziel.rsplit('/').next().unwrap_or("").trim_end_matches(".md").to_string());
                        if einlesen::ablegen(con, &ziel, &titel, inhalt, &herkunft)? { neu += 1 } else { gleich += 1 }
                    }
                    Ok((neu, gleich, aus))
                })?;
                Ok(json!({"neu": neu, "gleich": gleich, "ausgelassen": aus}))
            }
            // this device's notes go to the user's server (only from here, never over the network)
            "/hochladen" => {
                let g = self.geteilt().ok_or_else(|| anyhow!("Es ist kein Server eingerichtet."))?.clone();
                if !g.schreiben {
                    return Err(anyhow!("Schreiben auf dem Server ist ausgeschaltet. Bitte erst „Dort schreiben“ einschalten."));
                }
                let zeilen: Vec<(String, String, String)> = {
                    let con = self.lesen.lock().unwrap();
                    let mut st = con.prepare("SELECT pfad, titel, inhalt FROM quellen WHERE art='wissen' AND inhalt IS NOT NULL ORDER BY pfad")?;
                    st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.filter_map(|r| r.ok()).collect()
                };
                let (mut neu, mut gleich, mut aus) = (0i64, 0i64, 0i64);
                let mut stapel: Vec<Value> = Vec::new();
                let mut gewicht = 0usize;
                let mut senden = |stapel: &mut Vec<Value>| -> Result<()> {
                    if stapel.is_empty() {
                        return Ok(());
                    }
                    let r = crate::server::fragen(&g, "/ablegen", &json!({"notizen": std::mem::take(stapel)}), Duration::from_secs(600))?;
                    neu += r["neu"].as_i64().unwrap_or(0);
                    gleich += r["gleich"].as_i64().unwrap_or(0);
                    aus += r["ausgelassen"].as_i64().unwrap_or(0);
                    Ok(())
                };
                let mut zu_gross = 0i64;
                for (pfad, titel, inhalt) in &zeilen {
                    // the server reads at most 8 MB per request
                    if inhalt.len() > 6_000_000 {
                        zu_gross += 1;
                        continue;
                    }
                    if gewicht + inhalt.len() > 1_500_000 || stapel.len() >= 40 {
                        senden(&mut stapel)?;
                        gewicht = 0;
                    }
                    gewicht += inhalt.len();
                    stapel.push(json!({"pfad": pfad, "titel": titel, "inhalt": inhalt}));
                }
                senden(&mut stapel)?;
                Ok(json!({"gesamt": zeilen.len(), "neu": neu, "gleich": gleich, "ausgelassen": aus + zu_gross}))
            }
            "/zuruecknehmen" => {
                let id = d["id"].as_i64().ok_or_else(|| anyhow!("id fehlt"))?;
                self.schreiben(|con| einlesen::zuruecknehmen(con, id))?;
                Ok(json!({"ok": true}))
            }
            "/verlauf" => {
                // what went to the assistant and what the memory took in, per day
                let con = self.lesen.lock().unwrap();
                let ab = (chrono::Local::now() - chrono::Duration::days(d["tage"].as_i64().unwrap_or(400).clamp(1, 3660))).format("%Y-%m-%d").to_string();
                let mut st = con.prepare("SELECT tag, art, anfragen, treffer, zeichen, ganz FROM verbrauch WHERE tag >= ?1 ORDER BY tag")?;
                let verbrauch: Vec<Value> = st
                    .query_map([&ab], |r| Ok(json!({"tag": r.get::<_, String>(0)?, "art": r.get::<_, String>(1)?, "anfragen": r.get::<_, i64>(2)?, "treffer": r.get::<_, i64>(3)?, "zeichen": r.get::<_, i64>(4)?, "ganz": r.get::<_, i64>(5)?})))?
                    .collect::<rusqlite::Result<_>>()?;
                let mut st = con.prepare("SELECT substr(zeit, 1, 10) t, count(*) FROM gelernt WHERE zurueck=0 AND art IN ('neu','geaendert') AND zeit >= ?1 GROUP BY t ORDER BY t")?;
                let gelernt: Vec<Value> = st.query_map([&ab], |r| Ok(json!({"tag": r.get::<_, String>(0)?, "zahl": r.get::<_, i64>(1)?})))?.collect::<rusqlite::Result<_>>()?;
                let mut st = con.prepare(
                    "SELECT substr(coalesce(geaendert, importiert), 1, 10) t, sum(art='wissen'), sum(art<>'wissen') FROM quellen
                     WHERE coalesce(geaendert, importiert) >= ?1 GROUP BY t ORDER BY t",
                )?;
                let quellen: Vec<Value> = st.query_map([&ab], |r| Ok(json!({"tag": r.get::<_, String>(0)?, "notizen": r.get::<_, i64>(1)?, "chats": r.get::<_, i64>(2)?})))?.collect::<rusqlite::Result<_>>()?;
                Ok(json!({"verbrauch": verbrauch, "gelernt": gelernt, "quellen": quellen}))
            }
            "/merksatz" => {
                // the window: pin into the core (1), keep out of it (-1), or let kind and weight decide (0)
                let con = crate::db::oeffnen(&self.db)?;
                let n = con.execute(
                    "UPDATE merksaetze SET kern=?1, gewicht=coalesce(?2, gewicht), sorte=coalesce(?3, sorte) WHERE pfad=?4",
                    rusqlite::params![d["kern"].as_i64().unwrap_or(0).clamp(-1, 1), d["gewicht"].as_i64().map(|g| g.clamp(1, 3)), d["sorte"].as_str().filter(|x| crate::merk::SORTEN.contains(x)), s("pfad")],
                )?;
                Ok(json!({"ok": n > 0}))
            }
            "/helfer" => {
                let w = self.clone();
                w.helfer_laeuft.store(true, Ordering::Relaxed);
                std::thread::spawn(move || {
                    helfer::ein_schritt(&w, true);
                    w.helfer_laeuft.store(false, Ordering::Relaxed);
                });
                Ok(json!({"ok": true}))
            }
            "/lernkosten" => {
                // a connection of its own: going through a month of conversations must not hold up the search
                helfer::kosten(&crate::db::oeffnen(&self.db)?, &Einstellungen::laden().schreiber)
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
                let neu = d["neu"].as_bool().unwrap_or(false);
                // Slow reading can take hours, and only four threads answer requests: this one
                // does the first round, the watcher goes on with the rest.
                let (erg, meldungen) = if self.e.volle_leistung() { self.abgleichen(neu)? } else { self.runde(neu, 0)? };
                Ok(json!({"ergebnis": erg, "meldungen": meldungen}))
            }
            "/sichern" => {
                // a complete copy of the knowledge file into the folder the user chose
                let e = Einstellungen::laden();
                let ordner = e.sicherung_ordner.ok_or_else(|| anyhow!("Es ist kein Ordner für die Sicherung gewählt."))?;
                let datei = crate::sichern::sichern(&self.db, &ordner, e.sicherung_behalten as usize)?;
                pfade::melden(&format!("Sicherung geschrieben: {}", datei.display()));
                Ok(crate::sichern::stand(Some(&ordner)))
            }
            "/freigeben" => {
                let lernt = crate::lernmodell::freigeben();
                Ok(json!({"frei": self.entladen(Ruht::Hand) || lernt}))
            }
            "/beenden" => {
                self.beenden.store(true, Ordering::SeqCst);
                Ok(json!({"ok": true}))
            }
            _ => Err(anyhow!("unbekannt")),
        }
    }
}

/// Ends the service with everything it started. Nothing of ours stays behind.
fn schluss() -> ! {
    crate::lernmodell::fuer_immer_beenden();
    crate::ki::abbrechen();
    let _ = std::fs::remove_file(adresse_datei());
    std::process::exit(0);
}

/// Runs the service until /beenden. Blocks.
/// `draussen`: this is already the start outside another app's package, there is no further one.
/// `anstoss`: an assistant wants it, not the user: it stays off if the user quit Neurogram.
pub fn starten(draussen: bool, anstoss: bool) -> Result<()> {
    // Below another app's package every new file would be a private copy nobody else sees.
    // This start hands over to one outside and ends.
    if crate::paket::umgeleitet() {
        let r = if draussen { Err(anyhow!("auch der zweite Start läuft im Paket einer anderen App")) } else { crate::paket::draussen_rufen(if anstoss { "dienst anstoss" } else { "dienst" }) };
        if let Err(f) = &r {
            pfade::melden(&format!("Der Dienst konnte aus der App heraus nicht starten: {f}. Neurogram einmal über das Startmenü öffnen hilft."));
        }
        return r;
    }
    if !anstoss {
        crate::client::einschalten();
    } else if crate::client::ausgeschaltet() {
        return Ok(());
    }
    // Quitting must reach the service at every moment, also while it still loads its models and
    // answers nobody, or while all its threads are busy.
    std::thread::spawn(|| {
        while !crate::client::ausgeschaltet() {
            std::thread::sleep(Duration::from_millis(700));
        }
        schluss();
    });
    starten_mit(None)
}

/// The service; with `offen` it also answers over the network (`ngr server`).
pub fn starten_mit(offen: Option<crate::server::Offen>) -> Result<()> {
    let mut e = Einstellungen::laden();
    if offen.is_some() {
        // nobody sits next to a server, and many ask it at once
        e.leistung = "voll".into();
    }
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
        ruht: Mutex::new(None),
        umfeld: Mutex::new(crate::system::umfeld(&e)),
        geraet_zuletzt: Mutex::new(String::new()),
        helfer_laeuft: AtomicBool::new(false),
        benutzt: Mutex::new(Instant::now()),
        claude_zuletzt: Mutex::new(Instant::now()),
        gezeigt: Mutex::new(Default::default()),
        modell_fehler: Mutex::new(None),
        fein: RwLock::new(e.suche.clone()),
        geteilt_aus: Arc::new(Mutex::new(None)),
        import: Mutex::new(()),
        schreiber_warten: AtomicUsize::new(0),
        fortschritt: Mutex::new(Fortschritt::default()),
        helfer_text: Mutex::new(String::new()),
        letzter_abgleich: Mutex::new(None),
        letzter_fehler: Mutex::new(None),
        start: Instant::now(),
        beenden: AtomicBool::new(false),
    });
    d.index_neu(&d.lesen.lock().unwrap())?;
    // Load the models now, so the first question is fast. Unless the user wants them only when
    // needed, or a game has the memory right now.
    let (werkzeug, im_weg) = { let u = d.umfeld.lock().unwrap(); (!u.werkzeuge.is_empty(), u.im_weg.clone()) };
    let geraet = if let Some(g) = im_weg {
        *d.ruht.lock().unwrap() = Some(Ruht::ImWeg(g));
        "noch nicht geladen"
    } else if e.modell_laden == "bedarf" || e.leistung == "kurz" {
        *d.ruht.lock().unwrap() = Some(Ruht::Wartet("wartet auf die erste Frage"));
        "noch nicht geladen"
    } else if e.modell_laden == "werkzeug" && !werkzeug {
        *d.ruht.lock().unwrap() = Some(Ruht::Wartet("wartet auf ein Coding-Tool oder die erste Frage"));
        "noch nicht geladen"
    } else {
        let g = d.einbetter().map(|x| x.geraet()).unwrap_or("ohne Modell");
        d.sortierer();
        g
    };
    pfade::melden(&format!("Dienst {VERSION}: {} Abschnitte, {} {geraet} ({:?})", d.index.read().unwrap().anzahl(), e.suchmodell_name(), t.elapsed()));

    let server = tiny_http::Server::http(("127.0.0.1", e.port()))
        .or_else(|_| tiny_http::Server::http(("127.0.0.1", 0)))
        .map_err(|f| anyhow!("{f}"))?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    let schluessel = schluessel_neu();
    std::fs::write(adresse_datei(), json!({"port": port, "schluessel": schluessel, "pid": std::process::id()}).to_string())?;
    crate::client::start_fertig();

    if let Some(o) = &offen {
        crate::server::lauschen(d.clone(), o)?;
    }

    // Watcher: keeps the memory in step with the notes and conversations.
    let w = d.clone();
    std::thread::spawn(move || {
        if !w.e.volle_leistung() {
            crate::system::faden_leise();
        }
        loop {
            if let Err(f) = w.abgleichen(false) {
                pfade::melden(&format!("Abgleich fehlgeschlagen: {f}"));
                w.modelle_neu(&f);
            }
            std::thread::sleep(ABGLEICH);
        }
    });
    // Memory keeper: gives the models' memory back while they are unused or in the way of a
    // game, and has them ready again when a coding tool opens or the game is over.
    let w = d.clone();
    std::thread::spawn(move || {
        let mut werkzeug_vorher = !w.umfeld.lock().unwrap().werkzeuge.is_empty();
        let kurz = w.e.leistung == "kurz";
        loop {
            for _ in 0..4 {
                std::thread::sleep(Duration::from_secs(5));
                if kurz && w.benutzt.lock().unwrap().elapsed() > KURZ_HALTEN {
                    w.entladen(Ruht::Kurz);
                }
            }
            let u = crate::system::umfeld(&w.e);
            *w.umfeld.lock().unwrap() = u.clone();
            let werkzeug = !u.werkzeuge.is_empty();
            let still = w.benutzt.lock().unwrap().elapsed();
            let geladen = w.geladen();
            // learning can wait, whatever is in the way cannot
            if u.im_weg.is_some() && crate::lernmodell::beenden() {
                pfade::melden("Lernmodell beendet, um Platz zu machen");
            }
            if geladen {
                if w.importiert_gerade() {
                    // reading in needs the model: leave it
                } else if let Some(grund) = &u.im_weg {
                    if still > Duration::from_secs(u.frist) {
                        w.entladen(Ruht::ImWeg(grund.clone()));
                    }
                } else if w.e.modell_halten_min > 0
                    && still > Duration::from_secs(60 * w.e.modell_halten_min as u64)
                    && !(w.e.halten_werkzeug && werkzeug)
                {
                    w.entladen(Ruht::Ruhe);
                }
            } else if u.im_weg.is_none() && !w.e.suchmodell.is_empty() && !kurz {
                let grund = w.ruht.lock().unwrap().clone();
                let wecken = match grund {
                    // the game is over: be ready again, as the user set it up
                    Some(Ruht::ImWeg(_)) => w.e.modell_laden == "start" || (w.e.modell_laden == "werkzeug" && werkzeug),
                    // a coding tool was just opened
                    Some(Ruht::Wartet(_)) | Some(Ruht::Ruhe) => w.e.modell_laden == "werkzeug" && werkzeug && !werkzeug_vorher,
                    // freed by hand, or it could not be loaded: only a request loads it
                    Some(Ruht::Hand) | Some(Ruht::Kurz) | None => false,
                };
                if wecken {
                    w.einbetter();
                    w.sortierer();
                }
            }
            werkzeug_vorher = werkzeug;
        }
    });
    // The MCP tools got English names after 0.6.6: carried over once, right at the start, before
    // an assistant asks again for what was already allowed. Tests with their own data folder
    // touch no real files unless they point both folders somewhere else.
    if std::env::var_os("NEUROGRAM_DATEN").is_none() || (std::env::var_os("NEUROGRAM_CLAUDE_ORDNER").is_some() && std::env::var_os("NEUROGRAM_HEIM").is_some()) {
        std::thread::spawn(|| {
            let fertig = pfade::daten().join("werkzeugnamen.txt");
            if fertig.exists() {
                return;
            }
            let mut fehler = crate::claude::namen_nachziehen();
            fehler.extend(crate::anbinden::namen_nachziehen(&crate::anbinden::Orte::echt()));
            for f in &fehler {
                pfade::melden(&format!("Werkzeugnamen: {f}"));
            }
            // what failed is tried again at the next start
            if fehler.is_empty() {
                let _ = std::fs::write(&fertig, "The MCP tools have English names now; permissions were carried over once.\n");
            }
        });
    }
    // Wiring: once set up and while the user wants Claude Code connected, look every two minutes whether our
    // hooks and tools are still entered there, and put them back if not. (A running Claude
    // app can write an older copy of its settings over them.) Never from a test folder,
    // unless the test also points Claude's folder somewhere else.
    if std::env::var_os("NEUROGRAM_DATEN").is_none() || std::env::var_os("NEUROGRAM_CLAUDE_ORDNER").is_some() {
        std::thread::spawn(move || {
            let mut letzter_fehler = String::new();
            std::thread::sleep(Duration::from_secs(45));
            loop {
                let e = Einstellungen::laden();
                // never before the first setup: until then nobody was asked
                if e.eingerichtet && e.claude {
                    match crate::claude::verbindung_pruefen() {
                        Ok(neu) if !neu.is_empty() => {
                            letzter_fehler.clear();
                            pfade::melden(&format!("Verbindung zu Claude Code wiederhergestellt: {}", neu.join(", ")));
                        }
                        Ok(_) => letzter_fehler.clear(),
                        Err(f) => {
                            // the same trouble is written down once, not every two minutes
                            let f = f.to_string();
                            if f != letzter_fehler {
                                pfade::melden(&format!("Verbindung zu Claude Code nicht wiederherstellbar: {f}"));
                                letzter_fehler = f;
                            }
                        }
                    }
                }
                std::thread::sleep(Duration::from_secs(120));
            }
        });
    }
    // Backup: one copy of the knowledge file per day, a few minutes after the start and then
    // whenever a new day has begun. The settings are read each time, so a new folder needs no restart.
    let w = d.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(300));
        loop {
            let e = Einstellungen::laden();
            if let Some(ordner) = e.sicherung_ordner.filter(|o| o.is_dir() && !crate::sichern::heute_da(o)) {
                match crate::sichern::sichern(&w.db, &ordner, e.sicherung_behalten as usize) {
                    Ok(datei) => pfade::melden(&format!("Sicherung geschrieben: {}", datei.display())),
                    Err(f) => pfade::melden(&format!("Sicherung fehlgeschlagen: {f}")),
                }
            }
            std::thread::sleep(Duration::from_secs(900));
        }
    });
    // Helper: learning from finished chats and overview cards, only while Claude is quiet.
    let w = d.clone();
    std::thread::spawn(move || {
        let mut mehr = false;
        loop {
            // what waits is done in one go; between two goes it only looks once a minute
            std::thread::sleep(Duration::from_secs(if mehr { 2 } else { 60 }));
            w.helfer_laeuft.store(true, Ordering::Relaxed);
            mehr = helfer::ein_schritt(&w, false);
            w.helfer_laeuft.store(false, Ordering::Relaxed);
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
                    (403, json!({"fehler": crate::client::ABGEWIESEN}))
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
                    schluss();
                }
            }
        }));
    }
    for f in faeden {
        let _ = f.join();
    }
    Ok(())
}
