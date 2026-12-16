//! Neurogram window + tray icon. The heavy work runs in the background service (ngr.exe dienst);
//! this program sets things up, shows the state and starts/stops the service.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::{Path, PathBuf};
use std::time::Duration;

use kern::client;
use kern::pfade::{self, Einstellungen};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

const MODELLE: [&str; 2] = ["bge-m3", "bge-reranker-v2-m3"];
/// Release with the model files (asset name = "<model>.<file>").
const MODELL_URL: &str = "https://github.com/2ndSky95/neurogram/releases/download/modelle-1";
const AUTOSTART_SCHLUESSEL: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

fn f<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Size of the Markdown files that would be read (skips app folders like .obsidian).
fn md_groesse(p: &Path) -> u64 {
    walkdir::WalkDir::new(p)
        .into_iter()
        .filter_entry(|d| !d.file_name().to_string_lossy().starts_with('.'))
        .flatten()
        .filter(|d| d.path().extension().is_some_and(|e| e == "md"))
        .filter_map(|d| d.metadata().ok())
        .map(|m| m.len())
        .sum()
}

fn groesse(p: &Path) -> u64 {
    walkdir::WalkDir::new(p).into_iter().flatten().filter_map(|d| d.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
}

/// Model file needed on this machine: fp16 for graphics cards, int8 for processors.
fn modell_datei(gpu: bool) -> &'static str {
    if gpu { "model.onnx" } else { "model_cpu.onnx" }
}

fn modelle_da(ordner: &Path, gpu: bool) -> bool {
    MODELLE.iter().all(|m| ordner.join(m).join(modell_datei(gpu)).is_file() && ordner.join(m).join("tokenizer.json").is_file())
}

/// Where the models are copied from during setup. (Download comes once the release host is decided.)
fn modell_quelle() -> Option<PathBuf> {
    let kandidaten = [
        std::env::var_os("NEUROGRAM_MODELLQUELLE").map(PathBuf::from),
        Some(pfade::programm().join("modelle")),
        Some(pfade::programm().join("..").join("..").join("modelle")), // developer build
    ];
    kandidaten.into_iter().flatten().find(|p| p.join("bge-m3").is_dir())
}

fn grafikkarten() -> Vec<String> {
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController).Name"]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c.output()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().map(str::trim).filter(|l| !l.is_empty() && !l.contains("Basic")).map(String::from).collect())
        .unwrap_or_default()
}

fn alte_db(e: &Einstellungen) -> Option<PathBuf> {
    let mut k = vec![];
    if let Some(n) = &e.notizen {
        k.push(n.join(".gedaechtnis").join("gedaechtnis.db"));
    }
    k.into_iter().find(|p| p.is_file())
}

fn autostart_an() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(AUTOSTART_SCHLUESSEL)
        .and_then(|k| k.get_value::<String, _>("Neurogram"))
        .is_ok()
}

fn autostart_setzen(an: bool) -> anyhow::Result<()> {
    let (k, _) = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(AUTOSTART_SCHLUESSEL)?;
    if an {
        let exe = std::env::current_exe()?;
        k.set_value("Neurogram", &format!("\"{}\" --hintergrund", exe.display()))?;
    } else {
        let _ = k.delete_value("Neurogram");
    }
    Ok(())
}

/// Installed for all users (Program Files) or only for this user (AppData)?
fn installiert_fuer() -> &'static str {
    let p = pfade::programm().to_string_lossy().to_lowercase();
    if p.contains("program files") { "alle" } else if p.contains("appdata") { "benutzer" } else { "entwicklung" }
}

