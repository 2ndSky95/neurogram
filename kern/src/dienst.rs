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
    import: Mutex<()>,
    fortschritt: Mutex<Fortschritt>,
    pub helfer_text: Mutex<String>,
    letzter_abgleich: Mutex<Option<String>>,
    letzter_fehler: Mutex<Option<String>>,
    start: Instant,
    beenden: AtomicBool,
}

impl Dienst {
    fn modell_ordner(&self) -> Option<PathBuf> {
        (!self.e.suchmodell.is_empty()).then(|| self.e.modelle().join(&self.e.suchmodell))
    }

    /// The search model, loaded on first use.
    pub fn einbetter(&self) -> Option<Arc<Einbetter>> {
        let ordner = self.modell_ordner()?;
        let mut g = self.einb.lock().unwrap();
        if g.is_none() {
            match Einbetter::laden(&ordner, self.e.grafikkarte) {
                Ok(e) => *g = Some(Arc::new(e)),
                Err(f) => pfade::melden(&format!("Suchmodell {} nicht geladen: {f}", self.e.suchmodell)),
            }
        }
        g.clone()
    }

    fn sortierer(&self) -> Option<Arc<Netz>> {
        if !self.e.nachsortieren || self.e.suchmodell.is_empty() {
            return None;
        }
        let mut g = self.sort.lock().unwrap();
        if g.is_none() {
            match Netz::laden(&self.e.modelle().join("bge-reranker-v2-m3"), self.e.grafikkarte, 32, 160) {
                Ok(s) => *g = Some(Arc::new(s)),
                Err(f) => pfade::melden(&format!("Nachsortierer nicht geladen: {f}")),
            }
        }
        g.clone()
    }

    fn index_neu(&self, con: &Connection) -> Result<()> {
        let id = (!self.e.suchmodell.is_empty()).then(|| pfade::modell_id(&self.e.suchmodell));
        *self.index.write().unwrap() = Arc::new(Index::laden(con, id.as_deref())?);
        Ok(())
    }

    fn rechner(&self) -> (Option<Arc<Einbetter>>, PathBuf, String, bool) {
        let e = self.einbetter();
        let gpu = e.as_ref().is_some_and(|x| x.geraet() == "Grafikkarte");
        (e, self.e.modelle(), self.e.suchmodell.clone(), gpu)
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
            let (einb, modelle, modell, gpu) = self.rechner();
            let r = Rechner { modelle, modell, gpu, abfrage: einb.as_deref() };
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
        let (einb, modelle, modell, gpu) = self.rechner();
        let r = Rechner { modelle, modell, gpu, abfrage: einb.as_deref() };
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
            "gelernt_neu": zahl("SELECT COUNT(*) FROM gelernt WHERE zurueck=0 AND art IN ('neu','geaendert') AND zeit > date('now','-7 day')"),
            "letzter_abgleich": *self.letzter_abgleich.lock().unwrap(),
            "letzter_fehler": *self.letzter_fehler.lock().unwrap(),
            "letzter_import": letzter,
            "fortschritt": *self.fortschritt.lock().unwrap(),
            "helfer": *self.helfer_text.lock().unwrap(),
            "einblenden_ab": self.e.einblenden_ab,
        }))
    }

    fn bearbeiten(self: &Arc<Self>, pfad: &str, d: &Value) -> Result<Value> {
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
                let a = Anfrage {
                    frage: d["frage"].as_str().unwrap_or(""),
                    n: d["n"].as_u64().unwrap_or(5).clamp(1, 20) as usize,
                    mit_chats: d["chats"].as_bool().unwrap_or(false),
                    max_zeichen: d["max_zeichen"].as_u64().unwrap_or(600) as usize,
                    min_punkte: d["min_punkte"].as_f64(),
                    rang: self.e.rang_nutzung,
                };
                let idx = self.index.read().unwrap().clone();
                let einb = self.einbetter();
                let sort = self.sortierer();
                let con = self.lesen.lock().unwrap();
                let tr = suche::suchen(&con, &idx, einb.as_deref(), sort.as_deref(), &a)?;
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
                Ok(json!({"text": suche::als_text(&tr), "treffer": tr, "ms": t.elapsed().as_millis() as u64}))
            }
            "/merken" => {
                *self.claude_zuletzt.lock().unwrap() = Instant::now();
                let text = s("text");
                if text.trim().is_empty() {
                    return Err(anyhow!("text fehlt"));
                }
                if d["kern"].as_bool().unwrap_or(false) {
                    let con = crate::db::oeffnen(&self.db)?;
                    let j = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
                    con.execute("INSERT INTO kern(text, nr, angelegt) VALUES (?1, (SELECT coalesce(max(nr),0)+1 FROM kern), ?2)", rusqlite::params![text.trim(), j])?;
                    return Ok(json!({"kern": true}));
                }
                let titel = s("titel");
                let titel = if titel.trim().is_empty() { text.chars().take(60).collect() } else { titel };
                let (p, neu) = self.schreiben(|con| einlesen::merken(con, &titel, &text, &s("bereich"), &s("herkunft")))?;
                Ok(json!({"pfad": p, "neu": neu}))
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
    let e = Einstellungen::laden();
    let db = e.datenbank();
    let t = Instant::now();
    // Only one service per user: if one answers, leave.
    if anfrage("/status", &json!({}), Duration::from_secs(2)).is_ok() {
        return Err(anyhow!("Dienst läuft schon"));
    }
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
    pfade::melden(&format!("Dienst {VERSION}: {} Abschnitte, {} {geraet} ({:?})", d.index.read().unwrap().anzahl(), e.suchmodell, t.elapsed()));

    let server = tiny_http::Server::http(("127.0.0.1", e.port()))
        .or_else(|_| tiny_http::Server::http(("127.0.0.1", 0)))
        .map_err(|f| anyhow!("{f}"))?;
    let port = server.server_addr().to_ip().map(|a| a.port()).unwrap_or(0);
    let schluessel = schluessel_neu();
    std::fs::write(adresse_datei(), json!({"port": port, "schluessel": schluessel, "pid": std::process::id()}).to_string())?;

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
