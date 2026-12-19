//! A search model behind an OpenAI-compatible address (`POST <address>/embeddings`): another
//! program on this machine (Ollama, LM Studio) or a provider (NVIDIA, Mistral, OpenAI, ...).
//!
//! With a provider every stored text leaves the machine once to be turned into numbers, and
//! every question too. The window says so before the user switches.
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};

use crate::modell::normieren;
use crate::pfade::{self, Anbieter};

/// Texts per request: small enough for every provider's limits.
const STAPEL: usize = 32;

pub struct Fern {
    adresse: String,
    modell: String,
    schluessel: Option<String>,
    eingabe_typ: bool,
    dim: u32,
    agent: ureq::Agent,
}

fn agent(sekunden: u64) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(sekunden))).http_status_as_error(false).build().into()
}

/// What the provider said went wrong, short enough for a message in the window.
fn fehlertext(status: u16, koerper: &str) -> String {
    let v: Value = serde_json::from_str(koerper).unwrap_or(Value::Null);
    let t = v["error"]["message"].as_str().or(v["error"].as_str()).or(v["detail"].as_str()).or(v["message"].as_str()).unwrap_or(koerper);
    let t: String = t.chars().take(200).collect();
    match status {
        401 | 403 => format!("Der Zugangsschlüssel wurde abgelehnt ({status}). {t}"),
        404 => format!("Adresse oder Modell nicht gefunden (404). {t}"),
        429 => format!("Zu viele Anfragen oder Guthaben aufgebraucht (429). {t}"),
        _ => format!("Antwort {status}: {t}"),
    }
}

impl Fern {
    pub fn neu(a: &Anbieter) -> Result<Self> {
        let adresse = a.adresse.trim().trim_end_matches('/').to_string();
        if !(adresse.starts_with("http://") || adresse.starts_with("https://")) {
            bail!("Die Adresse muss mit http:// oder https:// beginnen.");
        }
        if a.modell.trim().is_empty() {
            bail!("Kein Modell eingetragen.");
        }
        let schluessel = if a.schluessel.is_empty() {
            None
        } else {
            Some(pfade::entschuetzen(&a.schluessel).ok_or_else(|| anyhow!("Der gespeicherte Zugangsschlüssel lässt sich nicht lesen. Bitte neu eintragen."))?)
        };
        Ok(Self { adresse, modell: a.modell.trim().to_string(), schluessel, eingabe_typ: a.eingabe_typ, dim: a.dim, agent: agent(120) })
    }

    fn senden(&self, pfad: &str, daten: Option<&Value>) -> Result<Value> {
        let url = format!("{}{pfad}", self.adresse);
        let mut warte = 2;
        for versuch in 0..4 {
            let antwort = match daten {
                Some(d) => {
                    let mut r = self.agent.post(&url).header("Content-Type", "application/json");
                    if let Some(k) = &self.schluessel {
                        r = r.header("Authorization", &format!("Bearer {k}"));
                    }
                    r.send(d.to_string())
                }
                None => {
                    let mut r = self.agent.get(&url);
                    if let Some(k) = &self.schluessel {
                        r = r.header("Authorization", &format!("Bearer {k}"));
                    }
                    r.call()
                }
            };
            let mut r = match antwort {
                Ok(r) => r,
                Err(e) if versuch < 3 && matches!(e, ureq::Error::Timeout(_) | ureq::Error::Io(_)) => {
                    std::thread::sleep(Duration::from_secs(warte));
                    warte *= 2;
                    continue;
                }
                Err(e) => bail!("{} ist nicht erreichbar: {e}", self.adresse),
            };
            let status = r.status().as_u16();
            let text = r.body_mut().read_to_string().unwrap_or_default();
            if status == 429 || status >= 500 {
                if versuch < 3 {
                    std::thread::sleep(Duration::from_secs(warte));
                    warte *= 2;
                    continue;
                }
                bail!(fehlertext(status, &text));
            }
            if status >= 400 {
                bail!(fehlertext(status, &text));
            }
            return serde_json::from_str(&text).map_err(|_| anyhow!("Die Antwort ist kein JSON. Ist die Adresse eine OpenAI-kompatible Schnittstelle (endet meist auf /v1)?"));
        }
        bail!("keine Antwort")
    }

    /// One normalised vector per text. `frage`: the text is a question, not a stored text
    /// (some providers want to know).
    pub fn einbetten(&self, texte: &[String], frage: bool) -> Result<Vec<Vec<f32>>> {
        let mut alle = Vec::with_capacity(texte.len());
        for teil in texte.chunks(STAPEL) {
            let mut d = json!({"model": self.modell, "input": teil, "encoding_format": "float"});
            if self.eingabe_typ {
                d["input_type"] = if frage { "query" } else { "passage" }.into();
                d["truncate"] = "END".into();
            }
            if self.dim > 0 {
                d["dimensions"] = self.dim.into();
            }
            let v = self.senden("/embeddings", Some(&d))?;
            let liste = v["data"].as_array().ok_or_else(|| anyhow!("Die Antwort enthält keine Vektoren."))?;
            if liste.len() != teil.len() {
                bail!("Die Schnittstelle gab {} Vektoren für {} Texte zurück.", liste.len(), teil.len());
            }
            let mut sortiert: Vec<(usize, Vec<f32>)> = liste
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let mut vek: Vec<f32> = x["embedding"].as_array().map(|a| a.iter().map(|z| z.as_f64().unwrap_or(0.0) as f32).collect()).unwrap_or_default();
                    normieren(&mut vek);
                    (x["index"].as_u64().map(|n| n as usize).unwrap_or(i), vek)
                })
                .collect();
            sortiert.sort_by_key(|x| x.0);
            if sortiert.iter().any(|x| x.1.is_empty()) {
                bail!("Die Schnittstelle gab einen leeren Vektor zurück.");
            }
            alle.extend(sortiert.into_iter().map(|x| x.1));
        }
        Ok(alle)
    }

    /// Model names the address offers (for the list in the window). Many, but not all, answer.
    pub fn modelle(&self) -> Result<Vec<String>> {
        let v = self.senden("/models", None)?;
        let mut n: Vec<String> = v["data"].as_array().map(|a| a.iter().filter_map(|m| m["id"].as_str().map(str::to_string)).collect()).unwrap_or_default();
        n.sort();
        Ok(n)
    }
}

/// Tries one question and one text; returns (numbers per vector, milliseconds).
pub fn pruefen(a: &Anbieter) -> Result<(usize, u64)> {
    let f = Fern::neu(a)?;
    let t = std::time::Instant::now();
    let q = f.einbetten(&["Wie läuft die Sicherung?".to_string()], true)?;
    let ms = t.elapsed().as_millis() as u64;
    let d = f.einbetten(&["Die Sicherung läuft jede Nacht.".to_string()], false)?;
    if q[0].len() != d[0].len() {
        bail!("Frage und Text bekommen Vektoren verschiedener Länge.");
    }
    Ok((q[0].len(), ms))
}