#[tauri::command]
fn lage() -> Value {
    let e = Einstellungen::laden();
    let modelle = e.modelle();
    let notizen_mb = e.notizen.as_ref().filter(|n| n.is_dir()).map(|n| md_groesse(n) / 1_000_000);
    let verlaeufe = dirs::home_dir().unwrap_or_default().join(".claude").join("projects");
    json!({
        "einstellungen": e,
        "benutzer": std::env::var("USERNAME").unwrap_or_default(),
        "programm": pfade::programm(),
        "installiert_fuer": installiert_fuer(),
        "daten": pfade::daten(),
        "datenbank": e.datenbank(),
        "datenbank_mb": std::fs::metadata(e.datenbank()).map(|m| m.len() / 1_000_000).ok(),
        "modelle": modelle,
        "modelle_gpu_da": modelle_da(&modelle, true),
        "modelle_cpu_da": modelle_da(&modelle, false),
        "modell_quelle": modell_quelle(),
        "grafikkarten": grafikkarten(),
        "notizen_mb": notizen_mb,
        "verlaeufe_ordner": verlaeufe,
        "verlaeufe_da": verlaeufe.is_dir(),
        "verlaeufe_mb": verlaeufe.is_dir().then(|| groesse(&verlaeufe) / 1_000_000),
        "alte_db": alte_db(&e),
        "autostart": autostart_an(),
        "version": client::VERSION,
    })
}

#[tauri::command]
fn ordner_groesse(pfad: String) -> u64 {
    md_groesse(Path::new(&pfad)) / 1_000_000
}

#[derive(Deserialize)]
struct Auswahl {
    notizen: Option<PathBuf>,
    verlaeufe: bool,
    claude: bool,
    autostart: bool,
    grafikkarte: bool,
    uebernehmen: bool,
}

fn melden(app: &AppHandle, schritt: &str, text: &str, fertig: u64, gesamt: u64) {
    let _ = app.emit("fortschritt", json!({"schritt": schritt, "text": text, "fertig": fertig, "gesamt": gesamt}));
}

fn modelle_kopieren(app: &AppHandle, ziel: &Path, gpu: bool) -> anyhow::Result<()> {
    if modelle_da(ziel, gpu) {
        return Ok(());
    }
    // Local copy (next to the program or NEUROGRAM_MODELLQUELLE), otherwise download from the release.
    let quelle = modell_quelle();
    let dateien: Vec<(String, PathBuf)> = MODELLE
        .iter()
        .flat_map(|m| [modell_datei(gpu), "tokenizer.json"].map(|d| (format!("{m}/{d}"), ziel.join(m).join(d))))
        .collect();
    let url = |n: &str| format!("{MODELL_URL}/{}", n.replace('/', "."));
    let (titel, gesamt): (&str, u64) = match &quelle {
        Some(q) => ("Suchmodelle kopieren", dateien.iter().filter_map(|(n, _)| std::fs::metadata(q.join(n)).ok()).map(|m| m.len()).sum()),
        None => {
            let mut summe = 0;
            for (n, _) in &dateien {
                let r = ureq::head(&url(n)).call()?;
                summe += r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            }
            ("Suchmodelle herunterladen", summe)
        }
    };
    let mut fertig = 0u64;
    for (n, z) in dateien {
        std::fs::create_dir_all(z.parent().unwrap())?;
        let tmp = z.with_extension("teil");
        let mut ein: Box<dyn std::io::Read> = match &quelle {
            Some(q) => Box::new(std::fs::File::open(q.join(&n))?),
            None => Box::new(ureq::get(&url(&n)).call()?.into_body().into_reader()),
        };
        let mut aus = std::fs::File::create(&tmp)?;
        let mut puffer = vec![0u8; 8 << 20];
        loop {
            let k = ein.read(&mut puffer)?;
            if k == 0 {
                break;
            }
            std::io::Write::write_all(&mut aus, &puffer[..k])?;
            fertig += k as u64;
            melden(app, "modelle", titel, fertig, gesamt);
        }
        drop(aus);
        std::fs::rename(&tmp, &z)?;
    }
    Ok(())
}

