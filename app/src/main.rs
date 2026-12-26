//! Neurogram windows + tray icon. The heavy work runs in the background service (ngr.exe dienst).
//!
//! Three ways in, one program:
//!   neurogram -settings   Settings (also without anything; first start: setup assistant)
//!   neurogram -reader     Reader: read and search the memory like notes, with the graph
//!   neurogram -graph      Graph only: watch the memory grow
//! One or two dashes; the earlier `--grafik` keeps working.
//! The reader and the graph only read the database; they never change it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod aktuell;
mod ende;
mod spiel;
mod sprache;
#[cfg(windows)]
mod wand;
#[cfg(not(windows))]
#[path = "wand_ohne.rs"]
mod wand;

use std::path::{Path, PathBuf};
use std::time::Duration;

use kern::client;
use kern::pfade::{self, Einstellungen};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

#[cfg(windows)]
const AUTOSTART_SCHLUESSEL: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
use kern::katalog;

fn f<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn ohne_fenster(c: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let _ = c;
}

/// Size of the Markdown files that would be read (skips app folders like .obsidian).
fn md_zahl(p: &Path) -> (u64, u64) {
    let mut n = 0;
    let mut b = 0;
    for d in walkdir::WalkDir::new(p).into_iter().filter_entry(|d| !d.file_name().to_string_lossy().starts_with('.')).flatten() {
        if d.path().extension().is_some_and(|e| e == "md") {
            n += 1;
            b += d.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    (n, b)
}

fn groesse(p: &Path) -> u64 {
    walkdir::WalkDir::new(p).into_iter().flatten().filter_map(|d| d.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
}

// --- models ----------------------------------------------------------------------------

fn modell_dateien(name: &str, gpu: bool) -> Option<Vec<katalog::Datei>> {
    katalog::dateien(name, gpu)
}

/// What a model folder holds: "netz", "statisch" or None (incomplete).
fn modell_art(o: &Path) -> Option<&'static str> {
    if !o.join("tokenizer.json").is_file() {
        return None;
    }
    if o.join("model.safetensors").is_file() {
        Some("statisch")
    } else if ["model.onnx", "model_cpu.onnx", "onnx/model.onnx", "modell.json"].iter().any(|d| o.join(d).is_file()) {
        // own export, a folder as Hugging Face ships it, or one that describes itself
        Some("netz")
    } else {
        None
    }
}

fn modell_da(ordner: &Path, name: &str, gpu: bool) -> bool {
    match modell_dateien(name, gpu) {
        Some(d) => d.iter().all(|d| ordner.join(name).join(&d.name).is_file()),
        None => modell_art(&ordner.join(name)).is_some(),
    }
}

/// Local copy of the models (installer folder or NEUROGRAM_MODELLQUELLE) instead of downloading.
fn modell_quelle() -> Option<PathBuf> {
    let kandidaten = [
        std::env::var_os("NEUROGRAM_MODELLQUELLE").map(PathBuf::from),
        Some(pfade::programm().join("modelle")),
        Some(pfade::programm().join("..").join("..").join("modelle")), // developer build
    ];
    kandidaten.into_iter().flatten().find(|p| p.is_dir())
}

/// This machine: graphics cards (name, memory in MB) and main memory in MB. Asked once.
struct Rechner {
    karten: Vec<(String, u64)>,
    ram_mb: u64,
}

fn rechner() -> &'static Rechner {
    static R: std::sync::OnceLock<Rechner> = std::sync::OnceLock::new();
    R.get_or_init(|| {
        // The driver's registry entry holds the real size; Win32_VideoController stops at 4 GB.
        let frage = "$ErrorActionPreference='SilentlyContinue'; \
            Get-ItemProperty 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}\\0*' | % { 'K|' + $_.DriverDesc + '|' + $_.'HardwareInformation.qwMemorySize' }; \
            'R|' + (Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory";
        let aus = if cfg!(windows) {
            let mut c = std::process::Command::new("powershell");
            c.args(["-NoProfile", "-Command", frage]);
            ohne_fenster(&mut c);
            c.output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default()
        } else {
            String::new()
        };
        let mut r = Rechner { karten: vec![], ram_mb: 0 };
        if cfg!(target_os = "linux") {
            // "MemTotal:       65803220 kB"
            let t = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
            r.ram_mb = t.lines().find_map(|l| l.strip_prefix("MemTotal:")).and_then(|l| l.split_whitespace().next()).and_then(|z| z.parse::<u64>().ok()).unwrap_or(0) / 1024;
        } else if cfg!(target_os = "macos") {
            let o = std::process::Command::new("sysctl").args(["-n", "hw.memsize"]).output();
            r.ram_mb = o.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().ok()).unwrap_or(0) / (1 << 20);
        }
        for l in aus.lines().map(str::trim) {
            let t: Vec<&str> = l.split('|').collect();
            match t.as_slice() {
                ["K", name, mem] if !name.is_empty() && !name.contains("Basic") && !name.contains("Virtual") && !name.contains("Remote") => {
                    let mb = mem.trim().parse::<u64>().unwrap_or(0) / (1 << 20);
                    if !r.karten.iter().any(|k| k.0 == *name) {
                        r.karten.push((name.to_string(), mb));
                    }
                }
                ["R", mem] => r.ram_mb = mem.trim().parse::<u64>().unwrap_or(0) / (1 << 20),
                _ => {}
            }
        }
        // the strongest card first: that is the one DirectML picks
        r.karten.sort_by_key(|k| std::cmp::Reverse(k.1));
        r
    })
}

fn grafikkarten() -> Vec<String> {
    rechner().karten.iter().map(|k| k.0.clone()).collect()
}

fn melden(app: &AppHandle, schritt: &str, text: &str, fertig: u64, gesamt: u64) {
    let _ = app.emit("fortschritt", json!({"schritt": schritt, "text": text, "fertig": fertig, "gesamt": gesamt}));
}

/// Copies or downloads one model into the models folder, with progress.
fn modell_holen(app: &AppHandle, ziel: &Path, name: &str, gpu: bool) -> anyhow::Result<()> {
    if modell_da(ziel, name, gpu) {
        return Ok(());
    }
    let dateien = modell_dateien(name, gpu).ok_or_else(|| anyhow::anyhow!("{name}: unbekanntes Modell"))?;
    let lokal = modell_quelle().map(|q| q.join(name)).filter(|q| dateien.iter().all(|d| q.join(&d.name).is_file()));
    let gesamt: u64 = match &lokal {
        Some(q) => dateien.iter().filter_map(|d| std::fs::metadata(q.join(&d.name)).ok()).map(|m| m.len()).sum(),
        None => {
            let mut summe = 0;
            for d in &dateien {
                let r = ureq::head(&d.url).call()?;
                summe += r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            }
            summe
        }
    };
    let titel = format!("{} {name}", if lokal.is_some() { "Kopiert" } else { "Lädt" });
    let mut fertig = 0u64;
    for d in dateien {
        let z = ziel.join(name).join(&d.name);
        if z.is_file() {
            continue;
        }
        match &lokal {
            Some(q) => {
                std::fs::create_dir_all(z.parent().unwrap())?;
                let tmp = z.with_extension("teil");
                std::fs::copy(q.join(&d.name), &tmp)?;
                std::fs::rename(&tmp, &z)?;
            }
            None => kern::lernmodell::datei_holen(&d.url, &z, &d.summe, &|da, _| melden(app, "modelle", &titel, fertig + da, gesamt))?,
        }
        fertig += std::fs::metadata(&z)?.len();
        melden(app, "modelle", &titel, fertig, gesamt);
    }
    Ok(())
}

#[tauri::command(async)]
fn modell_laden(app: AppHandle, name: String) {
    std::thread::spawn(move || {
        let e = Einstellungen::laden();
        match modell_holen(&app, &e.modelle(), &name, e.grafikkarte && !grafikkarten().is_empty()) {
            Ok(()) => melden(&app, "modell_fertig", &name, 1, 1),
            Err(x) => {
                let _ = app.emit("fehler", format!("{name}: {x}"));
            }
        }
    });
}

/// Fetches a learning model and the program that runs it.
#[tauri::command(async)]
fn lernmodell_laden(app: AppHandle, name: String) {
    std::thread::spawn(move || {
        let zeigen = |fertig: u64, gesamt: u64| melden(&app, "lernmodell", &name, fertig, gesamt);
        match kern::lernmodell::holen(&Einstellungen::laden().modelle(), &name, &zeigen) {
            Ok(()) => melden(&app, "lernmodell_fertig", &name, 1, 1),
            Err(x) => {
                let _ = app.emit("fehler", x.to_string());
            }
        }
    });
}

#[tauri::command(async)]
fn lernmodell_loeschen(name: String) -> Result<(), String> {
    let e = Einstellungen::laden();
    if e.lern_modell == name && [&e.lernen, &e.verdichten].iter().any(|w| *w == kern::lernmodell::EIGEN) {
        return Err("Dieses Modell ist gerade in Benutzung.".into());
    }
    kern::lernmodell::loeschen(&e.modelle(), &name).map_err(f)
}

