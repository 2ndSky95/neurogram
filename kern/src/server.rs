//! Shared knowledge for a team: the same service, reachable over the network with access
//! tokens. Runs wherever `ngr` runs: as a plain program or in Docker.
//!
//! The server side (`starten`, `lauschen`, the tokens) and the client side (`fragen`: how a
//! user's own service asks the team's server) both live here.
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::dienst::Dienst;
use crate::pfade::{self, Einstellungen, Geteilt};

pub const PORT: u16 = 47800;
const ROLLEN: [&str; 3] = ["lesen", "schreiben", "verwalten"];

// --- access tokens ---------------------------------------------------------------------

/// One access: who, what they may do, and the fingerprint of their token (never the token).
#[derive(Serialize, Deserialize, Clone)]
pub struct Zugang {
    pub name: String,
    pub rolle: String,
    hash: String,
    pub angelegt: String,
}

fn datei() -> PathBuf {
    pfade::daten().join("zugang.json")
}

pub fn liste() -> Vec<Zugang> {
    std::fs::read_to_string(datei()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn speichern(l: &[Zugang]) -> Result<()> {
    std::fs::create_dir_all(pfade::daten())?;
    std::fs::write(datei(), serde_json::to_string_pretty(l)?)?;
    Ok(())
}

fn fingerabdruck(token: &str) -> String {
    Sha256::digest(token.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

fn stufe(rolle: &str) -> u8 {
    ROLLEN.iter().position(|r| *r == rolle).map(|i| i as u8 + 1).unwrap_or(0)
}

/// Creates an access and returns its token. The token is shown once and not stored.
pub fn neu(name: &str, rolle: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() || stufe(rolle) == 0 {
        bail!("Bitte Name und Rolle angeben. Rollen: lesen, schreiben, verwalten.");
    }
    let mut l = liste();
    if l.iter().any(|z| z.name.eq_ignore_ascii_case(name)) {
        bail!("Den Zugang „{name}“ gibt es schon.");
    }
    let mut roh = [0u8; 32];
    getrandom::fill(&mut roh).map_err(|e| anyhow!("kein Zufall vom System: {e}"))?;
    let token = format!("ng_{}", roh.iter().map(|b| format!("{b:02x}")).collect::<String>());
    l.push(Zugang { name: name.into(), rolle: rolle.into(), hash: fingerabdruck(&token), angelegt: chrono::Local::now().format("%Y-%m-%d").to_string() });
    speichern(&l)?;
    Ok(token)
}

pub fn weg(name: &str) -> Result<bool> {
    let mut l = liste();
    let vorher = l.len();
    l.retain(|z| !z.name.eq_ignore_ascii_case(name.trim()));
    speichern(&l)?;
    Ok(l.len() < vorher)
}

fn wer(token: &str) -> Option<Zugang> {
    let h = fingerabdruck(token);
    liste().into_iter().find(|z| z.hash == h)
}

/// Smallest role a request needs; None = not reachable over the network at all.
fn braucht(pfad: &str, d: &Value) -> Option<u8> {
    match pfad {
        "/status" | "/suche" | "/lesen" | "/bauteil" | "/verbindungen" | "/kern" => Some(1),
        "/merken" if d["kern"].as_bool() == Some(true) => Some(3),
        "/merken" | "/aendern" | "/loeschen" | "/ablegen" => Some(2),
        "/import" | "/zuruecknehmen" => Some(3),
        _ => None,
    }
}

// --- the server ------------------------------------------------------------------------

/// Where the server listens and what it calls itself.
pub struct Offen {
    pub adresse: String,
    pub port: u16,
    pub name: String,
}

fn antworten(anf: tiny_http::Request, code: u16, v: Value) {
    let h = tiny_http::Header::from_bytes("Content-Type", "application/json; charset=utf-8").unwrap();
    let _ = anf.respond(tiny_http::Response::from_string(v.to_string()).with_header(h).with_status_code(code));
}

/// Answers requests from the network. Every request needs a token; what it may do depends on
/// the role. Runs in its own threads next to the local listener.
pub fn lauschen(d: Arc<Dienst>, o: &Offen) -> Result<()> {
    let server = Arc::new(tiny_http::Server::http((o.adresse.as_str(), o.port)).map_err(|f| anyhow!("Port {} ist nicht frei: {f}", o.port))?);
    for _ in 0..4 {
        let (s, d, name) = (server.clone(), d.clone(), o.name.clone());
        std::thread::spawn(move || {
            for mut anf in s.incoming_requests() {
                let pfad = anf.url().split('?').next().unwrap_or("").to_string();
                if pfad == "/gesund" {
                    antworten(anf, 200, json!({"ok": true}));
                    continue;
                }
                let token = anf
                    .headers()
                    .iter()
                    .find(|h| h.field.equiv("Authorization"))
                    .and_then(|h| h.value.as_str().strip_prefix("Bearer "))
                    .map(|t| t.trim().to_string())
                    .unwrap_or_default();
                let Some(z) = wer(&token) else {
                    std::thread::sleep(Duration::from_millis(400)); // slows guessing down
                    antworten(anf, 401, json!({"fehler": "Zugangsschlüssel fehlt oder ist unbekannt."}));
                    continue;
                };
                let mut koerper = String::new();
                // whole notes from a device may be larger than a question
                let _ = anf.as_reader().take(if pfad == "/ablegen" { 8 << 20 } else { 1 << 20 }).read_to_string(&mut koerper);
                let mut daten: Value = serde_json::from_str(&koerper).unwrap_or(json!({}));
                let (code, antwort) = match braucht(&pfad, &daten) {
                    None => (404, json!({"fehler": "Das geht nur am Server selbst."})),
                    Some(n) if stufe(&z.rolle) < n => (403, json!({"fehler": format!("Dafür reicht die Rolle „{}“ nicht.", z.rolle)})),
                    Some(_) => {
                        // nothing a caller sends decides who wrote it, and no caller steers the server's own values
                        if let Some(m) = daten.as_object_mut() {
                            for k in ["sitzung", "fein", "geteilt"] {
                                m.remove(k);
                            }
                            m.insert("herkunft".into(), z.name.clone().into());
                        }
                        match d.bearbeiten(&pfad, &daten) {
                            Ok(v) if pfad == "/status" => {
                                // only what a member needs to see, no paths of the server
                                let notizen: i64 = v["quellen"].as_object().map(|q| q.values().filter_map(Value::as_i64).sum()).unwrap_or(0);
                                (200, json!({"name": name, "version": v["version"], "notizen": notizen, "abschnitte": v["abschnitte"], "suchmodell": v["suchmodell_name"], "rolle": z.rolle, "zugang": z.name}))
                            }
                            Ok(v) => (200, v),
                            Err(f) => (500, json!({"fehler": f.to_string()})),
                        }
                    }
                };
                antworten(anf, code, antwort);
            }
        });
    }
    Ok(())
}

/// `ngr server`: prepares a fresh data folder, makes sure there is a first access and a
/// search model, then runs the service with the network listener. Blocks.
pub fn starten(o: Offen) -> Result<()> {
    // SAFETY: set before any other thread exists.
    unsafe { std::env::set_var("NEUROGRAM_LAUT", "1") };
    if !pfade::einstellungen_datei().is_file() {
        // a server reads no folders of its own: its knowledge file is the original
        let modell = std::env::var("NEUROGRAM_MODELL").unwrap_or_else(|_| "multilingual-e5-small".into());
        let e: Einstellungen = serde_json::from_value(json!({
            "wissen_ort": "datenbank", "verlaeufe": false, "claude": false, "autostart": false, "grafikkarte": false,
            "eingerichtet": true, "nachsortieren": false, "suchmodell": modell,
            // nobody opens a coding tool on a server: its model stays ready
            "modell_laden": "start", "modell_halten_min": 0, "modelle": pfade::daten().join("modelle"),
        }))?;
        e.speichern()?;
        pfade::melden("Neuer Server: Einstellungen angelegt (einstellungen.json im Datenordner).");
    }
    if liste().is_empty() {
        let t = neu("verwaltung", "verwalten")?;
        // shown once, on the console only (not in the log file)
        println!("\nErster Zugang „verwaltung“ (Rolle verwalten). Der Schlüssel wird nur jetzt gezeigt:\n\n    {t}\n\nWeitere Zugänge: ngr zugang neu <name> lesen|schreiben|verwalten\n");
    }
    let e = Einstellungen::laden();
    if !e.suchmodell.is_empty() && e.suchmodell != pfade::FERN {
        match crate::katalog::holen(&e.suchmodell, false, &e.modelle(), &|text| pfade::melden(text)) {
            Ok(true) => pfade::melden(&format!("Suchmodell {} geladen.", e.suchmodell)),
            Ok(false) => {}
            Err(f) => pfade::melden(&format!("Suchmodell {} nicht geladen ({f}). Der Server sucht bis dahin nur nach Wörtern.", e.suchmodell)),
        }
    }
    pfade::melden(&format!("Server „{}“ hört auf {}:{}", o.name, o.adresse, o.port));
    crate::dienst::starten_mit(Some(o))
}

// --- the client side: a user's service asks the team's server ----------------------------

/// One request to the team's server, with this user's token.
pub fn fragen(s: &Geteilt, pfad: &str, daten: &Value, zeit: Duration) -> Result<Value> {
    let adresse = s.adresse.trim().trim_end_matches('/');
    if !(adresse.starts_with("http://") || adresse.starts_with("https://")) {
        bail!("Die Server-Adresse muss mit http:// oder https:// beginnen.");
    }
    let token = pfade::entschuetzen(&s.schluessel).ok_or_else(|| anyhow!("Der Zugangsschlüssel für den Server fehlt. Bitte in den Einstellungen neu eintragen."))?;
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(zeit)).http_status_as_error(false).build().into();
    let mut r = agent
        .post(&format!("{adresse}{pfad}"))
        .header("Authorization", &format!("Bearer {token}"))
        .header("Content-Type", "application/json")
        .send(daten.to_string())
        .map_err(|f| anyhow!("Der Server ist nicht erreichbar ({f})."))?;
    let code = r.status().as_u16();
    let text = r.body_mut().read_to_string().unwrap_or_default();
    let v: Value = serde_json::from_str(&text).unwrap_or(json!({}));
    if let Some(f) = v["fehler"].as_str() {
        bail!("Server: {f}");
    }
    if code != 200 {
        bail!("Der Server antwortet mit Fehler {code}. Stimmt die Adresse?");
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rollen_und_wege() {
        assert_eq!(braucht("/suche", &json!({})), Some(1));
        assert_eq!(braucht("/merken", &json!({})), Some(2));
        assert_eq!(braucht("/merken", &json!({"kern": true})), Some(3));
        assert_eq!(braucht("/import", &json!({})), Some(3));
        assert_eq!(braucht("/ablegen", &json!({})), Some(2));
        assert_eq!(braucht("/hochladen", &json!({})), None);
        // never over the network
        for p in ["/beenden", "/sichern", "/ausgeben", "/anbieter_pruefen", "/fein", "/helfer", "/lernkosten", "/umstieg", "/server_pruefen", "/sitzung"] {
            assert_eq!(braucht(p, &json!({})), None, "{p}");
        }
        assert!(stufe("lesen") < stufe("schreiben") && stufe("schreiben") < stufe("verwalten"));
        assert_eq!(stufe("chef"), 0);
        assert_eq!(fingerabdruck("a").len(), 64);
    }
}
