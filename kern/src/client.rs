//! Talking to this user's background service (used by hook, tools and the window).
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use crate::{paket, pfade};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn adresse_datei() -> PathBuf {
    pfade::daten().join("dienst.json")
}


fn adresse() -> Result<(u16, String)> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(adresse_datei())?)?;
    Ok((v["port"].as_u64().unwrap_or(0) as u16, v["schluessel"].as_str().unwrap_or("").to_string()))
}

/// The service's answer to a wrong key.
pub const ABGEWIESEN: &str = "nicht erlaubt";

/// One request to this user's service.
pub fn anfrage(pfad: &str, daten: &Value, zeit: Duration) -> Result<Value> {
    mit_heilung(|| senden(adresse()?, pfad, daten, zeit), |f| veraltet(f) && paket::verdeckung_loesen())
}

fn ist_abgewiesen(f: &anyhow::Error) -> bool {
    f.to_string() == ABGEWIESEN
}

/// Does this failure say that dienst.json is out of date? The key was refused, or a private copy
/// (see `paket`) names a port where nobody listens any more. A service that is only slow, or that
/// answered with an error of its own, is no reason to touch the file.
fn veraltet(f: &anyhow::Error) -> bool {
    if ist_abgewiesen(f) {
        return true;
    }
    f.downcast_ref::<ureq::Error>().is_some()
        && paket::verdeckt()
        && adresse().is_ok_and(|(port, _)| std::net::TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(3)).is_err())
}

/// If an old copy was hiding the real file and could be taken away, the request is sent once
/// more. It was refused or never arrived, so nothing runs twice.
fn mit_heilung(senden: impl Fn() -> Result<Value>, heilen: impl Fn(&anyhow::Error) -> bool) -> Result<Value> {
    match senden() {
        Err(f) if heilen(&f) => senden(),
        r => r,
    }
}

fn senden((port, schluessel): (u16, String), pfad: &str, daten: &Value, zeit: Duration) -> Result<Value> {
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

/// The service runs but refuses the key this process reads: starting it again would not help.
pub fn abgewiesen() -> bool {
    anfrage("/status", &json!({}), Duration::from_secs(2)).is_err_and(|f| ist_abgewiesen(&f))
}

// --- quit by the user ------------------------------------------------------------------------

/// Lies in the data folder from the moment the user quits Neurogram until they open it again.
/// While it is there nothing starts the service, and one that still runs (or is only just
/// loading and answers nobody yet) ends by itself.
fn merker() -> PathBuf {
    pfade::daten().join(".beendet")
}

/// Did the user quit Neurogram?
pub fn ausgeschaltet() -> bool {
    let Ok(text) = std::fs::read_to_string(merker()) else { return false };
    // below another app's package this can be a private copy that hides that the real one is gone
    if paket::kopie_loesen(&merker()) {
        return ausgeschaltet();
    }
    match text.trim().strip_prefix("start:") {
        // left behind by a way out that the shutdown of the computer takes too
        Some(start) => rechner_start().is_some_and(|jetzt| start.parse::<i64>().is_ok_and(|s| (s - jetzt).abs() < 120)),
        None if text == AUS => true,
        // an update that broke off in the middle must not keep Neurogram off for good
        None => std::fs::metadata(merker()).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a < Duration::from_secs(60)),
    }
}

/// The user quit.
const AUS: &str = "aus";
/// Only stopped for a moment (new settings, an update): the windows stay open.
const KURZ: &str = "kurz";

/// Did the user quit, so that the windows and the tray icon have to go as well?
pub fn vom_nutzer_beendet() -> bool {
    std::fs::read_to_string(merker()).is_ok_and(|t| t == AUS || t.starts_with("start:")) && ausgeschaltet()
}

/// The user opened Neurogram (or started the service by hand): it may run again.
pub fn einschalten() {
    let _ = std::fs::remove_file(merker());
}

fn ausschalten(text: &str) {
    let _ = std::fs::create_dir_all(pfade::daten());
    let _ = std::fs::write(merker(), text);
}

/// When this computer was started, in seconds since 1970. Only a Mac needs it.
fn rechner_start() -> Option<i64> {
    let o = std::process::Command::new("/usr/sbin/sysctl").args(["-n", "kern.boottime"]).output().ok()?;
    // { sec = 1766400000, usec = 123456 } Mon Dec 22 ...
    String::from_utf8_lossy(&o.stdout).split("sec = ").nth(1)?.split(',').next()?.trim().parse().ok()
}

/// For the ways out of the program that a Mac takes both when the user quits and when the
/// computer shuts down: off until Neurogram is opened, or until the computer was restarted.
pub fn beenden_bis_neustart() {
    if let Some(s) = rechner_start() {
        ausschalten(&format!("start:{s}"));
    }
    let _ = anfrage("/beenden", &json!({}), Duration::from_secs(2));
}

/// Does a service of this user run, even one that does not answer yet? It holds a lock on this
/// file from its first moment to its last.
pub fn dienst_da() -> bool {
    std::fs::OpenOptions::new().write(true).open(pfade::daten().join(".dienst")).is_ok_and(|f| matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock)))
}

