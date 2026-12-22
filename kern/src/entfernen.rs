//! Before uninstalling: puts the computer back to how it was before Neurogram.
//!
//! Everything of ours goes: running programs, the entries in every AI tool, autostart, models,
//! logs. What others wrote into the same files stays. Never touched: the user's notes folder and
//! the folder with the daily copies. The knowledge file is only deleted when the user said so,
//! because what was learned cannot be learned a second time. An update never comes here.
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};

use crate::anbinden::{self, Orte};
use crate::pfade::{self, Einstellungen};
use crate::{claude, client, einlesen, katalog, lernmodell, prozesse, regeln};

const KENNUNG: &str = "app.neurogram.desktop";

#[derive(Default)]
pub struct Bericht {
    /// What could not be undone, in words for the user.
    pub fehler: Vec<String>,
    /// Notes that only existed in the knowledge file were written there before it was deleted.
    pub notizen: Option<PathBuf>,
    /// The knowledge file, if it is still there.
    pub wissen: Option<PathBuf>,
}

/// The knowledge file, if there is one.
pub fn wissen() -> Option<PathBuf> {
    Some(Einstellungen::laden().datenbank()).filter(|p| p.is_file())
}

/// `loeschen`: the knowledge too. `alle_konten`: also the entries in the AI tools of the other
/// accounts of this computer (the Windows uninstaller, which takes the program from all of them).
pub fn alles(loeschen: bool, alle_konten: bool) -> Bericht {
    let mut b = Bericht::default();
    // read before anything is deleted
    let e = Einstellungen::laden();
    // tests with a data folder of their own leave the real computer alone, unless they point
    // the other folders somewhere else too
    let echt = std::env::var_os("NEUROGRAM_DATEN").is_none();
    let verdrahtung = echt || (std::env::var_os("NEUROGRAM_CLAUDE_ORDNER").is_some() && std::env::var_os("NEUROGRAM_HEIM").is_some());

    if !client::beenden(true, Duration::from_secs(10)) {
        b.fehler.push("The background service does not end.".into());
    }
    programme_beenden(&e);

    if verdrahtung {
        let o = Orte::echt();
        for d in regeln::dateien(&o) {
            b.fehler.extend(regeln::entfernen(&o, d.id).err().map(|f| f.to_string()));
        }
        b.fehler.extend(claude::entfernen());
        b.fehler.extend(anbinden::entfernen(&o));
    }
    if echt {
        #[cfg(not(windows))]
        let _ = std::fs::remove_file(pfade::autostart_datei());
        #[cfg(windows)]
        {
            windows::registrierung(r"HKCU\Software", r"HKCU\Software\Classes");
            if let Some(d) = dirs::data_local_dir() {
                befehl_weg(&d);
            }
            if alle_konten {
                windows::andere_konten();
            }
        }
        fenster_rest();
        weg(&std::env::temp_dir().join("neurogram-update"));
    }
    let _ = alle_konten;

    modelle_weg(&e, echt);
    let mut geloescht = false;
    if loeschen {
        match wissen_weg(&e) {
            Ok(n) => {
                b.notizen = n;
                geloescht = true;
            }
            Err(f) => b.fehler.push(format!("The knowledge was kept: {f}")),
        }
    }
    let daten = pfade::daten();
    for n in ["protokoll.log", "lernmodell.log", "dienst.json", ".dienst", ".start", "wand.json", "werkzeugnamen.txt", "helfer"] {
        weg(&daten.join(n));
    }
    if geloescht {
        for n in ["einstellungen.json", "zugang.json", ".beendet"] {
            weg(&daten.join(n));
        }
        // only if nothing else lies in it: a folder of the user's could
        let _ = std::fs::remove_dir(&daten);
    } else if pfade::einstellungen_datei().is_file() {
        // where the knowledge lies and which of it is the original must not get lost with it;
        // but a new installation asks again before it does anything
        let r = Einstellungen { eingerichtet: false, autostart: false, ..e.clone() }.speichern();
        b.fehler.extend(r.err().map(|f| f.to_string()));
    }
    if echt && cfg!(windows) {
        paket_reste(geloescht);
    }
    b.wissen = Some(e.datenbank()).filter(|p| p.is_file());
    b
}

/// The file behind the command `neurogram` (Windows).
#[cfg(windows)]
fn befehl_weg(lokal: &Path) {
    let datei = pfade::befehl_datei(lokal);
    if pfade::befehl_ist_unser(&datei) {
        weg(&datei);
    }
}

