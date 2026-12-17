//! Neurogram windows + tray icon. The heavy work runs in the background service (ngr.exe dienst).
//!
//! Three ways in, one program:
//!   neurogram.exe            Settings (first start: setup assistant)
//!   neurogram.exe --reader   Reader: read and search the memory like notes, with the graph
//!   neurogram.exe --grafik   Graph only: watch the memory grow
//! The reader and the graph only read the database; they never change it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod wand;

use std::path::{Path, PathBuf};
use std::time::Duration;

use kern::client;
use kern::pfade::{self, Einstellungen};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

/// Release with the BGE model files (asset name = "<model>.<file>").
const MODELL_URL: &str = "https://github.com/2ndSky95/neurogram/releases/download/modelle-1";
const POTION_URL: &str = "https://huggingface.co/minishlab/potion-multilingual-128M/resolve/main";
const AUTOSTART_SCHLUESSEL: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const SORTIERER: &str = "bge-reranker-v2-m3";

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

/// Files a known model needs on this machine: (file name, download address).
fn modell_dateien(name: &str, gpu: bool) -> Option<Vec<(String, String)>> {
    match name {
        "bge-m3" | SORTIERER => {
            let netz = if gpu { "model.onnx" } else { "model_cpu.onnx" };
            Some([netz, "tokenizer.json"].iter().map(|d| (d.to_string(), format!("{MODELL_URL}/{name}.{d}"))).collect())
        }
        "potion-multilingual-128M" => {
            Some(["model.safetensors", "tokenizer.json", "config.json"].iter().map(|d| (d.to_string(), format!("{POTION_URL}/{d}"))).collect())
        }
        _ => None,
    }
}

/// What a model folder holds: "netz", "statisch" or None (incomplete).
fn modell_art(o: &Path) -> Option<&'static str> {
    if !o.join("tokenizer.json").is_file() {
        return None;
    }
    if o.join("model.safetensors").is_file() {
        Some("statisch")
    } else if o.join("model.onnx").is_file() || o.join("model_cpu.onnx").is_file() {
        Some("netz")
    } else {
        None
    }
}

