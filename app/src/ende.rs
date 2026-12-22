//! Quitting and removing: how the program ends, and that nothing stays behind in the background.
//!
//! Closing the settings window is not the same as quitting: Neurogram can keep running next to
//! the clock. The page asks which of the two is meant (setting `beim_schliessen`). After quitting,
//! everything is off until the user opens Neurogram again; the AI tools do not start it either.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

use kern::client;
use kern::pfade::{self, Einstellungen};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};

/// The entry in the menu of the icon next to the clock.
pub const MENUE: &str = "Ganz beenden";

/// This program ends on purpose; whatever is needed for that has been done.
static GEHT: AtomicBool = AtomicBool::new(false);
/// The page has seen that the window should close and asks the user.
static SEITE_FRAGT: AtomicBool = AtomicBool::new(false);
/// The uninstall runs from the window: it switches everything off, but the window still has something to say.
static ENTFERNT: AtomicBool = AtomicBool::new(false);
/// Setups under way: then closing the window only hides it.
static ARBEIT: AtomicUsize = AtomicUsize::new(0);

pub struct Arbeit;
impl Arbeit {
    pub fn neu() -> Self {
        ARBEIT.fetch_add(1, SeqCst);
        Arbeit
    }
}
impl Drop for Arbeit {
    fn drop(&mut self) {
        ARBEIT.fetch_sub(1, SeqCst);
    }
}

/// Ends this program only (the update goes on without it).
pub fn verlassen(app: &AppHandle) {
    GEHT.store(true, SeqCst);
    app.exit(0);
}

/// The user quits: everything goes, also in the background, and stays off until they open it again.
pub fn beenden(app: &AppHandle) {
    if GEHT.swap(true, SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        // a sign-in the user started in the window waits for them in the background
        kern::ki::anmelden_abbrechen();
        // gone for the eye at once; the service may need a moment to end
        if let Some(t) = app.tray_by_id("neurogram") {
            let _ = t.set_visible(false);
        }
        for (name, w) in app.webview_windows() {
            if !name.starts_with("wand") {
                let _ = w.hide();
            }
        }
        if ENTFERNT.load(SeqCst) {
            // all of that is done; what the windows keep for themselves goes once they are closed
            let _ = std::process::Command::new(pfade::programm().join("ngr")).args(["aufraeumen", "--rest"]).spawn();
        } else {
            client::beenden(true, Duration::from_secs(10));
        }
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            crate::wand::abbauen(&a);
            a.exit(0);
        });
    });
}

/// The program goes away. On a Mac also by ways that do not pass `beenden`: "Quit" in the menu
/// bar or the Dock, but just as well when the computer shuts down.
pub fn weg() {
    if cfg!(target_os = "macos") && !GEHT.load(SeqCst) {
        client::beenden_bis_neustart();
    }
}

/// Quit elsewhere (`ngr stop`, the uninstaller): then the windows and the icon go too.
pub fn beobachten(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        while !(client::vom_nutzer_beendet() && !ENTFERNT.load(SeqCst)) {
            std::thread::sleep(Duration::from_secs(2));
        }
        beenden(&app);
    });
}

/// The user closes the settings window.
pub fn fenster_zu(app: &AppHandle) {
    let e = Einstellungen::laden();
    if ENTFERNT.load(SeqCst) {
        return beenden(app);
    }
    if ARBEIT.load(SeqCst) > 0 {
        return verstecken(app);
    }
    if !e.eingerichtet {
        // the first setup was given up: there is nothing that could keep running
        return beenden(app);
    }
    match e.beim_schliessen.as_str() {
        "beenden" => beenden(app),
        "weiter" => verstecken(app),
        _ => {
            SEITE_FRAGT.store(false, SeqCst);
            let _ = app.emit_to("haupt", "schliessen", ());
            // a page that does not answer must not hold the window open
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1500));
                if !SEITE_FRAGT.load(SeqCst) {
                    verstecken(&app);
                }
            });
        }
    }
}

fn verstecken(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("haupt") {
        let _ = w.hide();
    }
}

#[tauri::command]
pub fn schliessen_da() {
    SEITE_FRAGT.store(true, SeqCst);
}

/// The user's answer: `ganz` quits, otherwise it keeps running next to the clock.
#[tauri::command(async)]
pub fn schliessen(app: AppHandle, ganz: bool, merken: bool) -> Result<(), String> {
    let gemerkt = if merken { crate::uebernehmen(&json!({"beim_schliessen": if ganz { "beenden" } else { "weiter" }})).map(|_| ()) } else { Ok(()) };
    if ganz { beenden(&app) } else { verstecken(&app) }
    gemerkt.map_err(crate::f)
}

#[tauri::command]
pub fn ganz_beenden(app: AppHandle) {
    beenden(&app);
}

/// Is there learned knowledge the user has to decide about before removing?
#[tauri::command(async)]
pub fn wissen_da() -> bool {
    Einstellungen::laden().datenbank().is_file()
}

/// Removes Neurogram from this computer. Windows: hands over to the uninstaller, which asks and
/// does everything. Elsewhere there is none that could: everything is undone here, and the page
/// says how the program itself is removed.
#[tauri::command(async)]
pub fn entfernen(wissen: bool) -> Result<Value, String> {
    if cfg!(windows) {
        let weg = pfade::programm().join("uninstall.exe");
        if !weg.is_file() {
            return Err("Das Deinstallieren geht über die Windows-Einstellungen unter „Apps“.".into());
        }
        // through the shell, because it asks for administrator rights
        let mut c = std::process::Command::new("cmd");
        c.args(["/c", "start", ""]).arg(&weg).current_dir(std::env::temp_dir());
        crate::ohne_fenster(&mut c);
        c.spawn().map_err(crate::f)?;
        return Ok(json!({"uebergeben": true}));
    }
    ENTFERNT.store(true, SeqCst);
    let mut args = vec!["aufraeumen", "--json"];
    if wissen {
        args.push("--wissen");
    }
    let aus = crate::ngr(&args).map_err(crate::f)?;
    let mut bericht: Value = serde_json::from_str(aus.trim()).map_err(crate::f)?;
    bericht["befehl"] = json!(paket_befehl());
    Ok(bericht)
}

/// Linux: what removes the program itself. Empty where a file is simply deleted.
fn paket_befehl() -> &'static str {
    let gibt = |p: &str| std::path::Path::new(p).is_file();
    match () {
        _ if !cfg!(target_os = "linux") => "",
        _ if gibt("/var/lib/dpkg/info/neurogram.list") => "sudo apt remove neurogram",
        _ if gibt("/usr/bin/dnf") => "sudo dnf remove neurogram",
        _ if gibt("/usr/bin/zypper") => "sudo zypper remove neurogram",
        _ => "",
    }
}