/// Takes over an own model folder (tokenizer.json + model.onnx or model.safetensors).
#[tauri::command(async)]
fn modell_eigen(pfad: String) -> Result<String, String> {
    let q = PathBuf::from(&pfad);
    modell_art(&q).ok_or("Im Ordner fehlt tokenizer.json oder das Netz (model.onnx, onnx/model.onnx oder model.safetensors).")?;
    let name = q.file_name().ok_or("kein Ordnername")?.to_string_lossy().to_string();
    let ziel = Einstellungen::laden().modelle().join(&name);
    // the files at the top, plus the two subfolders a Hugging Face model keeps its network and pooling in
    for unter in ["", "onnx", "1_Pooling"] {
        let Ok(rd) = std::fs::read_dir(q.join(unter)) else { continue };
        std::fs::create_dir_all(ziel.join(unter)).map_err(f)?;
        for d in rd.flatten().filter(|d| d.path().is_file()) {
            std::fs::copy(d.path(), ziel.join(unter).join(d.file_name())).map_err(f)?;
        }
    }
    Ok(name)
}

/// Other coding assistants on this computer and whether they use the memory.
#[tauri::command(async)]
fn werkzeuge_stand() -> Value {
    json!({"liste": kern::anbinden::stand(&kern::anbinden::Orte::echt()), "schnipsel": kern::anbinden::schnipsel()})
}

/// Connects one assistant (or takes our entry out of its files again).
#[tauri::command(async)]
fn werkzeug_setzen(id: String, an: bool, hooks: bool, hinweis: bool) -> Result<Value, String> {
    let orte = kern::anbinden::Orte::echt();
    kern::anbinden::setzen(&orte, &id, an, hooks, hinweis).map_err(f)?;
    Ok(kern::anbinden::stand(&orte))
}

/// Protects an access key the user typed, for the settings file (never stored readable).
#[tauri::command]
fn schluessel_schuetzen(klar: String) -> String {
    pfade::schuetzen(klar.trim())
}

#[tauri::command(async)]
fn modell_loeschen(name: String) -> Result<(), String> {
    let e = Einstellungen::laden();
    if e.suchmodell == name || (e.sortiert() && e.sortierer == name) {
        return Err("Dieses Modell ist gerade in Benutzung.".into());
    }
    std::fs::remove_dir_all(e.modelle().join(name)).map_err(f)
}

fn modelle_liste(e: &Einstellungen) -> Vec<Value> {
    let ordner = e.modelle();
    let gpu = e.grafikkarte;
    // the catalogue first (with its texts), then own folders the user added
    let mut liste: Vec<Value> = katalog::alle()
        .iter()
        .map(|k| {
            let p = ordner.join(k.name);
            let mut v = serde_json::to_value(k).unwrap_or_default();
            v["da"] = (k.name.is_empty() || modell_da(&ordner, k.name, gpu)).into();
            v["art"] = modell_art(&p).into();
            v["mb"] = (!k.name.is_empty() && p.is_dir()).then(|| groesse(&p) / 1_000_000).into();
            v["bekannt"] = true.into();
            v
        })
        .collect();
    if let Ok(rd) = std::fs::read_dir(&ordner) {
        for d in rd.flatten() {
            let n = d.file_name().to_string_lossy().to_string();
            if d.path().is_dir() && katalog::eintrag(&n).is_none() && modell_art(&d.path()).is_some() {
                liste.push(json!({"name": n, "titel": n, "rolle": "suche", "da": true, "art": modell_art(&d.path()),
                    "mb": groesse(&d.path()) / 1_000_000, "bekannt": false}));
            }
        }
    }
    liste
}

// --- settings --------------------------------------------------------------------------

fn alte_db(e: &Einstellungen) -> Option<PathBuf> {
    e.notizen.as_ref().map(|n| n.join(".gedaechtnis").join("gedaechtnis.db")).filter(|p| p.is_file())
}

#[cfg(windows)]
fn autostart_an() -> bool {
    winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER)
        .open_subkey(AUTOSTART_SCHLUESSEL)
        .and_then(|k| k.get_value::<String, _>("Neurogram"))
        .is_ok()
}

#[cfg(windows)]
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

#[cfg(not(windows))]
fn autostart_an() -> bool {
    pfade::autostart_datei().is_file()
}

#[cfg(not(windows))]
fn autostart_setzen(an: bool) -> anyhow::Result<()> {
    let datei = pfade::autostart_datei();
    if !an {
        let _ = std::fs::remove_file(&datei);
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    let exe = exe.to_string_lossy();
    let text = if cfg!(target_os = "macos") {
        let x = exe.replace('&', "&amp;").replace('<', "&lt;");
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n<key>Label</key><string>app.neurogram.desktop</string>\n<key>ProgramArguments</key><array><string>{x}</string><string>--hintergrund</string></array>\n<key>RunAtLoad</key><true/>\n</dict></plist>\n"
        )
    } else {
        format!("[Desktop Entry]\nType=Application\nName=Neurogram\nExec=\"{}\" --hintergrund\nX-GNOME-Autostart-enabled=true\n", exe.replace('"', "\\\""))
    };
    if let Some(o) = datei.parent() {
        std::fs::create_dir_all(o)?;
    }
    std::fs::write(&datei, text)?;
    Ok(())
}

/// Registers the .ng file type for this user: a double click opens the file in the reader.
#[cfg(windows)]
fn endung_eintragen() -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let befehl = format!("\"{}\" \"%1\"", exe.display());
    let (k, _) = hkcu.create_subkey(r"Software\Classes\Neurogram.Wissen\shell\open\command")?;
    if k.get_value::<String, _>("").ok().as_deref() == Some(befehl.as_str()) {
        return Ok(());
    }
    k.set_value("", &befehl)?;
    let (k, _) = hkcu.create_subkey(r"Software\Classes\Neurogram.Wissen")?;
    k.set_value("", &"Neurogram-Wissensdatei")?;
    let (k, _) = hkcu.create_subkey(r"Software\Classes\Neurogram.Wissen\DefaultIcon")?;
    k.set_value("", &format!("\"{}\",0", exe.display()))?;
    let (k, _) = hkcu.create_subkey(r"Software\Classes\.ng")?;
    k.set_value("", &"Neurogram.Wissen")?;
    Ok(())
}

/// So that typing `neurogram -graph` works: in a terminal through a small file in the folder for
/// app commands, which Windows has on every account's search path; in "Run" (Win+R) through the
/// list of programs. Both only for this account, and both go when Neurogram is removed.
#[cfg(windows)]
fn befehl_eintragen() -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
    let (k, _) = hkcu.create_subkey(r"Software\Microsoft\Windows\CurrentVersion\App Paths\neurogram.exe")?;
    k.set_value("", &exe.display().to_string())?;
    let Some(datei) = dirs::data_local_dir().map(|d| pfade::befehl_datei(&d)) else { return Ok(()) };
    // a file of the same name that somebody else put there stays
    if datei.parent().is_some_and(Path::is_dir) && (!datei.exists() || pfade::befehl_ist_unser(&datei)) {
        std::fs::write(&datei, format!("@rem {}\r\n@start \"\" \"{}\" %*\r\n", pfade::BEFEHL_MARKE, exe.display()))?;
    }
    Ok(())
}

/// Elsewhere the package puts the program on the search path (Linux), or the README says how (Mac).
#[cfg(not(windows))]
fn befehl_eintragen() -> anyhow::Result<()> {
    Ok(())
}

/// Elsewhere the package itself declares the file type.
#[cfg(not(windows))]
fn endung_eintragen() -> anyhow::Result<()> {
    Ok(())
}

fn installiert_fuer() -> &'static str {
    let p = pfade::programm().to_string_lossy().to_lowercase();
    if p.contains("program files") || p.starts_with("/usr/") || p.starts_with("/applications/") {
        "alle"
    } else if p.contains("appdata") || p.contains("/applications/") {
        "benutzer"
    } else {
        "entwicklung"
    }
}