/// Deletes a file or a whole folder. Programs that were just ended can hold on to their files for
/// a moment (the browser part of the windows on Windows): then it tries again, for a while in all.
fn weg(p: &Path) {
    static BIS: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    loop {
        let _ = if p.is_dir() && !p.is_symlink() { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
        if p.symlink_metadata().is_err() || Instant::now() > *BIS.get_or_init(|| Instant::now() + Duration::from_secs(15)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Every running program of this installation: the window, the helpers the AI tools started, a
/// learning model that was left alone. Not this one, not the window that asked for it, and not a
/// server somebody runs from the same file.
fn programme_beenden(e: &Einstellungen) {
    let ich = std::process::id();
    #[cfg(unix)]
    let eltern = std::os::unix::process::parent_id();
    #[cfg(not(unix))]
    let eltern = 0;
    let endung = std::env::consts::EXE_SUFFIX;
    let unsere = ["ngr", "neurogram"].map(|n| pfade::programm().join(format!("{n}{endung}")));
    let modell = lernmodell::programm_ordner(&e.modelle());
    let modell = std::fs::canonicalize(&modell).unwrap_or(modell);
    for p in prozesse::alle() {
        if p.pid == ich || p.pid == eltern || p.argumente.first().is_some_and(|a| a == "server") {
            continue;
        }
        if unsere.iter().any(|u| prozesse::gleiche_datei(u, &p.pfad)) || std::fs::canonicalize(&p.pfad).is_ok_and(|q| q.starts_with(&modell)) {
            prozesse::beenden(p.pid);
        }
    }
}

pub fn fenster_rest() {
    if std::env::var_os("NEUROGRAM_DATEN").is_none() {
        fenster_daten().iter().for_each(|p| weg(p));
    }
}

/// What the windows keep for themselves (the state of the pages, caches).
fn fenster_daten() -> Vec<PathBuf> {
    let mut l: Vec<PathBuf> = [dirs::data_local_dir(), dirs::data_dir(), dirs::config_dir(), dirs::cache_dir()].into_iter().flatten().map(|p| p.join(KENNUNG)).collect();
    if cfg!(target_os = "macos") {
        let b = dirs::home_dir().unwrap_or_default().join("Library");
        l.extend([b.join("WebKit").join(KENNUNG), b.join("HTTPStorages").join(KENNUNG), b.join("Saved Application State").join(format!("{KENNUNG}.savedState")), b.join("Preferences").join(format!("{KENNUNG}.plist"))]);
    }
    l
}

/// The models Neurogram fetched. Its own folder goes as a whole; in a folder the user chose only
/// what Neurogram put there.
fn modelle_weg(e: &Einstellungen, echt: bool) {
    let standard = pfade::modelle_standard();
    // the shared folder of the real computer is none of a test's business
    if echt || standard.starts_with(pfade::daten()) {
        weg(&standard);
        if let Some(o) = standard.parent() {
            let _ = std::fs::remove_dir(o);
        }
    }
    if let Some(eigen) = e.modelle.as_ref().filter(|m| **m != standard && m.is_dir()) {
        for n in katalog::namen().iter().map(|n| n.to_string()).chain(lernmodell::KATALOG.iter().map(|m| m.name.to_string())).filter(|n| !n.is_empty()) {
            weg(&eigen.join(n));
        }
        weg(&lernmodell::programm_ordner(eigen));
        let _ = std::fs::remove_dir(eigen);
    }
}

/// Deletes the knowledge file. Notes of the user's that exist nowhere else are written out
/// first; if that fails, nothing is deleted.
fn wissen_weg(e: &Einstellungen) -> Result<Option<PathBuf>> {
    let db = e.datenbank();
    let mut notizen = None;
    if db.is_file() {
        let ordner = e.notizen.clone().filter(|n| n.is_dir());
        // with the notes folder as the original everything the user wrote is there
        if e.in_datenbank() || ordner.is_none() {
            let con = crate::db::oeffnen(&db)?;
            let liste = einlesen::abweichende(&con, ordner.as_deref().unwrap_or(Path::new("")))?;
            if !liste.is_empty() {
                let basis = dirs::document_dir().or_else(dirs::home_dir).ok_or_else(|| anyhow!("no folder for the notes"))?;
                let ziel = (1..).map(|n| basis.join(if n == 1 { "Neurogram-Notizen".into() } else { format!("Neurogram-Notizen {n}") })).find(|p| !p.exists()).unwrap();
                for (pfad, inhalt) in &liste {
                    let datei = ziel.join(pfad);
                    std::fs::create_dir_all(datei.parent().unwrap_or(&ziel))?;
                    std::fs::write(&datei, inhalt)?;
                }
                notizen = Some(ziel);
            }
        }
        std::fs::remove_file(&db)?;
    }
    for endung in ["-wal", "-shm", "-journal"] {
        let mut n = db.clone().into_os_string();
        n.push(endung);
        weg(Path::new(&n));
    }
    Ok(notizen)
}

/// Windows showed programs below another app's package private copies of our files (see `paket`).
/// Knowledge in one of them is treated like the real one.
fn paket_reste(geloescht: bool) {
    let Some(pakete) = dirs::data_local_dir().map(|d| d.join("Packages")) else { return };
    for p in std::fs::read_dir(pakete).into_iter().flatten().flatten() {
        let o = p.path().join("LocalCache").join("Local").join(pfade::NAME);
        for d in std::fs::read_dir(&o).into_iter().flatten().flatten() {
            let n = d.file_name().to_string_lossy().to_lowercase();
            if geloescht || !(n.starts_with("neurogram.") || n == "einstellungen.json") {
                weg(&d.path());
            }
        }
        let _ = std::fs::remove_dir(&o);
    }
}

#[cfg(windows)]
mod windows {
    use std::path::{Path, PathBuf};

    use crate::anbinden::{self, Orte};
    use crate::{claude, regeln};

    fn reg(args: &[&str]) -> Option<String> {
        use std::os::windows::process::CommandExt;
        let o = std::process::Command::new("reg").args(args).creation_flags(0x0800_0000).output().ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
    }

    /// Autostart and the .ng file type of one account.
    pub fn registrierung(software: &str, klassen: &str) {
        reg(&["delete", &format!(r"{software}\Microsoft\Windows\CurrentVersion\Run"), "/v", "Neurogram", "/f"]);
        // another program may have taken .ng over
        if reg(&["query", &format!(r"{klassen}\.ng"), "/ve"]).is_some_and(|t| t.contains("Neurogram.Wissen")) {
            reg(&["delete", &format!(r"{klassen}\.ng"), "/f"]);
        }
        reg(&["delete", &format!(r"{klassen}\Neurogram.Wissen"), "/f"]);
        reg(&["delete", &format!(r"{software}\Microsoft\Windows\CurrentVersion\App Paths\neurogram.exe"), "/f"]);
    }

    /// The other people on this computer: the program is gone for them too, so their AI tools
    /// must not look for it. Their knowledge stays. Works only with administrator rights.
    pub fn andere_konten() {
        const LISTE: &str = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";
        let ich = dirs::home_dir().unwrap_or_default();
        let text = reg(&["query", LISTE, "/s", "/v", "ProfileImagePath"]).unwrap_or_default();
        let mut sid = String::new();
        for z in text.lines() {
            if let Some(s) = z.trim().rsplit_once(r"\ProfileList\") {
                sid = s.1.trim().to_string();
            } else if let Some(p) = z.split_once("REG_EXPAND_SZ").or_else(|| z.split_once("REG_SZ")).map(|(_, p)| PathBuf::from(p.trim())) {
                // people have S-1-5-21-…, or S-1-12-1-… with a work account; the rest is Windows itself
                if (sid.starts_with("S-1-5-21-") || sid.starts_with("S-1-12-1-")) && p.is_dir() && !crate::prozesse::gleiche_datei(&p, &ich) {
                    konto(&p);
                    registrierung(&format!(r"HKU\{sid}\Software"), &format!(r"HKU\{sid}_Classes"));
                }
            }
        }
    }

    fn konto(heim: &Path) {
        let lokal = heim.join("AppData").join("Local");
        let o = Orte { heim: heim.to_path_buf(), konfig: heim.join("AppData").join("Roaming"), paket: Some(anbinden::claude_paket(&lokal)), codex: None };
        for d in regeln::dateien(&o) {
            let _ = regeln::entfernen(&o, d.id);
        }
        claude::entfernen_in(&heim.join(".claude"), &heim.join(".claude.json"));
        anbinden::entfernen(&o);
        super::befehl_weg(&lokal);
    }
}
