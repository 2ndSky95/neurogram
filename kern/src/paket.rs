//! Running below another app's package (MSIX), for example started by the Claude desktop app.
//!
//! Windows redirects what such a process writes below %LOCALAPPDATA% into a private copy
//! (…\Packages\<family>\LocalCache\Local\) and shows that copy in place of the real file from
//! then on. A service started there would leave a private dienst.json behind that later hides
//! the real one, with an old key. So the service never runs there, and a private dienst.json
//! that is out of date is taken away. (Files that exist already are not redirected: the knowledge
//! file and the settings stay shared. New ones next to them, like SQLite's -wal, are not.)
//! The same goes for the window: started there it kept what the pages remember (the options of the
//! graph) in a private browser folder, and they were gone with the next start from Windows.
//!
//! Asking Windows for the package of the process is not enough: programs started by the Claude
//! app are redirected although they belong to no package (measured on 2026-12-22). What counts
//! is where a file really ends up.
use std::path::{Path, PathBuf};

use crate::{client, pfade};

/// The last word of a command that marks the start outside. If even that one is redirected it
/// must not start another: that would never end.
pub const DRAUSSEN: &str = "draussen";

/// The real place of a file, if that is a package's private copy.
fn private_kopie(datei: &Path) -> Option<PathBuf> {
    let echt = std::fs::canonicalize(datei).ok()?;
    ist_privat(&echt).then_some(echt)
}

fn ist_privat(echt: &Path) -> bool {
    let teile: Vec<String> = echt.components().map(|t| t.as_os_str().to_string_lossy().to_lowercase()).collect();
    teile.windows(4).any(|t| t[0] == "packages" && t[2] == "localcache" && t[3] == "local")
}

/// Do this process's new files land in a private copy? Tried out with a small file, next to the
/// data folder and in it: what is new directly below %LOCALAPPDATA% is always redirected, what is
/// new in an existing folder only once the package has a private folder of that name. With
/// NEUROGRAM_DATEN the data lies in a folder of its own, so nothing here applies.
pub fn umgeleitet() -> bool {
    if !cfg!(windows) || std::env::var_os("NEUROGRAM_DATEN").is_some_and(|p| !p.is_empty()) {
        return false;
    }
    let daten = pfade::daten();
    [daten.parent(), Some(daten.as_path())].into_iter().flatten().filter(|o| o.is_dir()).any(|ort| {
        let probe = ort.join(format!("neurogram-probe-{}.tmp", std::process::id()));
        if std::fs::write(&probe, "").is_err() {
            return false;
        }
        let r = private_kopie(&probe).is_some();
        let _ = std::fs::remove_file(&probe);
        r
    })
}

/// Does this process see a private dienst.json in place of the real one?
pub fn verdeckt() -> bool {
    private_kopie(&client::adresse_datei()).is_some()
}

/// Takes a private dienst.json away, so the real one is visible again. Only call it once that
/// file has proved to be out of date. True = there was one, asking again is worth it.
pub fn verdeckung_loesen() -> bool {
    private_kopie(&client::adresse_datei()).is_some_and(|p| std::fs::remove_file(p).is_ok())
}

/// Takes a private copy away that hides what became of the real file. True = there was one.
pub fn kopie_loesen(datei: &Path) -> bool {
    cfg!(windows) && private_kopie(datei).is_some_and(|p| std::fs::remove_file(p).is_ok())
}

/// Runs an `ngr` command outside the redirection, without waiting for it. The command gets
/// `DRAUSSEN` as its last word.
#[cfg(windows)]
pub fn draussen_rufen(befehl: &str) -> anyhow::Result<()> {
    per_wmi(&format!("{befehl} {DRAUSSEN}"), false)
}

/// Starts this window program once more outside the redirection, with the same arguments.
/// True = the other one takes over, this one can end.
pub fn fenster_draussen(args: &[String]) -> bool {
    if args.last().is_some_and(|a| a == DRAUSSEN) || !umgeleitet() {
        return false;
    }
    #[cfg(windows)]
    let r = per_wmi(format!("{} {DRAUSSEN}", befehlszeile(args)).trim_start(), true);
    #[cfg(not(windows))]
    let r = draussen_rufen("");
    if let Err(f) = &r {
        pfade::melden(&format!("Neurogram läuft im Paket einer anderen App weiter: {f}"));
    }
    r.is_ok()
}

/// Arguments as one command line. The new process starts in another folder, so files get their full path.
#[cfg(windows)]
fn befehlszeile(args: &[String]) -> String {
    let teil = |a: &String| {
        let voll = Some(a).filter(|a| !a.starts_with('-') && Path::new(a).is_file()).and_then(|a| std::path::absolute(a).ok());
        let a = voll.map_or_else(|| a.clone(), |p| p.to_string_lossy().into_owned());
        if a.is_empty() || a.contains([' ', '\t']) { format!("\"{a}\"") } else { a }
    };
    args.iter().map(teil).collect::<Vec<_>>().join(" ")
}