#[tauri::command(async)]
fn lage() -> Value {
    let e = Einstellungen::laden();
    let notizen = e.notizen.as_ref().filter(|n| n.is_dir()).map(|n| md_zahl(n));
    let gespraeche = |codex: bool| {
        let (ordner, zahl, bytes) = kern::ki::verlauf_zahl(codex);
        json!({"ordner": ordner, "zahl": zahl, "mb": bytes / 1_000_000})
    };
    let (claude, codex) = (gespraeche(false), gespraeche(true));
    json!({
        "einstellungen": e,
        "benutzer": std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default(),
        "system": std::env::consts::OS,
        "programm": pfade::programm(),
        "installiert_fuer": installiert_fuer(),
        "daten": pfade::daten(),
        "datenbank": e.datenbank(),
        "datenbank_mb": std::fs::metadata(e.datenbank()).map(|m| m.len() / 1_000_000).ok(),
        "modelle_ordner": e.modelle(),
        "modelle": modelle_liste(&e),
        "lernmodelle": kern::lernmodell::liste(&e.modelle()),
        "lern_vorschlag": kern::lernmodell::vorschlag(rechner().karten.first().filter(|_| e.grafikkarte).map_or(0, |k| k.1)),
        "grafikkarten": grafikkarten(),
        "grafikspeicher_mb": rechner().karten.first().map(|k| k.1).filter(|m| *m > 0),
        "arbeitsspeicher_mb": Some(rechner().ram_mb).filter(|m| *m > 0),
        "notizen_zahl": notizen.map(|n| n.0),
        "notizen_mb": notizen.map(|n| n.1 / 1_000_000),
        "verlaeufe": {"claude": claude, "codex": codex},
        "kis": kern::ki::liste(),
        "alte_db": alte_db(&e),
        "autostart": autostart_an(),
        "claude_da": kern::claude::da(),
        "version": client::VERSION,
    })
}

#[tauri::command(async)]
fn ordner_zahl(pfad: String) -> Value {
    let (n, b) = md_zahl(Path::new(&pfad));
    json!({"zahl": n, "mb": b / 1_000_000})
}

fn ngr(args: &[&str]) -> anyhow::Result<String> {
    let mut c = std::process::Command::new(pfade::programm().join(if cfg!(windows) { "ngr.exe" } else { "ngr" }));
    c.args(args);
    ohne_fenster(&mut c);
    let o = c.output()?;
    if !o.status.success() {
        anyhow::bail!("{}", String::from_utf8_lossy(&o.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Settings the running service reads only when it starts.
const DIENST_FELDER: [&str; 30] = [
    "leistung", "server", "wissen_ort", "such_anbieter", "sortierer", "einblenden_sparsam", "notizen", "verlaeufe", "verlaeufe_codex", "grafikkarte", "modelle", "datenbank", "chat_ordner", "suchmodell", "nachsortieren",
    "modell_halten_min", "modell_laden", "halten_werkzeug", "frei_vollbild", "spiele_discord", "frei_programme", "rang_nutzung", "lernen", "verdichten", "helfer_claude", "helfer_codex", "lern_modell", "lokal_adresse", "lokal_modell", "ruhe_min",
];

fn dienst_neu() {
    if client::laeuft() {
        client::beenden(false, Duration::from_secs(10));
    }
    client::sicher_starten(Duration::from_secs(180));
}

/// Applies changed fields; restarts the service if it needs them.
fn uebernehmen(neu: &Value) -> anyhow::Result<bool> {
    let alt = Einstellungen::laden();
    let mut v = serde_json::to_value(&alt)?;
    for (k, w) in neu.as_object().into_iter().flatten() {
        v[k] = w.clone();
    }
    let e: Einstellungen = serde_json::from_value(v.clone())?;
    let alt_v = serde_json::to_value(&alt)?;
    let neustart = alt.eingerichtet && DIENST_FELDER.iter().any(|k| alt_v[k] != v[k]);
    e.speichern()?;
    if alt.claude != e.claude {
        ngr(&["claude", if e.claude { "ein" } else { "aus" }])?;
    }
    if alt.autostart != e.autostart {
        autostart_setzen(e.autostart)?;
    }
    Ok(neustart)
}

#[tauri::command(async)]
fn einstellungen_speichern(neu: Value) -> Result<bool, String> {
    let neustart = uebernehmen(&neu).map_err(f)?;
    if neustart {
        std::thread::spawn(dienst_neu);
    } else if neu.get("suche").is_some() && client::laeuft() {
        // fine values of the search: the running service takes them over at once
        let _ = client::anfrage("/fein", &json!({"suche": Einstellungen::laden().suche}), Duration::from_secs(5));
    }
    Ok(neustart)
}

/// The language of windows and menu: "auto" follows the system.
#[tauri::command]
fn sprache_setzen(app: AppHandle, code: String) -> Result<(), String> {
    if code != "auto" && !sprache::vorhanden(&app).contains(&code) {
        return Err(format!("unknown language: {code}"));
    }
    uebernehmen(&json!({ "sprache": code })).map_err(f)?;
    sprache::laden(&app);
    sprache::anwenden(&app);
    Ok(())
}

/// The look of the windows: "dunkel", "hell" or "auto". Open windows follow at once.
#[tauri::command]
fn thema_setzen(app: AppHandle, thema: String) -> Result<(), String> {
    if !["dunkel", "hell", "auto"].contains(&thema.as_str()) {
        return Err(format!("unknown look: {thema}"));
    }
    uebernehmen(&json!({ "thema": thema })).map_err(f)?;
    for w in app.webview_windows().values() {
        rahmen_thema(w, &thema);
    }
    let _ = app.emit("thema", &thema);
    Ok(())
}

/// The design of the windows. Open windows follow at once; one the pages do not know shows as the standard.
#[tauri::command]
fn design_setzen(app: AppHandle, design: String) -> Result<(), String> {
    if design.is_empty() || design.len() > 32 || !design.bytes().all(|b| b.is_ascii_lowercase()) {
        return Err(format!("unknown design: {design}"));
    }
    uebernehmen(&json!({ "design": design })).map_err(f)?;
    let _ = app.emit("design", &design);
    Ok(())
}

/// The title bar the system draws follows the chosen look.
fn rahmen_thema(w: &tauri::WebviewWindow, thema: &str) {
    let _ = w.set_theme(match thema {
        "hell" => Some(tauri::Theme::Light),
        "auto" => None,
        _ => Some(tauri::Theme::Dark),
    });
}

/// What switching the place of the knowledge would touch (for the explaining dialog).
#[tauri::command(async)]
fn umstieg_stand() -> Result<Value, String> {
    let mut v = client::anfrage("/umstieg", &json!({}), Duration::from_secs(120)).map_err(f)?;
    v["claude_md"] = kern::claude::anweisung_stand();
    Ok(v)
}

#[derive(Deserialize)]
struct Umstieg {
    /// "datenbank" or "notizen".
    ziel: String,
    /// Exchange (or bring back) CLAUDE.md.
    claude_md: bool,
    /// Going back: write notes changed in the knowledge file into the notes folder.
    #[serde(default)]
    zurueckschreiben: bool,
}

/// Makes the knowledge file the original (or the notes folder again). Returns what was done.
#[tauri::command(async)]
fn umstieg(wahl: Umstieg) -> Result<Value, String> {
    let e = Einstellungen::laden();
    let mut geschrieben = 0;
    if wahl.ziel == "datenbank" {
        // read the folder once more, so the file holds the latest state of every note
        client::anfrage("/import", &json!({}), Duration::from_secs(7200)).map_err(f)?;
        // a CLAUDE.md of ours now tells Claude that the database is the original
        kern::claude::anweisung_anpassen(true).map_err(f)?;
    } else if wahl.ziel == "notizen" {
        if wahl.zurueckschreiben {
            let n = e.notizen.as_ref().filter(|n| n.is_dir()).ok_or("Der Notizen-Ordner ist nicht erreichbar.")?;
            let r = client::anfrage("/ausgeben", &json!({"ordner": n, "alle": false}), Duration::from_secs(600)).map_err(f)?;
            geschrieben = r["geschrieben"].as_u64().unwrap_or(0);
        }
        if wahl.claude_md {
            kern::regeln::zurueck(&kern::anbinden::Orte::echt(), "claude").map_err(f)?;
        } else {
            kern::claude::anweisung_anpassen(false).map_err(f)?;
        }
    } else {
        return Err("unbekanntes Ziel".into());
    }
    if uebernehmen(&json!({"wissen_ort": wahl.ziel})).map_err(f)? {
        std::thread::spawn(dienst_neu);
    }
    Ok(json!({"geschrieben": geschrieben}))
}

/// The user's instruction files (CLAUDE.md, AGENTS.md, GEMINI.md) taken apart, each piece with
/// a suggestion where it should go.
#[tauri::command(async)]
fn regeln_stand() -> Result<Value, String> {
    let e = Einstellungen::laden();
    let k = client::anfrage("/kern", &json!({}), Duration::from_secs(20)).map_err(f)?;
    let eigen: Vec<String> = k["teile"]
        .as_array()
        .and_then(|t| t.iter().find(|t| t["name"] == "eigen"))
        .and_then(|t| t["zeilen"].as_array())
        .map(|z| z.iter().filter_map(|z| z.as_str().map(String::from)).collect())
        .unwrap_or_default();
    let belegt: usize = eigen.iter().map(|z| z.chars().count()).sum();
    // lines taken over may fill up to 60 % of the core; learned wishes and the map keep the rest
    let platz = (e.kern_token as usize * 4 * 6 / 10).saturating_sub(belegt);
    let mut v = kern::regeln::stand(&kern::anbinden::Orte::echt(), &eigen, platz);
    v["kern_token"] = e.kern_token.into();
    Ok(v)
}

#[derive(Deserialize)]
struct RegelWahl {
    /// Every piece with the place the user chose for it ("kern", "notiz", "weg", "da").
    stuecke: Vec<kern::regeln::Stueck>,
    /// The ids of the files whose text gives way to the short note about Neurogram.
    #[serde(default)]
    ersetzen: Vec<String>,
}

/// Saves the pieces (core lines, notes) and only then replaces the files: if saving fails,
/// the files are still the user's.
#[tauri::command(async)]
fn regeln_uebernehmen(wahl: RegelWahl) -> Result<Value, String> {
    let orte = kern::anbinden::Orte::echt();
    let mut zeilen = 0;
    for s in wahl.stuecke.iter().filter(|s| s.art == "kern" && !s.text.trim().is_empty()) {
        client::anfrage("/merken", &json!({"text": s.text.trim(), "kern": true}), Duration::from_secs(30)).map_err(f)?;
        zeilen += 1;
    }
    let notizen = kern::regeln::notizen(&orte, &wahl.stuecke);
    for (titel, text, datei) in &notizen {
        client::anfrage("/merken", &json!({"titel": titel, "text": text, "bereich": "Regeln", "herkunft": datei}), Duration::from_secs(60)).map_err(f)?;
    }
    let datenbank = Einstellungen::laden().in_datenbank();
    for id in &wahl.ersetzen {
        // an assistant that is not connected keeps its file: our note would point at tools it does not have
        if !kern::regeln::verbunden(&orte, id) {
            continue;
        }
        kern::regeln::ersetzen(&orte, id, datenbank).map_err(f)?;
    }
    Ok(json!({"kern": zeilen, "notizen": notizen.len(), "ersetzt": wahl.ersetzen.len()}))
}

/// One earlier instruction file comes back.
#[tauri::command(async)]
fn regeln_zurueck(id: String) -> Result<Value, String> {
    kern::regeln::zurueck(&kern::anbinden::Orte::echt(), &id).map_err(f)?;
    regeln_stand()
}

/// The daily copy of the knowledge file: the folder, the newest copy and how many there are.
#[tauri::command]
fn sicherung_stand() -> Value {
    kern::sichern::stand(Einstellungen::laden().sicherung_ordner.as_deref())
}

/// Writes today's copy now.
#[tauri::command(async)]
fn sicherung_jetzt() -> Result<Value, String> {
    client::anfrage("/sichern", &json!({}), Duration::from_secs(1800)).map_err(f)
}

/// What the last look at GitHub found, and whether this system can install an update itself.
#[tauri::command]
fn update_stand() -> Value {
    json!({"stand": aktuell::stand(), "kann": cfg!(windows)})
}

#[tauri::command(async)]
fn update_suchen(app: AppHandle) -> Result<Value, String> {
    let s = aktuell::suchen(client::VERSION).map_err(f)?;
    update_zeigen(&app, &s);
    Ok(s)
}

/// The settings window was opened: look for a newer version, as long as the user leaves it on.
/// The page hears when the look begins and what came out of it.
fn update_beim_oeffnen(app: &AppHandle) {
    static LAEUFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let e = Einstellungen::laden();
    if !e.updates || !e.eingerichtet || std::env::var_os("NEUROGRAM_DATEN").is_some() || LAEUFT.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let _ = app.emit_to("haupt", "update-suche", json!({"sucht": true}));
        let stand = aktuell::suchen(client::VERSION).ok();
        if let Some(s) = &stand {
            update_zeigen(&app, s);
        }
        LAEUFT.store(false, std::sync::atomic::Ordering::SeqCst);
        let _ = app.emit_to("haupt", "update-suche", json!({"sucht": false, "stand": stand}));
    });
}

/// A newer version shows in the tray icon's tooltip, so it is seen without opening a window.
fn update_zeigen(app: &AppHandle, stand: &Value) {
    if let Some(t) = app.tray_by_id("neurogram") {
        let text = match stand["dort"].as_str().filter(|_| stand["neu"] == true) {
            Some(v) => format!("Neurogram · {}", sprache::t("Version {0} ist da").replace("{0}", v)),
            None => "Neurogram".to_string(),
        };
        let _ = t.set_tooltip(Some(text));
    }
}

/// Fetches the installer, checks it and hands over to it. The program ends a moment later.
#[tauri::command(async)]
fn update_installieren(app: AppHandle) -> Result<(), String> {
    let datei = aktuell::laden(&|da, gesamt| {
        let _ = app.emit("update", json!({"da": da, "gesamt": gesamt}));
    })
    .map_err(f)?;
    aktuell::installieren(&datei).map_err(f)?;
    // make room for the installer: the script stops the service, the windows close here
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(1500));
        ende::verlassen(&app);
    });
    Ok(())
}