fn ngr(args: &[&str]) -> anyhow::Result<String> {
    let mut c = std::process::Command::new(pfade::programm().join("ngr.exe"));
    c.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let o = c.output()?;
    if !o.status.success() {
        anyhow::bail!("{}", String::from_utf8_lossy(&o.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

fn einrichten_ablauf(app: &AppHandle, a: Auswahl) -> anyhow::Result<()> {
    let mut e = Einstellungen::laden();
    let war_eingerichtet = e.eingerichtet;
    let alt = (e.notizen.clone(), e.verlaeufe, e.grafikkarte);
    e.notizen = a.notizen;
    e.verlaeufe = a.verlaeufe;
    e.claude = a.claude;
    e.autostart = a.autostart;
    e.grafikkarte = a.grafikkarte && !grafikkarten().is_empty();
    melden(app, "modelle", "Suchmodelle prüfen", 0, 1);
    modelle_kopieren(app, &e.modelle(), e.grafikkarte)?;
    e.speichern()?;

    if a.uebernehmen {
        if let Some(db) = alte_db(&e) {
            melden(app, "datenbank", "Vorhandene Vektoren übernehmen", 0, 1);
            ngr(&["uebernehmen", &db.to_string_lossy()])?;
        }
    }
    melden(app, "claude", "Claude Code anbinden", 0, 1);
    if a.claude {
        ngr(&["claude", "ein"])?;
    } else {
        ngr(&["claude", "aus"])?;
    }
    autostart_setzen(a.autostart)?;

    // Settings that the running service reads only at start: restart it.
    if war_eingerichtet && alt != (e.notizen.clone(), e.verlaeufe, e.grafikkarte) && client::laeuft() {
        let _ = client::anfrage("/beenden", &json!({}), Duration::from_secs(5));
        std::thread::sleep(Duration::from_secs(2));
    }
    e.eingerichtet = true;
    e.speichern()?;
    melden(app, "dienst", "Dienst starten (Suchmodelle laden)", 0, 1);
    if !client::sicher_starten(Duration::from_secs(180)) {
        anyhow::bail!("Der Dienst startet nicht. Details in {}", pfade::protokoll().display());
    }
    melden(app, "fertig", "Eingerichtet", 1, 1);
    Ok(())
}

#[tauri::command]
fn einrichten(app: AppHandle, auswahl: Auswahl) {
    std::thread::spawn(move || {
        if let Err(e) = einrichten_ablauf(&app, auswahl) {
            let _ = app.emit("fehler", e.to_string());
        }
    });
}

#[tauri::command]
fn status() -> Value {
    client::anfrage("/status", &json!({}), Duration::from_secs(3)).unwrap_or_else(|_| json!({"aus": true}))
}

#[tauri::command]
async fn suchen(frage: String, chats: bool) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        client::anfrage("/suche", &json!({"frage": frage, "n": 5, "chats": chats}), Duration::from_secs(60)).map_err(f)
    })
    .await
    .map_err(f)?
}

#[tauri::command]
fn einlesen() {
    std::thread::spawn(|| {
        let _ = client::anfrage("/import", &json!({}), Duration::from_secs(7200));
    });
}

#[tauri::command]
fn dienst_starten() {
    std::thread::spawn(|| client::sicher_starten(Duration::from_secs(180)));
}

#[tauri::command]
fn ordner_oeffnen(pfad: String) {
    let _ = std::process::Command::new("explorer").arg(pfad).spawn();
}

fn zeigen(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("haupt") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    let hintergrund = std::env::args().any(|a| a == "--hintergrund");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| zeigen(app)))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![lage, ordner_groesse, einrichten, status, suchen, einlesen, dienst_starten, ordner_oeffnen])
        .setup(move |app| {
            let oeffnen = MenuItem::with_id(app, "oeffnen", "Neurogram öffnen", true, None::<&str>)?;
            let lesen = MenuItem::with_id(app, "einlesen", "Jetzt einlesen", true, None::<&str>)?;
            let ende = MenuItem::with_id(app, "beenden", "Beenden", true, None::<&str>)?;
            let menue = Menu::with_items(app, &[&oeffnen, &lesen, &ende])?;
            TrayIconBuilder::with_id("neurogram")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Neurogram")
                .menu(&menue)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "oeffnen" => zeigen(app),
                    "einlesen" => einlesen(),
                    "beenden" => {
                        let _ = client::anfrage("/beenden", &json!({}), Duration::from_secs(3));
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|t, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        zeigen(t.app_handle());
                    }
                })
                .build(app)?;
            let e = Einstellungen::laden();
            if e.eingerichtet {
                dienst_starten();
            }
            if !hintergrund || !e.eingerichtet {
                zeigen(app.handle());
            }
            Ok(())
        })
        .on_window_event(|w, ev| {
            // Closing the window keeps Neurogram in the tray.
            if let WindowEvent::CloseRequested { api, .. } = ev {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("Neurogram konnte nicht starten");
}