/// Starts this program again through Windows' own process service (WMI): a child of this process
/// would be redirected again. It gets the user's plain environment, not the one of this process.
#[cfg(windows)]
fn per_wmi(argumente: &str, fenster: bool) -> anyhow::Result<()> {
    use std::os::windows::process::CommandExt;
    // 16 = a console of its own, ShowWindow 0 = hidden. With a hidden console the programs the
    // service calls later open no window either; with none at all each of them would.
    // The window program (`fenster`) has no console and must show itself: 512 (a group of its own,
    // Windows refuses 0 here) and 1.
    const SKRIPT: &str = "$ErrorActionPreference='Stop'; \
        $s = New-CimInstance -ClassName Win32_ProcessStartup -ClientOnly -Property @{ShowWindow=[uint16]$env:NEUROGRAM_ZEIGEN; CreateFlags=[uint32]$env:NEUROGRAM_ART}; \
        $r = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{CommandLine=('\"' + $env:NEUROGRAM_EXE + '\" ' + $env:NEUROGRAM_ARGUMENTE); ProcessStartupInformation=$s}; \
        exit [int]$r.ReturnValue";
    let powershell = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()))
        .join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
    let s = std::process::Command::new(powershell)
        .args(["-NoProfile", "-NonInteractive", "-Command", SKRIPT])
        .env("NEUROGRAM_EXE", std::env::current_exe()?)
        .env("NEUROGRAM_ARGUMENTE", argumente)
        .env("NEUROGRAM_ZEIGEN", if fenster { "1" } else { "0" })
        .env("NEUROGRAM_ART", if fenster { "512" } else { "16" })
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .status()?;
    anyhow::ensure!(s.success(), "Windows hat den Start außerhalb der App abgelehnt ({s})");
    Ok(())
}

#[cfg(not(windows))]
pub fn draussen_rufen(_befehl: &str) -> anyhow::Result<()> {
    anyhow::bail!("nur unter Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn private_kopie_am_pfad_erkannt() {
        let p = |t: &[&str]| ist_privat(&t.iter().collect::<PathBuf>());
        assert!(p(&["Local", "Packages", "App_abc", "LocalCache", "Local", "Neurogram", "dienst.json"]));
        assert!(!p(&["Local", "Neurogram", "dienst.json"]));
        assert!(!p(&["Local", "Packages", "App_abc", "LocalState", "dienst.json"]));
    }

    #[cfg(windows)]
    #[test]
    fn argumente_bleiben_ganz() {
        let z = |a: &[&str]| befehlszeile(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(z(&["--grafik", "--hintergrund"]), "--grafik --hintergrund");
        assert_eq!(z(&["C:\\Mein Ordner\\wissen.ng"]), "\"C:\\Mein Ordner\\wissen.ng\"");
        // a file named from the current folder is found from any other one
        let hier = std::env::current_dir().unwrap().join("Cargo.toml");
        assert_eq!(z(&["Cargo.toml"]).trim_matches('"'), hier.to_string_lossy());
        assert!(!fenster_draussen(&[DRAUSSEN.to_string()]), "never a third start");
    }

    /// The start through WMI, for real: this test program runs again and picks only the test
    /// below, which notes how it was started. `werkzeug/paket-test.ps1` tries the redirection.
    #[cfg(windows)]
    #[test]
    fn start_ueber_windows() {
        let zettel = std::env::current_exe().unwrap().with_extension("zettel");
        let _ = std::fs::remove_file(&zettel);
        per_wmi("--ignored --exact paket::tests::zettel_schreiben", false).unwrap();
        per_wmi("--exact nothing", true).expect("the start for the window program");
        let steht = (0..150).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(200));
            std::fs::read_to_string(&zettel).ok().filter(|t| t.ends_with('.'))
        });
        let _ = std::fs::remove_file(&zettel);
        assert_eq!(steht.as_deref(), Some(format!("{} hidden console.", pfade::daten().display()).as_str()));
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "only started by start_ueber_windows"]
    fn zettel_schreiben() {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetConsoleWindow() -> *mut std::ffi::c_void;
        }
        #[link(name = "user32")]
        unsafe extern "system" {
            fn IsWindowVisible(f: *mut std::ffi::c_void) -> i32;
        }
        // SAFETY: both only ask; a null handle counts as not visible.
        let (da, sichtbar) = unsafe { let f = GetConsoleWindow(); (!f.is_null(), IsWindowVisible(f) != 0) };
        let konsole = match (da, sichtbar) { (true, false) => "hidden", (true, true) => "visible", _ => "no" };
        std::fs::write(std::env::current_exe().unwrap().with_extension("zettel"), format!("{} {konsole} console.", pfade::daten().display())).unwrap();
    }
}