#[tauri::command]
fn update_seite() {
    aktuell::seite_oeffnen();
}

/// The whole knowledge as Markdown files into a folder the user chose.
#[tauri::command(async)]
fn ausgeben(ordner: String) -> Result<u64, String> {
    let r = client::anfrage("/ausgeben", &json!({"ordner": ordner, "alle": true}), Duration::from_secs(1800)).map_err(f)?;
    Ok(r["geschrieben"].as_u64().unwrap_or(0))
}

#[derive(Deserialize)]
struct Auswahl {
    einstellungen: Value,
    uebernehmen: bool,
    /// The assistants besides Claude Code to be connected (ids of kern::anbinden), all others are not.
    /// None: the page could not list them, so they stay as they are.
    #[serde(default)]
    verbinden: Option<Vec<String>>,
}

fn einrichten_ablauf(app: &AppHandle, a: Auswahl) -> anyhow::Result<()> {
    uebernehmen(&a.einstellungen)?;
    let mut e = Einstellungen::laden();
    e.grafikkarte = e.grafikkarte && !grafikkarten().is_empty();
    e.speichern()?;
    if !e.suchmodell.is_empty() {
        melden(app, "modelle", "Suchmodell prüfen", 0, 1);
        modell_holen(app, &e.modelle(), &e.suchmodell.clone(), e.grafikkarte)?;
        if e.sortiert() {
            modell_holen(app, &e.modelle(), &e.sortierer.clone(), e.grafikkarte)?;
        }
    }
    melden(app, "modelle", "Fertig", 1, 1);
    if a.uebernehmen {
        if let Some(db) = alte_db(&e) {
            ngr(&["uebernehmen", &db.to_string_lossy()])?;
        }
    }
    melden(app, "verbinden", "", 0, 1);
    ngr(&["claude", if e.claude { "ein" } else { "aus" }])?;
    if let Some(gewollt) = &a.verbinden {
        let orte = kern::anbinden::Orte::echt();
        for w in kern::anbinden::stand(&orte).as_array().into_iter().flatten() {
            let id = w["id"].as_str().unwrap_or("");
            let an = gewollt.iter().any(|g| g == id);
            if an == (w["verbunden"] == true) {
                continue;
            }
            // one unreadable settings file must not stop the setup; the last page names what is missing
            if let Err(x) = kern::anbinden::setzen(&orte, id, an, an, false) {
                pfade::melden(&format!("{id}: {x:#}"));
            }
        }
    }
    autostart_setzen(e.autostart)?;
    melden(app, "verbinden", "Fertig", 1, 1);
    e.eingerichtet = true;
    e.speichern()?;
    // The service reads the knowledge and computes the vectors; the window follows its progress.
    melden(app, "dienst", "Dienst starten", 0, 1);
    client::einschalten();
    if client::laeuft() {
        client::beenden(false, Duration::from_secs(10));
    }
    if !client::sicher_starten(Duration::from_secs(180)) {
        anyhow::bail!("Der Dienst startet nicht. Details in {}", pfade::protokoll().display());
    }
    melden(app, "dienst", "Läuft", 1, 1);
    Ok(())
}

#[tauri::command(async)]
fn einrichten(app: AppHandle, auswahl: Auswahl) {
    std::thread::spawn(move || {
        let _arbeit = ende::Arbeit::neu();
        if let Err(e) = einrichten_ablauf(&app, auswahl) {
            let _ = app.emit("fehler", e.to_string());
        }
    });
}

// --- service ---------------------------------------------------------------------------

#[tauri::command(async)]
fn status() -> Value {
    client::anfrage("/status", &json!({}), Duration::from_secs(3)).unwrap_or_else(|_| json!({"aus": true}))
}

