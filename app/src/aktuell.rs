//! Updates from GitHub: asks for the newest release, and on Windows fetches its installer,
//! checks it against the checksum GitHub publishes and runs it.
//!
//! The request carries nothing but the program's name and version. It can be switched off
//! (setting `updates`), and nothing is installed without a click.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const NEUESTE: &str = "https://api.github.com/repos/2ndSky95/neurogram/releases/latest";
/// Only files of our own releases are ever fetched.
const DATEIEN: &str = "https://github.com/2ndSky95/neurogram/releases/download/";
pub const SEITE: &str = "https://github.com/2ndSky95/neurogram/releases/latest";

/// What the last look at GitHub found; the window shows it without asking again.
static STAND: Mutex<Option<Value>> = Mutex::new(None);

/// "v0.5.10" -> [0, 5, 10]; anything that is not a plain version counts as older than every version.
fn zahlen(version: &str) -> Vec<u64> {
    let v = version.trim().trim_start_matches(['v', 'V']);
    let teile: Vec<Option<u64>> = v.split('.').map(|t| t.parse().ok()).collect();
    if teile.is_empty() || teile.iter().any(Option::is_none) { Vec::new() } else { teile.into_iter().flatten().collect() }
}

pub fn neuer(dort: &str, hier: &str) -> bool {
    let (d, h) = (zahlen(dort), zahlen(hier));
    !d.is_empty() && d > h
}

/// Is this file of a release the program for this system?
fn passt(name: &str, system: &str, rechner: &str) -> bool {
    match system {
        "windows" => name.starts_with("Neurogram-Installer-") && name.ends_with(".exe"),
        "macos" => name.starts_with("Neurogram-macos-"),
        _ => name.starts_with(&format!("Neurogram-{system}-{rechner}.")),
    }
}

/// Reads GitHub's answer: the version, and on Windows the installer with its checksum.
fn auswerten(antwort: &Value, hier: &str) -> Value {
    let dort = antwort["tag_name"].as_str().unwrap_or("").trim_start_matches(['v', 'V']).to_string();
    let fuer_uns = antwort["assets"].as_array().into_iter().flatten().find(|a| passt(a["name"].as_str().unwrap_or(""), std::env::consts::OS, std::env::consts::ARCH));
    let datei = fuer_uns.filter(|_| cfg!(windows)).and_then(|a| {
        let url = a["browser_download_url"].as_str().filter(|u| u.starts_with(DATEIEN))?;
        let summe = a["digest"].as_str()?.strip_prefix("sha256:").filter(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()))?;
        Some(json!({"name": a["name"], "url": url, "sha256": summe.to_lowercase(), "groesse": a["size"]}))
    });
    json!({
        "hier": hier,
        "dort": dort,
        // the files for a system can follow later: until then there is nothing to offer here
        "neu": fuer_uns.is_some() && neuer(&dort, hier),
        "datei": datei,
        "zeit": chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
    })
}

/// Asks GitHub for the newest release.
pub fn suchen(hier: &str) -> Result<Value> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).build().into();
    let text = agent
        .get(NEUESTE)
        .header("User-Agent", &format!("Neurogram/{hier}"))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| anyhow!("GitHub ist nicht erreichbar: {e}"))?
        .into_body()
        .read_to_string()?;
    let stand = auswerten(&serde_json::from_str(&text)?, hier);
    *STAND.lock().unwrap() = Some(stand.clone());
    Ok(stand)
}

pub fn stand() -> Option<Value> {
    STAND.lock().unwrap().clone()
}

