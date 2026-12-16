//! Background service: keeps models and vectors in memory, answers on localhost only.
//!
//! Each Windows user runs their own service. It binds 127.0.0.1 on a free port and writes
//! port + a random key into the user's own data folder; requests without the key are
//! refused, so another user on the same machine cannot read this user's memory.
use std::io::Read;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::einlesen::{self, Rechner};
use crate::modell::Netz;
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
struct Fortschritt {
    text: String,
    fertig: usize,
    gesamt: usize,
    laeuft: bool,
}

struct Dienst {
    e: Einstellungen,
    db: PathBuf,
    lesen: Mutex<Connection>,
    index: RwLock<Arc<Index>>,
    einb: Netz,
    sort: Option<Netz>,
    import: Mutex<()>,
    fortschritt: Mutex<Fortschritt>,
    letzter_abgleich: Mutex<Option<String>>,
    start: Instant,
    beenden: AtomicBool,
}

impl Dienst {
    fn abgleichen(&self, alles_neu: bool) -> Result<(einlesen::Ergebnis, Vec<String>)> {
        let _sperre = self.import.lock().unwrap();
        let meldungen = Mutex::new(Vec::new());
        let melden = |t: &str, f: usize, g: usize| {
            meldungen.lock().unwrap().push(t.to_string());
            *self.fortschritt.lock().unwrap() = Fortschritt { text: t.into(), fertig: f, gesamt: g, laeuft: true };
        };
        let con = crate::db::oeffnen(&self.db)?;
        let r = Rechner { modelle: self.e.modelle(), gpu: self.einb.geraet == "Grafikkarte", abfrage: Some(&self.einb) };
        let erg = einlesen::importieren(&con, &self.e, &r, alles_neu, &melden);
        self.fortschritt.lock().unwrap().laeuft = false;
        let erg = erg?;
        if erg.neu > 0 || erg.entfernt > 0 || alles_neu {
            let neu = Index::laden(&con)?;
            *self.index.write().unwrap() = Arc::new(neu);
            pfade::melden(&format!("Abgleich: {erg:?}"));
        }
        *self.letzter_abgleich.lock().unwrap() = Some(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
        Ok((erg, meldungen.into_inner().unwrap()))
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
        Ok(json!({
            "version": VERSION,
            "laeuft_seit_s": self.start.elapsed().as_secs(),
            "geraet": self.einb.geraet,
            "nachsortierer": self.sort.as_ref().map(|s| s.geraet),
            "datenbank": self.db,
            "notizen": self.e.notizen,
            "quellen": quellen,
            "abschnitte_im_speicher": self.index.read().unwrap().anzahl(),
            "dinge": zahl("SELECT COUNT(*) FROM dinge"),
            "verbindungen": zahl("SELECT COUNT(*) FROM verbindungen"),
            "bauteile": zahl("SELECT COUNT(*) FROM bauteile"),
            "letzter_abgleich": *self.letzter_abgleich.lock().unwrap(),
            "letzter_import": letzter,
            "fortschritt": *self.fortschritt.lock().unwrap(),
            "einblenden_ab": self.e.einblenden_ab,
        }))
    }

    fn bearbeiten(self: &Arc<Self>, pfad: &str, d: &Value) -> Result<Value> {
        match pfad {
            "/status" => self.status(),
            "/suche" => {
                let t = Instant::now();
                let a = Anfrage {
                    frage: d["frage"].as_str().unwrap_or(""),
                    n: d["n"].as_u64().unwrap_or(5).clamp(1, 20) as usize,
                    mit_chats: d["chats"].as_bool().unwrap_or(false),
                    max_zeichen: d["max_zeichen"].as_u64().unwrap_or(600) as usize,
                    min_punkte: d["min_punkte"].as_f64(),
                };
                let idx = self.index.read().unwrap().clone();
                let con = self.lesen.lock().unwrap();
                let tr = suche::suchen(&con, &idx, &self.einb, self.sort.as_ref(), &a)?;
                Ok(json!({"text": suche::als_text(&tr), "treffer": tr, "ms": t.elapsed().as_millis() as u64}))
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
    let index = Index::laden(&con)?;
    let modelle = e.modelle();
    let einb = Netz::laden(&modelle.join("bge-m3"), e.grafikkarte, 1, 256)?;
    let sort = match Netz::laden(&modelle.join("bge-reranker-v2-m3"), e.grafikkarte, 32, 160) {
        Ok(s) => Some(s),
        Err(f) => {
            pfade::melden(&format!("Nachsortierer nicht geladen: {f}"));
            None
        }
    };
    pfade::melden(&format!("Dienst {VERSION}: {} Abschnitte, {} ({:?})", index.anzahl(), einb.geraet, t.elapsed()));
    let d = Arc::new(Dienst {
        e: e.clone(),
        db,
        lesen: Mutex::new(con),
        index: RwLock::new(Arc::new(index)),
        einb,
        sort,
        import: Mutex::new(()),
        fortschritt: Mutex::new(Fortschritt::default()),
        letzter_abgleich: Mutex::new(None),
        start: Instant::now(),
        beenden: AtomicBool::new(false),
    });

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