#[tauri::command(async)]
async fn dienst(pfad: String, daten: Value) -> Result<Value, String> {
    // every path the windows call has to stand here; a test in the core compares both sides
    if !["/suche", "/karten", "/lernkosten", "/zuruecknehmen", "/helfer", "/import", "/anbieter_pruefen", "/anbieter_modelle", "/lesen", "/server_pruefen", "/verlauf", "/kern", "/merksatz", "/hochladen"].contains(&pfad.as_str()) {
        return Err("nicht erlaubt".into());
    }
    tauri::async_runtime::spawn_blocking(move || client::anfrage(&pfad, &daten, Duration::from_secs(600)).map_err(f)).await.map_err(f)?
}

/// Whether the user is signed in to this assistant; null = could not be found out.
#[tauri::command(async)]
async fn ki_angemeldet(id: String) -> Result<Option<bool>, String> {
    tauri::async_runtime::spawn_blocking(move || kern::ki::angemeldet(&id)).await.map_err(f)
}

/// The sign-in to an assistant, one step at a time: "start", "stand", "browser", "code", "abbrechen".
#[tauri::command(async)]
async fn ki_anmelden(schritt: String, wert: Option<String>) -> Result<Value, String> {
    use kern::ki;
    let wert = wert.unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        match schritt.as_str() {
            "start" => ki::anmelden_starten(&wert).map_err(f)?,
            "browser" => seite_oeffnen(&ki::anmelden_adresse().ok_or("Die Anmeldung wurde nicht abgeschlossen.")?),
            "code" => ki::anmelden_code(&wert).map_err(f)?,
            "abbrechen" => ki::anmelden_abbrechen(),
            _ => {}
        }
        Ok(ki::anmelden_stand())
    })
    .await
    .map_err(f)?
}

/// Opens a web page in the user's browser.
fn seite_oeffnen(adresse: &str) {
    let mut c = if cfg!(windows) {
        // not through cmd: the address holds "&"
        let mut c = std::process::Command::new("rundll32");
        c.arg("url.dll,FileProtocolHandler");
        c
    } else {
        std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" })
    };
    let _ = c.arg(adresse).spawn();
}

#[tauri::command(async)]
fn dienst_starten() {
    client::einschalten();
    std::thread::spawn(dienst_hoch);
}

fn dienst_hoch() {
    // a mark left by a start before (a version before the update never took it away) must not
    // hold up someone who opened the program or pressed the button; a second service ends at once
    if !client::laeuft() {
        client::start_fertig();
    }
    client::sicher_starten(Duration::from_secs(180));
}

#[tauri::command(async)]
fn ordner_oeffnen(pfad: String) {
    let _ = std::process::Command::new("explorer").arg(pfad).spawn();
}

// --- reading the database (reader, graph, learned list, core) -------------------------

fn db() -> Result<Connection, String> {
    kern::db::oeffnen(&Einstellungen::laden().datenbank()).map_err(f)
}

/// The user's own memory, or (reader opened by a double click on a .ng file) that file, read only.
fn db_von(datei: &Option<String>) -> Result<Connection, String> {
    let Some(d) = datei.as_deref().filter(|d| !d.is_empty()) else { return db() };
    let p = Path::new(d);
    let endung = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !p.is_file() || !matches!(endung.as_str(), "ng" | "db") {
        return Err("Keine Neurogram-Wissensdatei.".into());
    }
    let nur_lesen = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
    // A file at rest (no -wal beside it) is opened as immutable: nothing is written next to it,
    // and it also opens from a read-only share or stick. A file in use is opened the normal way.
    let mut wal = p.as_os_str().to_owned();
    wal.push("-wal");
    let con = if Path::new(&wal).exists() {
        Connection::open_with_flags(p, nur_lesen)
    } else {
        let weg = p.to_string_lossy().replace('\\', "/").replace('%', "%25").replace('#', "%23").replace('?', "%3f");
        let uri = format!("file:{}{weg}?immutable=1", if weg.starts_with('/') { "" } else { "///" });
        Connection::open_with_flags(uri, nur_lesen | rusqlite::OpenFlags::SQLITE_OPEN_URI)
    }
    .map_err(f)?;
    con.query_row("SELECT count(*) FROM quellen", [], |r| r.get::<_, i64>(0)).map_err(|_| "Die Datei ist keine Neurogram-Wissensdatei.".to_string())?;
    Ok(con)
}

/// Keyword search inside an opened .ng file (the service only knows the user's own memory).
#[tauri::command(async)]
fn datei_suche(datei: String, frage: String) -> Result<Value, String> {
    let t = std::time::Instant::now();
    let con = db_von(&Some(datei))?;
    let w: Vec<String> = frage.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 2).map(|w| format!("\"{w}\"")).collect();
    if w.is_empty() {
        return Ok(json!({"treffer": [], "ms": 0}));
    }
    let tr = zeilen(&con, "SELECT q.titel, a.ueberschrift, q.pfad, q.art, q.geaendert, substr(a.text, 1, 600) FROM abschnitte_fts f
        JOIN abschnitte a ON a.id=f.rowid JOIN quellen q ON q.id=a.quelle_id WHERE abschnitte_fts MATCH ?1
        ORDER BY bm25(abschnitte_fts, 3.0, 2.0, 1.0) LIMIT 8", [w.join(" OR ")], &["titel", "ueberschrift", "pfad", "art", "stand", "text"])?;
    Ok(json!({"treffer": tr, "ms": t.elapsed().as_millis() as u64}))
}

fn zeilen(con: &Connection, sql: &str, p: impl rusqlite::Params, felder: &[&str]) -> Result<Vec<Value>, String> {
    let mut st = con.prepare(sql).map_err(f)?;
    let v = st
        .query_map(p, |r| {
            let mut o = serde_json::Map::new();
            for (i, n) in felder.iter().enumerate() {
                let w: rusqlite::types::Value = r.get(i)?;
                o.insert(n.to_string(), match w {
                    rusqlite::types::Value::Null => Value::Null,
                    rusqlite::types::Value::Integer(x) => x.into(),
                    rusqlite::types::Value::Real(x) => x.into(),
                    rusqlite::types::Value::Text(x) => x.into(),
                    rusqlite::types::Value::Blob(_) => Value::Null,
                });
            }
            Ok(Value::Object(o))
        })
        .map_err(f)?
        .collect::<rusqlite::Result<_>>()
        .map_err(f)?;
    Ok(v)
}

#[tauri::command(async)]
fn dokumente(chats: bool, datei: Option<String>) -> Result<Vec<Value>, String> {
    let con = db_von(&datei)?;
    let sql = format!(
        "SELECT q.id, q.pfad, q.titel, q.art, q.geaendert, coalesce(n.zaehler,0) FROM quellen q LEFT JOIN nutzung n ON n.pfad=q.pfad
         {} ORDER BY q.pfad COLLATE NOCASE",
        if chats { "" } else { "WHERE q.art='wissen'" }
    );
    zeilen(&con, &sql, [], &["id", "pfad", "titel", "art", "geaendert", "genutzt"])
}