fn summe(datei: &Path) -> Result<String> {
    let mut f = std::fs::File::open(datei)?;
    let mut h = Sha256::new();
    let mut puffer = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut puffer)?;
        if n == 0 {
            break;
        }
        h.update(&puffer[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// A file is only run if it is exactly the one GitHub lists for the release.
fn pruefen(datei: &Path, soll: &str) -> Result<()> {
    if summe(datei)? != soll.to_lowercase() {
        let _ = std::fs::remove_file(datei);
        bail!("Die Prüfsumme stimmt nicht. Das Update wurde nicht installiert.");
    }
    Ok(())
}

/// Fetches the installer of the release found by `suchen` and checks it.
pub fn laden(melden: &dyn Fn(u64, u64)) -> Result<PathBuf> {
    let st = stand().ok_or_else(|| anyhow!("Zuerst nach Updates suchen."))?;
    let d = &st["datei"];
    let (Some(url), Some(soll), Some(name)) = (d["url"].as_str(), d["sha256"].as_str(), d["name"].as_str()) else { bail!("Für dieses System gibt es kein Update zum Installieren.") };
    if st["neu"] != true || !url.starts_with(DATEIEN) || name.contains(['/', '\\']) {
        bail!("Für dieses System gibt es kein Update zum Installieren.");
    }
    let ordner = std::env::temp_dir().join("neurogram-update");
    std::fs::create_dir_all(&ordner)?;
    let ziel = ordner.join(name);
    if ziel.is_file() && summe(&ziel).is_ok_and(|s| s == soll) {
        return Ok(ziel); // fetched before and still whole
    }
    let gesamt = d["groesse"].as_u64().unwrap_or(0);
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(1800))).build().into();
    let mut quelle = agent.get(url).header("User-Agent", "Neurogram").call().map_err(|e| anyhow!("GitHub ist nicht erreichbar: {e}"))?.into_body().into_reader();
    let teil = ordner.join(format!("{name}.teil"));
    let mut aus = std::fs::File::create(&teil)?;
    let (mut puffer, mut da, mut gemeldet) = (vec![0u8; 1 << 16], 0u64, 0u64);
    loop {
        let n = quelle.read(&mut puffer)?;
        if n == 0 {
            break;
        }
        aus.write_all(&puffer[..n])?;
        da += n as u64;
        if da - gemeldet >= 512 * 1024 {
            gemeldet = da;
            melden(da, gesamt);
        }
    }
    drop(aus);
    pruefen(&teil, soll)?;
    std::fs::rename(&teil, &ziel)?;
    Ok(ziel)
}

/// Windows: a small script stops Neurogram, runs the installer without questions and starts
/// the program again. It runs on its own, because this program has to end for the update.
#[cfg(windows)]
pub fn installieren(installer: &Path) -> Result<()> {
    use std::os::windows::process::CommandExt;
    let hier = std::env::current_exe()?;
    let ngr = hier.with_file_name("ngr.exe");
    let skript = installer.with_file_name("update.cmd");
    // UTF-8, so a user name with umlauts in the path survives
    let text = format!(
        "@echo off\r\nchcp 65001 >nul\r\n\"{}\" beenden --update\r\ntimeout /t 4 /nobreak >nul\r\nstart \"\" /wait \"{}\" /S\r\nstart \"\" \"{}\"\r\ndel \"%~f0\"\r\n",
        ngr.display(),
        installer.display(),
        hier.display()
    );
    std::fs::write(&skript, text)?;
    const OHNE_FENSTER: u32 = 0x0800_0000;
    const EIGENE_GRUPPE: u32 = 0x0000_0200;
    std::process::Command::new("cmd").arg("/c").arg(&skript).creation_flags(OHNE_FENSTER | EIGENE_GRUPPE).spawn()?;
    Ok(())
}

#[cfg(not(windows))]
pub fn installieren(_: &Path) -> Result<()> {
    bail!("Für dieses System gibt es kein Update zum Installieren.")
}

