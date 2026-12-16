//! Talking to this user's background service (used by hook, tools and the window).
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use crate::pfade;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn adresse_datei() -> PathBuf {
    pfade::daten().join("dienst.json")
}


fn adresse() -> Result<(u16, String)> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(adresse_datei())?)?;
    Ok((v["port"].as_u64().unwrap_or(0) as u16, v["schluessel"].as_str().unwrap_or("").to_string()))
}

/// One request to this user's service.
pub fn anfrage(pfad: &str, daten: &Value, zeit: Duration) -> Result<Value> {
    let (port, schluessel) = adresse()?;
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(zeit))
        .http_status_as_error(false)
        .build()
        .into();
    let mut r = agent
        .post(&format!("http://127.0.0.1:{port}{pfad}"))
        .header("X-Neurogram", &schluessel)
        .send(daten.to_string())?;
    let v: Value = serde_json::from_str(&r.body_mut().read_to_string()?)?;
    if let Some(f) = v["fehler"].as_str() {
        return Err(anyhow!("{f}"));
    }
    Ok(v)
}

pub fn laeuft() -> bool {
    anfrage("/status", &json!({}), Duration::from_secs(2)).is_ok()
}

/// Starts the service in the background (no window) without waiting.
pub fn anstossen() {
    let sperre = pfade::daten().join(".start");
    if std::fs::metadata(&sperre)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|a| a < Duration::from_secs(180))
    {
        return;
    }
    let _ = std::fs::create_dir_all(pfade::daten());
    let _ = std::fs::write(&sperre, "");
    let exe = pfade::programm().join(if cfg!(windows) { "ngr.exe" } else { "ngr" });
    let mut c = std::process::Command::new(exe);
    c.arg("dienst").stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000 | 0x0000_0200); // CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP
    }
    let _ = c.spawn();
}

/// Starts the service if needed and waits until it answers.
pub fn sicher_starten(warten: Duration) -> bool {
    if laeuft() {
        return true;
    }
    anstossen();
    let t = Instant::now();
    while t.elapsed() < warten {
        std::thread::sleep(Duration::from_millis(500));
        if laeuft() {
            return true;
        }
    }
    false
}