#[tauri::command(async)]
fn dokument(id: Option<i64>, titel: Option<String>, pfad: Option<String>, datei: Option<String>) -> Result<Value, String> {
    let con = db_von(&datei)?;
    // a search hit names its note by path: exact, where titles can repeat
    let id = match (id, &pfad) {
        (None, Some(p)) => con.query_row("SELECT id FROM quellen WHERE pfad=?1", [p], |r| r.get(0)).optional().map_err(f)?,
        _ => id,
    };
    let id: i64 = match (id, titel) {
        (Some(i), _) => i,
        (None, Some(t)) => match con
            .query_row("SELECT quelle_id FROM dinge WHERE name=?1 AND quelle_id IS NOT NULL", [&t], |r| r.get(0))
            .optional()
            .map_err(f)?
        {
            Some(i) => i,
            None => con
                .query_row("SELECT id FROM quellen WHERE titel=?1 COLLATE NOCASE ORDER BY art DESC LIMIT 1", [&t], |r| r.get(0))
                .optional()
                .map_err(f)?
                .ok_or("nicht gefunden")?,
        },
        _ => return Err("nichts gewählt".into()),
    };
    let mut d = zeilen(&con, "SELECT q.id, q.pfad, q.titel, q.art, q.geaendert, q.importiert, q.inhalt, coalesce(n.zaehler,0), n.zuletzt
        FROM quellen q LEFT JOIN nutzung n ON n.pfad=q.pfad WHERE q.id=?1", [id],
        &["id", "pfad", "titel", "art", "geaendert", "importiert", "inhalt", "genutzt", "zuletzt"])?
        .pop()
        .ok_or("nicht gefunden")?;
    if d["inhalt"].is_null() {
        // Stored before 0.2: put the chunks back together until the next import.
        let teile = zeilen(&con, "SELECT ueberschrift, text FROM abschnitte WHERE quelle_id=?1 ORDER BY nr", [id], &["u", "t"])?;
        let mut t = String::new();
        let mut letzte = String::new();
        for x in teile {
            let u = x["u"].as_str().unwrap_or("");
            if !u.is_empty() && u != letzte {
                t.push_str(&format!("## {u}\n\n"));
                letzte = u.to_string();
            }
            t.push_str(x["t"].as_str().unwrap_or(""));
            t.push_str("\n\n");
        }
        d["inhalt"] = t.into();
    }
    d["rueck"] = zeilen(&con, "SELECT DISTINCT q.id, q.titel FROM dinge z JOIN verbindungen v ON v.nach=z.id JOIN dinge w ON w.id=v.von
        JOIN quellen q ON q.id=w.quelle_id WHERE z.quelle_id=?1 ORDER BY q.titel", [id], &["id", "titel"])?.into();
    d["abschnitte"] = con.query_row("SELECT COUNT(*) FROM abschnitte WHERE quelle_id=?1", [id], |r| r.get::<_, i64>(0)).map_err(f)?.into();
    d["verlauf"] = zeilen(&con, "SELECT zeit, art, herkunft FROM gelernt WHERE pfad=?1 ORDER BY id DESC LIMIT 20", [d["pfad"].as_str().unwrap_or("")], &["zeit", "art", "herkunft"])?.into();
    Ok(d)
}

#[tauri::command(async)]
fn grafik_daten(datei: Option<String>) -> Result<Value, String> {
    // Like Obsidian: every file is a neuron, every [[link]] between files a fibre.
    let fremd = datei.as_deref().is_some_and(|d| !d.is_empty());
    let con = db_von(&datei)?;
    let knoten = zeilen(&con, "SELECT q.id, q.titel, q.id, q.pfad, q.geaendert, coalesce(n.zaehler,0), n.zuletzt, length(coalesce(q.inhalt,'')),
        (SELECT count(*) FROM abschnitte a WHERE a.quelle_id=q.id), q.art
        FROM quellen q LEFT JOIN nutzung n ON n.pfad=q.pfad", [], &["id", "name", "quelle", "pfad", "datum", "genutzt", "zuletzt", "laenge", "teile", "art"])?;
    let kanten = grafik_kanten(&con, !fremd)?;
    let chats = zeilen(&con, "SELECT substr(coalesce(geaendert, importiert),1,7) m, COUNT(*) FROM quellen WHERE art='chat' GROUP BY m ORDER BY m", [], &["monat", "zahl"])?;
    Ok(json!({"knoten": knoten, "kanten": kanten, "chats": chats}))
}

// Parsing every file's links takes a moment, and the window asks every 3 s: keep the result
// until a file is added, changed or removed.
static GRAFIK_KANTEN: std::sync::Mutex<Option<(String, Value)>> = std::sync::Mutex::new(None);

// Files without a single link (e.g. saved Claude Code sessions) would float alone: hang each
// one on the two notes whose meaning is closest, from the search model's section vectors.
fn aehnlich_verbinden(con: &Connection, paare: &mut std::collections::BTreeSet<(i64, i64)>) {
    let halb = |b: u16| -> f32 {
        let (s, e, m) = ((b >> 15) & 1, ((b >> 10) & 0x1f) as i32, (b & 0x3ff) as f32);
        let w = if e == 0 { m * 2f32.powi(-24) } else if e == 31 { 0.0 } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) };
        if s == 1 { -w } else { w }
    };
    let mut grad = std::collections::HashMap::<i64, usize>::new();
    for (a, b) in paare.iter() {
        *grad.entry(*a).or_default() += 1;
        *grad.entry(*b).or_default() += 1;
    }
    let Ok(mut st) = con.prepare("SELECT id, art FROM quellen") else { return };
    let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) else { return };
    let (mut lose, mut notizen) = (std::collections::HashSet::new(), std::collections::HashSet::new());
    for (id, art) in rows.flatten() {
        if art == "wissen" { notizen.insert(id); }
        if !grad.contains_key(&id) { lose.insert(id); }
    }
    if lose.is_empty() || notizen.is_empty() { return; }
    // mean vector per file (only the files we need)
    let mut mittel = std::collections::HashMap::<i64, Vec<f32>>::new();
    let ids: Vec<String> = lose.iter().chain(notizen.iter()).map(|i| i.to_string()).collect();
    let sql = format!("SELECT a.quelle_id, v.vek FROM abschnitte a JOIN vektoren v ON v.hash=a.hash WHERE a.quelle_id IN ({})", ids.join(","));
    let Ok(mut st) = con.prepare(&sql) else { return };
    let Ok(rows) = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Vec<u8>>(1)?))) else { return };
    for (q, vek) in rows.flatten() {
        if !lose.contains(&q) && !notizen.contains(&q) { continue; }
        let m = mittel.entry(q).or_insert_with(|| vec![0.0; vek.len() / 2]);
        if m.len() * 2 != vek.len() { continue; }
        for (i, c) in vek.chunks_exact(2).enumerate() { m[i] += halb(u16::from_le_bytes([c[0], c[1]])); }
    }
    for m in mittel.values_mut() {
        let l = m.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
        m.iter_mut().for_each(|x| *x /= l);
    }
    let ziele: Vec<(i64, &Vec<f32>)> = notizen.iter().filter_map(|n| mittel.get(n).map(|m| (*n, m))).collect();
    for q in &lose {
        let Some(m) = mittel.get(q) else { continue };
        let mut beste: Vec<(f32, i64)> = ziele.iter()
            .filter(|(n, z)| n != q && z.len() == m.len())
            .map(|(n, z)| (z.iter().zip(m).map(|(a, b)| a * b).sum::<f32>(), *n))
            .collect();
        beste.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, n) in beste.into_iter().take(2) {
            paare.insert((n.min(*q), n.max(*q)));
        }
    }
}

fn grafik_kanten(con: &Connection, merken: bool) -> Result<Value, String> {
    let stand: String = con
        .query_row("SELECT count(*)||'|'||coalesce(sum(mtime),0)||'|'||coalesce(max(importiert),'')||'|'||(SELECT count(*) FROM verbindungen) FROM quellen", [], |r| r.get(0))
        .map_err(f)?;
    if let Some((s, v)) = GRAFIK_KANTEN.lock().unwrap().as_ref().filter(|_| merken) {
        if *s == stand {
            return Ok(v.clone());
        }
    }
    let name = |p: &str| -> String {
        let p = p.trim().replace('\\', "/");
        let b = p.rsplit('/').next().unwrap_or("");
        b.strip_suffix(".md").unwrap_or(b).to_lowercase()
    };
    let mut st = con.prepare("SELECT id, pfad, coalesce(inhalt,'') FROM quellen").map_err(f)?;
    let dateien: Vec<(i64, String, String)> =
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(f)?.filter_map(|r| r.ok()).collect();
    let mut nach_name = std::collections::HashMap::new();
    for (id, pfad, _) in &dateien {
        nach_name.entry(name(pfad)).or_insert(*id);
    }
    let mut paare = std::collections::BTreeSet::new();
    for (id, _, text) in &dateien {
        let mut rest = text.as_str();
        while let Some(a) = rest.find("[[") {
            rest = &rest[a + 2..];
            let Some(e) = rest.find("]]") else { break };
            let ziel = rest[..e].split(['|', '#']).next().unwrap_or("");
            if let Some(&j) = nach_name.get(&name(ziel)) {
                if j != *id {
                    paare.insert((j.min(*id), j.max(*id)));
                }
            }
            rest = &rest[e + 2..];
        }
    }
    // links the memory itself found between things, mapped to their files
    let mut st = con
        .prepare("SELECT DISTINCT a.quelle_id, b.quelle_id FROM verbindungen v JOIN dinge a ON a.id=v.von JOIN dinge b ON b.id=v.nach
            WHERE a.quelle_id IS NOT NULL AND b.quelle_id IS NOT NULL AND a.quelle_id<>b.quelle_id")
        .map_err(f)?;
    for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))).map_err(f)?.flatten() {
        paare.insert((r.0.min(r.1), r.0.max(r.1)));
    }
    aehnlich_verbinden(con, &mut paare);
    let v: Value = paare.into_iter().map(|(a, b)| json!({"von": a, "nach": b})).collect();
    if merken {
        *GRAFIK_KANTEN.lock().unwrap() = Some((stand, v.clone()));
    }
    Ok(v)
}

#[tauri::command(async)]
fn gelernt() -> Result<Vec<Value>, String> {
    let con = db()?;
    // with kind, weight and origin of each entry; a file the service has not opened since the
    // update has no such table yet
    zeilen(&con, "SELECT g.id, g.zeit, g.art, g.pfad, g.titel, g.nachher, g.vorher, g.herkunft, g.zurueck, m.sorte, m.gewicht, m.wie, m.kern
        FROM gelernt g LEFT JOIN merksaetze m ON m.pfad=g.pfad WHERE g.art<>'zurueck' ORDER BY g.id DESC LIMIT 500", [],
        &["id", "zeit", "art", "pfad", "titel", "nachher", "vorher", "herkunft", "zurueck", "sorte", "gewicht", "wie", "kern"])
    .or_else(|_| zeilen(&con, "SELECT id, zeit, art, pfad, titel, nachher, vorher, herkunft, zurueck FROM gelernt WHERE art<>'zurueck' ORDER BY id DESC LIMIT 300", [],
        &["id", "zeit", "art", "pfad", "titel", "nachher", "vorher", "herkunft", "zurueck"]))
}