/// Ends the service and everything it started, and waits until it is gone. `bleibt`: and it
/// stays off until the user opens Neurogram again; otherwise (an update) the next question may
/// start it. Returns whether it is gone.
pub fn beenden(bleibt: bool, warten: Duration) -> bool {
    // who had quit before an update has quit after it as well
    let kurz = !bleibt && !vom_nutzer_beendet();
    if kurz || bleibt {
        ausschalten(if kurz { KURZ } else { AUS });
    }
    let pid = std::fs::read_to_string(adresse_datei()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["pid"].as_u64());
    let _ = anfrage("/beenden", &json!({}), Duration::from_secs(3));
    let weg = |bis: Duration| {
        let t = Instant::now();
        while dienst_da() {
            if t.elapsed() > bis {
                return false;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        true
    };
    let mut fort = weg(warten);
    if !fort {
        // it hangs: ended from outside, but only if that number still is a service of ours
        if let Some(p) = pid.and_then(|pid| crate::prozesse::alle().into_iter().find(|p| p.pid as u64 == pid && p.ist_ngr())) {
            crate::prozesse::beenden(p.pid);
            fort = weg(Duration::from_secs(3));
        }
    }
    if fort {
        let _ = std::fs::remove_file(adresse_datei());
        // whoever starts it next need not wait for a start that is over
        start_fertig();
    }
    // the user may have quit in the meantime: that counts
    if kurz && !vom_nutzer_beendet() {
        einschalten();
    }
    fort
}

// --- starting --------------------------------------------------------------------------------

/// Marks a start under way, so that not every prompt starts the service once more while it loads.
fn startsperre() -> PathBuf {
    pfade::daten().join(".start")
}

/// The service is up. Without this a service that ends again within three minutes (new settings
/// restart it) would not be started any more, and every tool reported that it does not start.
pub fn start_fertig() {
    let _ = std::fs::remove_file(startsperre());
}

/// The word after `ngr dienst` for a start nobody asked for by hand: it respects that the user quit.
pub const ANSTOSS: &str = "anstoss";

/// Starts the service in the background (no window) without waiting. Not after the user quit.
pub fn anstossen() {
    if ausgeschaltet() {
        return;
    }
    let sperre = startsperre();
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
    c.args(["dienst", ANSTOSS]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000 | 0x0000_0200); // CREATE_NO_WINDOW | CREATE_NEW_PROCESS_GROUP
        ausgabe_behalten();
    }
    // it outlives the session that starts it
    let _ = crate::umgebung::ohne_sitzung(&mut c).spawn();
}

/// On Windows a new process gets every handle that may be inherited, also the pipes this one writes
/// its answer to. Held by the service, they would never end, and an assistant that waits for the end
/// of a hook's answer would wait as long as the service runs.
#[cfg(windows)]
fn ausgabe_behalten() {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(welcher: u32) -> isize;
        fn SetHandleInformation(h: isize, maske: u32, wert: u32) -> i32;
    }
    const VERERBEN: u32 = 1; // HANDLE_FLAG_INHERIT
    // input, output, errors (STD_INPUT_HANDLE = -10 and the two after it)
    for welcher in [-10i32, -11, -12] {
        unsafe { SetHandleInformation(GetStdHandle(welcher as u32), VERERBEN, 0) };
    }
}

/// Starts the service if needed and waits until it answers.
pub fn sicher_starten(warten: Duration) -> bool {
    if laeuft() {
        return true;
    }
    let t = Instant::now();
    while t.elapsed() < warten {
        if ausgeschaltet() {
            return false;
        }
        // again each time: it does nothing while a start is under way
        anstossen();
        std::thread::sleep(Duration::from_millis(500));
        if laeuft() {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn lauf(antworten: &[Result<i32, &str>], heilt: bool) -> (Result<Value>, usize, usize) {
        let (n, h) = (Cell::new(0), Cell::new(0));
        let r = mit_heilung(
            || {
                n.set(n.get() + 1);
                antworten[n.get() - 1].map(|z| json!(z)).map_err(|f| anyhow!("{f}"))
            },
            |f| {
                veraltet(f) && {
                    h.set(h.get() + 1);
                    heilt
                }
            },
        );
        (r, n.get(), h.get())
    }

    #[test]
    fn veralteter_schluessel_wird_einmal_geheilt() {
        let (r, n, h) = lauf(&[Err(ABGEWIESEN), Ok(1)], true);
        assert_eq!((r.unwrap(), n, h), (json!(1), 2, 1));
        // still refused afterwards: no endless loop
        let (r, n, h) = lauf(&[Err(ABGEWIESEN), Err(ABGEWIESEN)], true);
        assert!(ist_abgewiesen(&r.unwrap_err()));
        assert_eq!((n, h), (2, 1));
        // nothing was hiding the file
        let (r, n, _) = lauf(&[Err(ABGEWIESEN)], false);
        assert!(ist_abgewiesen(&r.unwrap_err()));
        assert_eq!(n, 1);
    }

    #[test]
    fn andere_fehler_loeschen_nichts() {
        for a in [Ok(1), Err("Zeit abgelaufen"), Err("unbekannt")] {
            let (_, n, h) = lauf(&[a], true);
            assert_eq!((n, h), (1, 0));
        }
        // the real file, not a private copy: a dead port is only a service that is not running
        assert!(!veraltet(&ureq::Error::ConnectionFailed.into()));
    }
}