/// Opens the release page in the browser.
pub fn seite_oeffnen() {
    let programm = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
    let _ = std::process::Command::new(programm).arg(SEITE).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versionen() {
        assert!(neuer("v0.5.10", "0.5.9"));
        assert!(neuer("1.0.0", "0.99.99"));
        assert!(!neuer("0.5.0", "0.5.0"));
        assert!(!neuer("0.4.9", "0.5.0"));
        assert!(!neuer("kaputt", "0.5.0"));
        assert!(!neuer("", "0.5.0"));
    }

    #[test]
    fn antwort_lesen() {
        let summe = "a".repeat(64);
        let antwort = json!({"tag_name": "v9.0.0", "assets": [
            {"name": "ngr-linux-x86_64.tar.gz", "browser_download_url": format!("{DATEIEN}v9.0.0/ngr-linux-x86_64.tar.gz"), "digest": format!("sha256:{summe}"), "size": 5},
            {"name": "Neurogram-Installer-9.0.0.exe", "browser_download_url": format!("{DATEIEN}v9.0.0/Neurogram-Installer-9.0.0.exe"), "digest": format!("sha256:{summe}"), "size": 7},
            {"name": "Neurogram-linux-x86_64.deb"}, {"name": "Neurogram-linux-aarch64.deb"}, {"name": "Neurogram-macos-arm64.dmg"},
        ]});
        let s = auswerten(&antwort, "0.5.0");
        assert_eq!(s["neu"], true);
        assert_eq!(s["dort"], "9.0.0");
        if cfg!(windows) {
            assert_eq!(s["datei"]["name"], "Neurogram-Installer-9.0.0.exe");
            assert_eq!(s["datei"]["sha256"], summe);
        } else {
            assert!(s["datei"].is_null());
        }
        // a file from somewhere else or without a checksum is never offered
        let fremd = json!({"tag_name": "v9.0.0", "assets": [{"name": "Neurogram-Installer-9.0.0.exe", "browser_download_url": "https://example.com/x.exe", "digest": format!("sha256:{summe}")}]});
        assert!(auswerten(&fremd, "0.5.0")["datei"].is_null());
        let ohne = json!({"tag_name": "v9.0.0", "assets": [{"name": "Neurogram-Installer-9.0.0.exe", "browser_download_url": format!("{DATEIEN}v9.0.0/Neurogram-Installer-9.0.0.exe")}]});
        assert!(auswerten(&ohne, "0.5.0")["datei"].is_null());
        assert_eq!(auswerten(&antwort, "9.0.0")["neu"], false);
        // a version without a file for this system is not offered yet
        let noch_nicht = json!({"tag_name": "v9.0.0", "assets": [{"name": "Neurogram-Server-Setup.exe"}, {"name": "ngr-linux-x86_64.tar.gz"}, {"name": "ngr-macos-arm64.tar.gz"}]});
        assert_eq!(auswerten(&noch_nicht, "0.5.0")["neu"], false);
    }

    #[test]
    fn datei_fuers_system() {
        let hat = |n: &str| [("windows", "x86_64"), ("linux", "x86_64"), ("linux", "aarch64"), ("macos", "aarch64")].map(|(s, r)| passt(n, s, r));
        assert_eq!(hat("Neurogram-Installer-9.0.0.exe"), [true, false, false, false]);
        assert_eq!(hat("Neurogram-linux-x86_64.rpm"), [false, true, false, false]);
        assert_eq!(hat("Neurogram-linux-aarch64.deb"), [false, false, true, false]);
        assert_eq!(hat("Neurogram-macos-arm64.dmg"), [false, false, false, true]);
        assert_eq!(hat("Neurogram-Server-Setup.exe"), [false; 4]);
    }

    #[test]
    fn pruefsumme() {
        let p = std::env::temp_dir().join(format!("ng-update-test-{}", std::process::id()));
        std::fs::write(&p, b"abc").unwrap();
        // SHA-256 of "abc"
        pruefen(&p, "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD").unwrap();
        assert!(p.is_file());
        assert!(pruefen(&p, &"0".repeat(64)).is_err());
        assert!(!p.exists(), "a file that fails the check is removed");
    }
}