#[tauri::command(async)]
fn kern_liste() -> Result<Vec<Value>, String> {
    zeilen(&db()?, "SELECT id, text, angelegt FROM kern ORDER BY nr, id", [], &["id", "text", "angelegt"])
}

#[tauri::command(async)]
fn kern_speichern(texte: Vec<String>) -> Result<(), String> {
    let con = db()?;
    let j = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
    con.execute_batch("BEGIN; DELETE FROM kern;").map_err(f)?;
    for (i, t) in texte.iter().map(|t| t.trim()).filter(|t| !t.is_empty()).enumerate() {
        con.execute("INSERT INTO kern(text, nr, angelegt) VALUES (?1,?2,?3)", params![t, i as i64, j]).map_err(f)?;
    }
    con.execute_batch("COMMIT").map_err(f)
}

// --- windows ---------------------------------------------------------------------------

fn fenster(app: &AppHandle, wer: &str) {
    if let Some(w) = app.get_webview_window(wer) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    let (datei, titel, b, h) = match wer {
        "reader" => ("reader.html", sprache::t("Neurogram Reader"), 1240.0, 800.0),
        "grafik" => ("grafik.html", sprache::t("Neurogram Grafik"), 1100.0, 760.0),
        _ => return,
    };
    let w = WebviewWindowBuilder::new(app, wer, WebviewUrl::App(datei.into()))
        .title(titel)
        .inner_size(b, h)
        .min_inner_size(720.0, 480.0)
        .center()
        // the graph is nothing but the network: no title bar
        .decorations(wer != "grafik")
        .build();
    if let Ok(w) = w {
        rahmen_thema(&w, &Einstellungen::laden().thema);
        if wer == "reader" {
            reader_eigen(app, w);
        }
    }
}

/// The reader is a program of its own to the eye: own icon, own button in the taskbar.
fn reader_eigen(app: &AppHandle, w: tauri::WebviewWindow) {
    let _ = w.set_icon(tauri::image::Image::new(include_bytes!("../icons/reader-128.rgba"), 128, 128));
    let _ = app.run_on_main_thread(move || eigene_taskleiste(&w, "app.neurogram.reader"));
}

/// Gives a window its own group in the Windows taskbar, apart from the other windows of the program.
#[cfg(windows)]
fn eigene_taskleiste(w: &tauri::WebviewWindow, kennung: &str) {
    use std::ffi::c_void;
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);
    #[repr(C)]
    struct Schluessel {
        fmtid: Guid,
        pid: u32,
    }
    // PROPVARIANT holding a wide string (VT_LPWSTR)
    #[repr(C)]
    struct Variante {
        vt: u16,
        r: [u16; 3],
        zeiger: *const u16,
        rest: usize,
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHGetPropertyStoreForWindow(hwnd: *mut c_void, riid: *const Guid, ppv: *mut *mut c_void) -> i32;
    }
    let Ok(hwnd) = w.hwnd() else { return };
    // IPropertyStore and PKEY_AppUserModel_ID
    let iid = Guid(0x886d8eeb, 0x8cf2, 0x4446, [0x8d, 0x02, 0xcd, 0xba, 0x1d, 0xbd, 0xcf, 0x99]);
    let key = Schluessel { fmtid: Guid(0x9F4C2855, 0x9F79, 0x4B39, [0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3]), pid: 5 };
    let text: Vec<u16> = kennung.encode_utf16().chain(Some(0)).collect();
    let wert = Variante { vt: 31, r: [0; 3], zeiger: text.as_ptr(), rest: 0 };
    unsafe {
        let mut lager: *mut c_void = std::ptr::null_mut();
        if SHGetPropertyStoreForWindow(hwnd.0 as *mut c_void, &iid, &mut lager) < 0 || lager.is_null() {
            return;
        }
        // method table: QueryInterface, AddRef, Release, GetCount, GetAt, GetValue, SetValue, Commit
        let tafel = *(lager as *const *const [usize; 8]);
        let setzen: unsafe extern "system" fn(*mut c_void, *const Schluessel, *const Variante) -> i32 = std::mem::transmute((*tafel)[6]);
        let frei: unsafe extern "system" fn(*mut c_void) -> u32 = std::mem::transmute((*tafel)[2]);
        setzen(lager, &key, &wert);
        frei(lager);
    }
}

#[cfg(not(windows))]
fn eigene_taskleiste(_w: &tauri::WebviewWindow, _kennung: &str) {}

#[tauri::command(async)]
fn bildschirme(app: AppHandle) -> Value {
    wand::bildschirme(&app)
}

/// On or off, and the monitor choice (kept while off).
#[tauri::command(async)]
fn hintergrund_stand(app: AppHandle) -> Value {
    let w = wand::letzte();
    json!({"an": wand::stand(&app).is_some(), "ziel": w.ziel})
}

/// The system's accent colour, for a network that suits the desktop picture.
#[tauri::command]
fn akzentfarbe() -> Option<[u8; 3]> {
    wand::akzent()
}

/// Gives the memory of the search models back now; the next question loads them again.
#[tauri::command(async)]
fn speicher_frei() -> Result<bool, String> {
    let r = client::anfrage("/freigeben", &json!({}), Duration::from_secs(10)).map_err(|e| e.to_string())?;
    Ok(r["frei"].as_bool().unwrap_or(false))
}

/// Seconds without keyboard or mouse, for the wallpaper's idle look.
#[tauri::command]
fn leerlauf() -> u32 {
    wand::leerlauf()
}

#[tauri::command(async)]
fn wand_maus(app: AppHandle) -> Option<[i32; 2]> {
    wand::maus(&app)
}

#[tauri::command(async)]
fn hintergrund_bild(app: AppHandle) -> Value {
    wand::bild(&app)
}

/// `ziel` None switches the live wallpaper off (the monitor choice is kept).
#[tauri::command(async)]
fn hintergrund_setzen(app: AppHandle, ziel: Option<String>) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || wand::setzen(&a, ziel.map(|ziel| wand::Wahl { ziel, an: true })));
}

#[tauri::command(async)]
fn fenster_oeffnen(app: AppHandle, wer: String) {
    if wer == "haupt" {
        zeigen(&app);
    } else if wer == "grafik-einstellungen" {
        // the graph window with its settings panel open
        let neu = app.get_webview_window("grafik").is_none();
        fenster(&app, "grafik");
        if neu {
            // the page is still loading: it looks at this mark when it is ready
            GRAFIK_FELD.store(true, std::sync::atomic::Ordering::Relaxed);
        } else {
            let _ = app.emit_to("grafik", "einstellungen", ());
        }
    } else {
        fenster(&app, &wer);
    }
}

static GRAFIK_FELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Asked once by a freshly opened graph window: open the settings panel right away?
#[tauri::command(async)]
fn grafik_feld() -> bool {
    GRAFIK_FELD.swap(false, std::sync::atomic::Ordering::Relaxed)
}