fn modell_da(ordner: &Path, name: &str, gpu: bool) -> bool {
    match modell_dateien(name, gpu) {
        Some(d) => d.iter().all(|(n, _)| ordner.join(name).join(n).is_file()),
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

fn grafikkarten() -> Vec<String> {
    let mut c = std::process::Command::new("powershell");
    c.args(["-NoProfile", "-Command", "(Get-CimInstance Win32_VideoController) | % { $_.Name + '|' + $_.AdapterRAM }"]);
    ohne_fenster(&mut c);
    c.output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty() && !l.contains("Basic") && !l.contains("Virtual"))
                .map(|l| l.split('|').next().unwrap_or(l).to_string())
                .collect()
        })
        .unwrap_or_default()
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
    let lokal = modell_quelle().map(|q| q.join(name)).filter(|q| dateien.iter().all(|(n, _)| q.join(n).is_file()));
    let gesamt: u64 = match &lokal {
        Some(q) => dateien.iter().filter_map(|(n, _)| std::fs::metadata(q.join(n)).ok()).map(|m| m.len()).sum(),
        None => {
            let mut summe = 0;
            for (_, url) in &dateien {
                let r = ureq::head(url).call()?;
                summe += r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
            }
            summe
        }
    };
    let titel = format!("{} {name}", if lokal.is_some() { "Kopiert" } else { "Lädt" });
    let mut fertig = 0u64;
    for (n, url) in dateien {
        let z = ziel.join(name).join(&n);
        if z.is_file() {
            continue;
        }
        std::fs::create_dir_all(z.parent().unwrap())?;
        let tmp = z.with_extension("teil");
        let mut ein: Box<dyn std::io::Read> = match &lokal {
            Some(q) => Box::new(std::fs::File::open(q.join(&n))?),
            None => Box::new(ureq::get(&url).call()?.into_body().into_reader()),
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
            melden(app, "modelle", &titel, fertig, gesamt);
        }
        drop(aus);
        std::fs::rename(&tmp, &z)?;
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

/// Takes over an own model folder (tokenizer.json + model.onnx or model.safetensors).
#[tauri::command(async)]
fn modell_eigen(pfad: String) -> Result<String, String> {
    let q = PathBuf::from(&pfad);
    modell_art(&q).ok_or("Im Ordner fehlt tokenizer.json und model.onnx oder model.safetensors.")?;
    let name = q.file_name().ok_or("kein Ordnername")?.to_string_lossy().to_string();
    let ziel = Einstellungen::laden().modelle().join(&name);
    std::fs::create_dir_all(&ziel).map_err(f)?;
    for d in std::fs::read_dir(&q).map_err(f)?.flatten() {
        if d.path().is_file() {
            std::fs::copy(d.path(), ziel.join(d.file_name())).map_err(f)?;
        }
    }
    Ok(name)
}

#[tauri::command(async)]
fn modell_loeschen(name: String) -> Result<(), String> {
    let e = Einstellungen::laden();
    if e.suchmodell == name {
        return Err("Dieses Modell ist gerade in Benutzung.".into());
    }
    std::fs::remove_dir_all(e.modelle().join(name)).map_err(f)
}

fn modelle_liste(e: &Einstellungen) -> Vec<Value> {
    let ordner = e.modelle();
    let mut namen = vec!["bge-m3".to_string(), "potion-multilingual-128M".to_string(), SORTIERER.to_string()];
    if let Ok(rd) = std::fs::read_dir(&ordner) {
        for d in rd.flatten() {
            let n = d.file_name().to_string_lossy().to_string();
            if d.path().is_dir() && !namen.contains(&n) && modell_art(&d.path()).is_some() {
                namen.push(n);
            }
        }
    }
    let gpu = e.grafikkarte;
    namen
        .into_iter()
        .map(|n| {
            let p = ordner.join(&n);
            json!({"name": n, "da": modell_da(&ordner, &n, gpu), "art": modell_art(&p),
                   "mb": p.is_dir().then(|| groesse(&p) / 1_000_000), "bekannt": modell_dateien(&n, gpu).is_some()})
        })
        .collect()
}

// --- settings --------------------------------------------------------------------------

fn alte_db(e: &Einstellungen) -> Option<PathBuf> {
    e.notizen.as_ref().map(|n| n.join(".gedaechtnis").join("gedaechtnis.db")).filter(|p| p.is_file())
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

fn installiert_fuer() -> &'static str {
    let p = pfade::programm().to_string_lossy().to_lowercase();
    if p.contains("program files") { "alle" } else if p.contains("appdata") { "benutzer" } else { "entwicklung" }
}

#[tauri::command(async)]
fn lage() -> Value {
    let e = Einstellungen::laden();
    let notizen = e.notizen.as_ref().filter(|n| n.is_dir()).map(|n| md_zahl(n));
    let verlaeufe = dirs::home_dir().unwrap_or_default().join(".claude").join("projects");
    let chats = std::fs::read_dir(&verlaeufe).map(|r| r.flatten().filter_map(|p| std::fs::read_dir(p.path()).ok()).flatten().flatten().filter(|d| d.path().extension().is_some_and(|x| x == "jsonl")).count()).unwrap_or(0);
    json!({
        "einstellungen": e,
        "benutzer": std::env::var("USERNAME").unwrap_or_default(),
        "programm": pfade::programm(),
        "installiert_fuer": installiert_fuer(),
        "daten": pfade::daten(),
        "datenbank": e.datenbank(),
        "datenbank_mb": std::fs::metadata(e.datenbank()).map(|m| m.len() / 1_000_000).ok(),
        "modelle_ordner": e.modelle(),
        "modelle": modelle_liste(&e),
        "grafikkarten": grafikkarten(),
        "notizen_zahl": notizen.map(|n| n.0),
        "notizen_mb": notizen.map(|n| n.1 / 1_000_000),
        "verlaeufe_ordner": verlaeufe,
        "verlaeufe_zahl": chats,
        "verlaeufe_mb": verlaeufe.is_dir().then(|| groesse(&verlaeufe) / 1_000_000),
        "alte_db": alte_db(&e),
        "autostart": autostart_an(),
        "claude_da": kern::claude::claude_cli().is_some(),
        "version": client::VERSION,
    })
}

#[tauri::command(async)]
fn ordner_zahl(pfad: String) -> Value {
    let (n, b) = md_zahl(Path::new(&pfad));
    json!({"zahl": n, "mb": b / 1_000_000})
}

fn ngr(args: &[&str]) -> anyhow::Result<String> {
    let mut c = std::process::Command::new(pfade::programm().join("ngr.exe"));
    c.args(args);
    ohne_fenster(&mut c);
    let o = c.output()?;
    if !o.status.success() {
        anyhow::bail!("{}", String::from_utf8_lossy(&o.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&o.stdout).into_owned())
}

/// Settings the running service reads only when it starts.
const DIENST_FELDER: [&str; 16] = [
    "notizen", "verlaeufe", "grafikkarte", "modelle", "datenbank", "chat_ordner", "suchmodell", "nachsortieren",
    "modell_halten_min", "rang_nutzung", "lernen", "verdichten", "helfer_claude", "lokal_adresse", "lokal_modell", "ruhe_min",
];

fn dienst_neu() {
    if client::laeuft() {
        let _ = client::anfrage("/beenden", &json!({}), Duration::from_secs(5));
        std::thread::sleep(Duration::from_secs(2));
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
    }
    Ok(neustart)
}

#[derive(Deserialize)]
struct Auswahl {
    einstellungen: Value,
    uebernehmen: bool,
}

fn einrichten_ablauf(app: &AppHandle, a: Auswahl) -> anyhow::Result<()> {
    uebernehmen(&a.einstellungen)?;
    let mut e = Einstellungen::laden();
    e.grafikkarte = e.grafikkarte && !grafikkarten().is_empty();
    e.speichern()?;
    if !e.suchmodell.is_empty() {
        melden(app, "modelle", "Suchmodell prüfen", 0, 1);
        modell_holen(app, &e.modelle(), &e.suchmodell.clone(), e.grafikkarte)?;
        if e.nachsortieren {
            modell_holen(app, &e.modelle(), SORTIERER, e.grafikkarte)?;
        }
    }
    melden(app, "modelle", "Fertig", 1, 1);
    if a.uebernehmen {
        if let Some(db) = alte_db(&e) {
            ngr(&["uebernehmen", &db.to_string_lossy()])?;
        }
    }
    melden(app, "claude", "Claude Code anbinden", 0, 1);
    ngr(&["claude", if e.claude { "ein" } else { "aus" }])?;
    autostart_setzen(e.autostart)?;
    melden(app, "claude", "Fertig", 1, 1);
    e.eingerichtet = true;
    e.speichern()?;
    // The service reads the knowledge and computes the vectors; the window follows its progress.
    melden(app, "dienst", "Dienst starten", 0, 1);
    if client::laeuft() {
        let _ = client::anfrage("/beenden", &json!({}), Duration::from_secs(5));
        std::thread::sleep(Duration::from_secs(2));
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
    if !["/suche", "/karten", "/zuruecknehmen", "/helfer", "/import"].contains(&pfad.as_str()) {
        return Err("nicht erlaubt".into());
    }
    tauri::async_runtime::spawn_blocking(move || client::anfrage(&pfad, &daten, Duration::from_secs(600)).map_err(f)).await.map_err(f)?
}

#[tauri::command(async)]
fn dienst_starten() {
    std::thread::spawn(|| client::sicher_starten(Duration::from_secs(180)));
}

#[tauri::command(async)]
fn ordner_oeffnen(pfad: String) {
    let _ = std::process::Command::new("explorer").arg(pfad).spawn();
}

// --- reading the database (reader, graph, learned list, core) -------------------------

fn db() -> Result<Connection, String> {
    kern::db::oeffnen(&Einstellungen::laden().datenbank()).map_err(f)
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
fn dokumente(chats: bool) -> Result<Vec<Value>, String> {
    let con = db()?;
    let sql = format!(
        "SELECT q.id, q.pfad, q.titel, q.art, q.geaendert, coalesce(n.zaehler,0) FROM quellen q LEFT JOIN nutzung n ON n.pfad=q.pfad
         {} ORDER BY q.pfad COLLATE NOCASE",
        if chats { "" } else { "WHERE q.art='wissen'" }
    );
    zeilen(&con, &sql, [], &["id", "pfad", "titel", "art", "geaendert", "genutzt"])
}

#[tauri::command(async)]
fn dokument(id: Option<i64>, titel: Option<String>) -> Result<Value, String> {
    let con = db()?;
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
fn grafik_daten() -> Result<Value, String> {
    // Like Obsidian: every file is a neuron, every [[link]] between files a fibre.
    let con = db()?;
    let knoten = zeilen(&con, "SELECT q.id, q.titel, q.id, q.pfad, q.geaendert, coalesce(n.zaehler,0), n.zuletzt, length(coalesce(q.inhalt,'')),
        (SELECT count(*) FROM abschnitte a WHERE a.quelle_id=q.id), q.art
        FROM quellen q LEFT JOIN nutzung n ON n.pfad=q.pfad", [], &["id", "name", "quelle", "pfad", "datum", "genutzt", "zuletzt", "laenge", "teile", "art"])?;
    let kanten = grafik_kanten(&con)?;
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

fn grafik_kanten(con: &Connection) -> Result<Value, String> {
    let stand: String = con
        .query_row("SELECT count(*)||'|'||coalesce(sum(mtime),0)||'|'||coalesce(max(importiert),'')||'|'||(SELECT count(*) FROM verbindungen) FROM quellen", [], |r| r.get(0))
        .map_err(f)?;
    if let Some((s, v)) = GRAFIK_KANTEN.lock().unwrap().as_ref() {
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
    *GRAFIK_KANTEN.lock().unwrap() = Some((stand, v.clone()));
    Ok(v)
}

#[tauri::command(async)]
fn gelernt() -> Result<Vec<Value>, String> {
    zeilen(&db()?, "SELECT id, zeit, art, pfad, titel, nachher, vorher, herkunft, zurueck FROM gelernt WHERE art<>'zurueck' ORDER BY id DESC LIMIT 300", [],
        &["id", "zeit", "art", "pfad", "titel", "nachher", "vorher", "herkunft", "zurueck"])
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
        "reader" => ("reader.html", "Neurogram Reader", 1240.0, 800.0),
        "grafik" => ("grafik.html", "Neurogram Grafik", 1100.0, 760.0),
        _ => return,
    };
    let _ = WebviewWindowBuilder::new(app, wer, WebviewUrl::App(datei.into()))
        .title(titel)
        .inner_size(b, h)
        .min_inner_size(720.0, 480.0)
        .center()
        // the graph is nothing but the network: no title bar
        .decorations(wer != "grafik")
        .build();
}

#[tauri::command(async)]
fn bildschirme(app: AppHandle) -> Value {
    wand::bildschirme(&app)
}

#[tauri::command(async)]
fn hintergrund_stand(app: AppHandle) -> Option<wand::Wahl> {
    wand::stand(&app)
}

#[tauri::command(async)]
fn wand_maus(app: AppHandle) -> Option<[i32; 2]> {
    wand::maus(&app)
}

#[tauri::command(async)]
fn hintergrund_bild(app: AppHandle) -> Value {
    wand::bild(&app)
}

#[tauri::command(async)]
fn hintergrund_setzen(app: AppHandle, wand: Option<wand::Wahl>) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || wand::setzen(&a, wand));
}

#[tauri::command(async)]
fn fenster_oeffnen(app: AppHandle, wer: String) {
    if wer == "haupt" {
        zeigen(&app);
    } else {
        fenster(&app, &wer);
    }
}

fn zeigen(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("haupt") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn aus_argumenten(app: &AppHandle, args: &[String]) -> bool {
    if args.iter().any(|a| a == "--reader") {
        fenster(app, "reader");
        true
    } else if args.iter().any(|a| a == "--grafik") {
        fenster(app, "grafik");
        true
    } else {
        false
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let hintergrund = args.iter().any(|a| a == "--hintergrund");
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _| {
            if !aus_argumenten(app, &argv) && !argv.iter().any(|a| a == "--hintergrund") {
                zeigen(app);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("tapete", |_, _| wand::tapete_antwort())
        .invoke_handler(tauri::generate_handler![
            lage, ordner_zahl, einrichten, einstellungen_speichern, modell_laden, modell_eigen, modell_loeschen, status, dienst,
            dienst_starten, ordner_oeffnen, dokumente, dokument, grafik_daten, gelernt, kern_liste, kern_speichern, fenster_oeffnen,
            bildschirme, hintergrund_stand, hintergrund_bild, hintergrund_setzen, wand_maus
        ])
        .setup(move |app| {
            let einst = MenuItem::with_id(app, "haupt", "Einstellungen", true, None::<&str>)?;
            let reader = MenuItem::with_id(app, "reader", "Reader", true, None::<&str>)?;
            let grafik = MenuItem::with_id(app, "grafik", "Grafik", true, None::<&str>)?;
            let lesen = MenuItem::with_id(app, "einlesen", "Jetzt einlesen", true, None::<&str>)?;
            let ende = MenuItem::with_id(app, "beenden", "Beenden", true, None::<&str>)?;
            let wand_aus = MenuItem::with_id(app, "wand_aus", "Hintergrundbild aus", wand::gespeichert().is_some(), None::<&str>)?;
            app.manage(wand::Wand::default());
            *app.state::<wand::Wand>().aus.lock().unwrap() = Some(wand_aus.clone());
            let menue = Menu::with_items(app, &[&reader, &grafik, &einst, &wand_aus, &lesen, &ende])?;
            TrayIconBuilder::with_id("neurogram")
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Neurogram")
                .menu(&menue)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "haupt" => zeigen(app),
                    "reader" | "grafik" => fenster(app, ev.id.as_ref()),
                    "wand_aus" => wand::setzen(app, None),
                    "einlesen" => {
                        std::thread::spawn(|| client::anfrage("/import", &json!({}), Duration::from_secs(7200)));
                    }
                    "beenden" => {
                        let _ = client::anfrage("/beenden", &json!({}), Duration::from_secs(3));
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|t, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        fenster(t.app_handle(), "reader");
                    }
                })
                .build(app)?;
            let e = Einstellungen::laden();
            if e.eingerichtet {
                dienst_starten();
                wand::wiederherstellen(app.handle());
            }
            let anderes = e.eingerichtet && aus_argumenten(app.handle(), &args);
            if !anderes && (!hintergrund || !e.eingerichtet) {
                zeigen(app.handle());
            }
            Ok(())
        })
        .on_window_event(|w, ev| {
            // Closing the settings keeps Neurogram in the tray; reader and graph really close.
            if let WindowEvent::CloseRequested { api, .. } = ev {
                if w.label() == "haupt" {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("Neurogram konnte nicht starten");
}