fn zeigen(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("haupt") {
        // only a real opening counts, not bringing the open window to the front
        if !w.is_visible().unwrap_or(false) {
            update_beim_oeffnen(app);
        }
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// The windows asked for on the command line, by their inner names.
fn gewuenscht(args: &[String]) -> Vec<&'static str> {
    args.iter()
        .skip(1)
        .filter_map(|a| {
            let n = a.strip_prefix('-')?;
            match n.strip_prefix('-').unwrap_or(n).to_ascii_lowercase().as_str() {
                "settings" | "einstellungen" => Some("haupt"),
                "reader" => Some("reader"),
                "graph" | "grafik" => Some("grafik"),
                _ => None,
            }
        })
        .collect()
}

/// Reader window for a knowledge file opened by double click (not the user's own memory).
fn datei_fenster(app: &AppHandle, pfad: &Path) {
    static NR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let name = pfad.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    // percent-encode the path for the page address
    let kodiert: String = pfad.to_string_lossy().bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let w = WebviewWindowBuilder::new(app, format!("datei{}", NR.fetch_add(1, std::sync::atomic::Ordering::Relaxed)), WebviewUrl::App(format!("reader.html?datei={kodiert}").into()))
        .title(sprache::t1("{0} – Neurogram Reader", &name))
        .inner_size(1240.0, 800.0)
        .min_inner_size(720.0, 480.0)
        .center()
        .build();
    if let Ok(w) = w {
        rahmen_thema(&w, &Einstellungen::laden().thema);
        reader_eigen(app, w);
    }
}

fn aus_argumenten(app: &AppHandle, args: &[String]) -> bool {
    // a .ng file (double click in Explorer): the own memory opens the normal reader
    if let Some(p) = args.iter().skip(1).map(PathBuf::from).find(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ng") || e.eq_ignore_ascii_case("db")) && p.is_file()) {
        let eigen = Einstellungen::laden().datenbank();
        let gleich = std::fs::canonicalize(&p).ok().zip(std::fs::canonicalize(&eigen).ok()).is_some_and(|(a, b)| a == b);
        if gleich { fenster(app, "reader") } else { datei_fenster(app, &p) }
        return true;
    }
    if args.iter().any(|a| a == "--live") {
        // quick switch for a shortcut or hotkey: live wallpaper on or off
        let a = app.clone();
        let _ = app.run_on_main_thread(move || wand::umschalten(&a));
        return true;
    }
    let fenster_liste = gewuenscht(args);
    for wer in &fenster_liste {
        if *wer == "haupt" {
            zeigen(app);
        } else {
            fenster(app, wer);
        }
    }
    !fenster_liste.is_empty()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let hintergrund = args.iter().any(|a| a == "--hintergrund");
    // below another app's package the windows would remember their options in a private place
    if kern::paket::fenster_draussen(&args[1.min(args.len())..]) {
        return;
    }
    let mut bau = tauri::Builder::default();
    // a test instance with its own data folder may run next to the installed program
    if std::env::var_os("NEUROGRAM_DATEN").is_none() {
        bau = bau.plugin(tauri_plugin_single_instance::init(|app, argv, _| {
            // on a thread of its own: making a window inside this call can hang on Windows
            let app = app.clone();
            std::thread::spawn(move || {
                if !aus_argumenten(&app, &argv) && !argv.iter().any(|a| a == "--hintergrund") {
                    zeigen(&app);
                }
            });
        }));
    }
    bau.plugin(tauri_plugin_dialog::init())
        // every page learns the chosen and the system's language before its own scripts run
        .plugin(tauri::plugin::Builder::<tauri::Wry>::new("ngsprache").js_init_script(sprache::start_skript()).build())
        .invoke_handler(tauri::generate_handler![
            lage, ordner_zahl, einrichten, einstellungen_speichern, modell_laden, lernmodell_laden, lernmodell_loeschen, modell_eigen, modell_loeschen, status, dienst,
            dienst_starten, ki_angemeldet, ki_anmelden, ordner_oeffnen, dokumente, dokument, datei_suche, grafik_daten, gelernt, kern_liste, kern_speichern, fenster_oeffnen,
            bildschirme, hintergrund_stand, hintergrund_bild, hintergrund_setzen, wand_maus, grafik_feld, schluessel_schuetzen, sicherung_stand, sicherung_jetzt, update_stand, update_suchen, update_installieren, update_seite, umstieg_stand, umstieg, regeln_stand, regeln_uebernehmen, regeln_zurueck, ausgeben, werkzeuge_stand, werkzeug_setzen, thema_setzen, design_setzen, akzentfarbe, leerlauf, speicher_frei, spiel::spiel_stand, sprache_setzen,
            ende::schliessen_da, ende::schliessen, ende::ganz_beenden, ende::entfernen, ende::wissen_da
        ])
        .setup(move |app| {
            // opened by the user or by their autostart: from here on it runs again
            client::einschalten();
            ende::beobachten(app.handle());
            sprache::laden(app.handle());
            for w in app.webview_windows().values() {
                rahmen_thema(w, &Einstellungen::laden().thema);
            }
            let t = sprache::t;
            let einst = MenuItem::with_id(app, "haupt", t("Einstellungen"), true, None::<&str>)?;
            let reader = MenuItem::with_id(app, "reader", t("Reader"), true, None::<&str>)?;
            let grafik = MenuItem::with_id(app, "grafik", t("Grafik"), true, None::<&str>)?;
            let lesen = MenuItem::with_id(app, "einlesen", t("Jetzt einlesen"), true, None::<&str>)?;
            let frei = MenuItem::with_id(app, "frei", t("Speicher freigeben"), true, None::<&str>)?;
            let ende = MenuItem::with_id(app, "beenden", t(ende::MENUE), true, None::<&str>)?;
            let wand_an = CheckMenuItem::with_id(app, "wand", t("Live-Hintergrund"), true, wand::gespeichert().is_some(), None::<&str>)?;
            app.manage(sprache::Menue::default());
            *app.state::<sprache::Menue>().punkte.lock().unwrap() =
                vec![("Einstellungen", einst.clone()), ("Reader", reader.clone()), ("Grafik", grafik.clone()), ("Jetzt einlesen", lesen.clone()), ("Speicher freigeben", frei.clone()), (ende::MENUE, ende.clone())];
            *app.state::<sprache::Menue>().haken.lock().unwrap() = vec![("Live-Hintergrund", wand_an.clone())];
            sprache::anwenden(app.handle());
            // Updates are looked for whenever the settings window opens. A start without a window looks
            // once itself, for the tray icon; the lists of models and games are fetched daily.
            let griff = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(90));
                loop {
                    if Einstellungen::laden().updates && std::env::var_os("NEUROGRAM_DATEN").is_none() {
                        if aktuell::stand().is_none() {
                            if let Ok(s) = aktuell::suchen(client::VERSION) {
                                update_zeigen(&griff, &s);
                            }
                        }
                        // no harm if it fails: the lists of this build or of yesterday stay
                        let _ = kern::listen::aktualisieren();
                    }
                    let e = Einstellungen::laden();
                    if !e.spiele_discord {
                        kern::listen::discord_weg();
                    } else if cfg!(windows) && (e.frei_vollbild || e.spiel_hinweis) && std::env::var_os("NEUROGRAM_DATEN").is_none() {
                        let _ = kern::listen::discord_aktualisieren();
                    }
                    std::thread::sleep(Duration::from_secs(24 * 3600));
                }
            });
            spiel::beobachten(app.handle());
            app.manage(wand::Wand::default());
            *app.state::<wand::Wand>().schalter.lock().unwrap() = Some(wand_an.clone());
            let menue = if cfg!(windows) { Menu::with_items(app, &[&reader, &grafik, &wand_an, &einst, &lesen, &frei, &ende])? } else { Menu::with_items(app, &[&reader, &grafik, &einst, &lesen, &frei, &ende])? };
            TrayIconBuilder::with_id("neurogram")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Neurogram")
                .menu(&menue)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "haupt" => zeigen(app),
                    "reader" | "grafik" => fenster(app, ev.id.as_ref()),
                    "wand" => wand::umschalten(app),
                    "einlesen" => {
                        std::thread::spawn(|| client::anfrage("/import", &json!({}), Duration::from_secs(7200)));
                    }
                    "frei" => {
                        std::thread::spawn(|| client::anfrage("/freigeben", &json!({}), Duration::from_secs(10)));
                    }
                    "beenden" => ende::beenden(app),
                    _ => {}
                })
                .on_tray_icon_event(|t, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        fenster_oeffnen(t.app_handle().clone(), Einstellungen::laden().symbol_fenster().into());
                    }
                })
                .build(app)?;
            let e = Einstellungen::laden();
            if installiert_fuer() != "entwicklung" {
                let _ = endung_eintragen();
                let _ = befehl_eintragen();
            }
            if e.eingerichtet {
                std::thread::spawn(|| {
                    // after an update the service of the version before may still be running
                    if status()["version"].as_str().is_some_and(|v| v != client::VERSION) {
                        dienst_neu();
                    } else {
                        dienst_hoch();
                    }
                });
                wand::wiederherstellen(app.handle());
            }
            let anderes = e.eingerichtet && aus_argumenten(app.handle(), &args);
            if !anderes && (!hintergrund || !e.eingerichtet) {
                zeigen(app.handle());
            }
            Ok(())
        })
        .on_window_event(|w, ev| {
            // Closing the settings: keep running or quit, as the user wants it; reader and graph just close.
            if let WindowEvent::CloseRequested { api, .. } = ev {
                if w.label() == "haupt" {
                    api.prevent_close();
                    ende::fenster_zu(w.app_handle());
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("Neurogram konnte nicht starten")
        .run(|_, ev| {
            if let tauri::RunEvent::Exit = ev {
                ende::weg();
            }
        });
}

#[cfg(test)]
mod befehl_tests {
    use super::gewuenscht;

    fn g(a: &[&str]) -> Vec<&'static str> {
        gewuenscht(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn windows_on_the_command_line() {
        assert_eq!(g(&["neurogram", "-settings"]), ["haupt"]);
        assert_eq!(g(&["neurogram", "--Graph", "-reader"]), ["grafik", "reader"]);
        assert_eq!(g(&["neurogram", "--grafik"]), ["grafik"]);
        // the program's own path, other switches and bare words ask for nothing
        assert!(g(&["-graph"]).is_empty());
        assert!(g(&["neurogram", "graph", "--hintergrund", "---reader", "-"]).is_empty());
    }
}
