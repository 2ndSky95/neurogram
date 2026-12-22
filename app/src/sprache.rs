//! The texts of menu and window titles in the user's language.
//!
//! The tables are the same files the pages use (`ui/sprachen/*.js`, written by `werkzeug/sprache.mjs`):
//! `quelle.js` lists the German texts, `<code>.js` holds the same list in another language.
use std::collections::HashMap;
use std::sync::RwLock;

use kern::pfade::Einstellungen;
use tauri::menu::{CheckMenuItem, MenuItem};
use tauri::{AppHandle, Manager, Wry};

#[derive(Default)]
struct Tafel {
    code: String,
    index: HashMap<String, usize>,
    hier: Vec<Option<String>>,
    englisch: Vec<Option<String>>,
}

static TAFEL: RwLock<Option<Tafel>> = RwLock::new(None);

/// Menu entries whose text follows the language.
#[derive(Default)]
pub struct Menue {
    pub punkte: std::sync::Mutex<Vec<(&'static str, MenuItem<Wry>)>>,
    pub haken: std::sync::Mutex<Vec<(&'static str, CheckMenuItem<Wry>)>>,
}

/// The JSON value behind the "=" of a generated table file.
fn wert<T: serde::de::DeserializeOwned>(app: &AppHandle, datei: &str) -> Option<T> {
    let roh = app.asset_resolver().get(format!("sprachen/{datei}"))?;
    let text = String::from_utf8_lossy(&roh.bytes).to_string();
    erster_wert(wert_text(&text)?)
}

/// The first JSON value of the text. `quelle.js` carries a second statement after the list,
/// so the rest of the file is not looked at.
fn erster_wert<T: serde::de::DeserializeOwned>(json: &str) -> Option<T> {
    serde_json::Deserializer::from_str(json).into_iter::<T>().next()?.ok()
}

/// The JSON text of a table file. A language file reads `(window.NG_SPRACHEN ||= {})["fr"] = [...]`,
/// so the value starts after `"] = "`, not after the first equals sign.
fn wert_text(text: &str) -> Option<&str> {
    let ab = text.find("\"] = ").map(|p| p + 5).or_else(|| text.find("= ").map(|p| p + 2))?;
    Some(text[ab..].trim().trim_end_matches(';'))
}

/// The languages there are, in the order of the list file.
pub fn vorhanden(app: &AppHandle) -> Vec<String> {
    wert::<serde_json::Map<String, serde_json::Value>>(app, "liste.js").map(|m| m.keys().cloned().collect()).unwrap_or_else(|| vec!["de".into()])
}

/// Reads the tables for the chosen language (again after a change).
pub fn laden(app: &AppHandle) {
    let code = kern::sprache::gewaehlt(&Einstellungen::laden().sprache, &vorhanden(app));
    let quelle: Vec<String> = wert(app, "quelle.js").unwrap_or_default();
    let tafel = Tafel {
        index: quelle.into_iter().enumerate().map(|(i, k)| (k, i)).collect(),
        hier: if code == "de" { Vec::new() } else { wert(app, &format!("{code}.js")).unwrap_or_default() },
        englisch: if code == "de" || code == "en" { Vec::new() } else { wert(app, "en.js").unwrap_or_default() },
        code,
    };
    *TAFEL.write().unwrap() = Some(tafel);
}

/// The German text in the user's language; the German text itself where there is no translation.
pub fn t(deutsch: &str) -> String {
    let wache = TAFEL.read().unwrap();
    let Some(tafel) = wache.as_ref() else { return deutsch.to_string() };
    if tafel.code == "de" {
        return deutsch.to_string();
    }
    let Some(&i) = tafel.index.get(deutsch) else { return deutsch.to_string() };
    let aus = |v: &Vec<Option<String>>| v.get(i).cloned().flatten();
    aus(&tafel.hier).or_else(|| aus(&tafel.englisch)).unwrap_or_else(|| deutsch.to_string())
}

/// Like `t`, with `{0}` replaced.
pub fn t1(deutsch: &str, wert: &str) -> String {
    t(deutsch).replace("{0}", wert)
}

/// Sets what every page reads before its own scripts run: the choice and the system's language.
pub fn start_skript() -> String {
    let e = Einstellungen::laden();
    let wahl = serde_json::to_string(&e.sprache).unwrap_or_else(|_| "\"auto\"".into());
    let system = serde_json::to_string(&kern::sprache::system()).unwrap_or_else(|_| "\"en\"".into());
    let thema = serde_json::to_string(&e.thema).unwrap_or_else(|_| "\"dunkel\"".into());
    let design = serde_json::to_string(&e.design).unwrap_or_else(|_| "\"neurogram\"".into());
    format!("window.NG_SPRACHE={wahl};window.NG_SYSTEM={system};window.NG_THEMA={thema};window.NG_DESIGN={design};")
}

/// Menu texts and the titles of the open windows in the current language.
pub fn anwenden(app: &AppHandle) {
    if let Some(m) = app.try_state::<Menue>() {
        for (k, p) in m.punkte.lock().unwrap().iter() {
            let _ = p.set_text(t(k));
        }
        for (k, p) in m.haken.lock().unwrap().iter() {
            let _ = p.set_text(t(k));
        }
    }
    for (name, titel) in [("haupt", "Neurogram Einstellungen"), ("reader", "Neurogram Reader"), ("grafik", "Neurogram Grafik")] {
        if let Some(w) = app.get_webview_window(name) {
            let _ = w.set_title(&t(titel));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{erster_wert, wert_text};

    #[test]
    fn wert_hinter_dem_richtigen_gleich() {
        let sprache = "// Generated\n(window.NG_SPRACHEN ||= {})[\"fr\"] = [\"a = b\",null];\n";
        assert_eq!(serde_json::from_str::<Vec<Option<String>>>(wert_text(sprache).unwrap()).unwrap(), vec![Some("a = b".to_string()), None]);
        let quelle = "// Generated: the German texts\nwindow.NG_QUELLE = [\"heute\"];\n";
        assert_eq!(serde_json::from_str::<Vec<String>>(wert_text(quelle).unwrap()).unwrap(), vec!["heute".to_string()]);
    }

    /// The generated files themselves: a change of their shape must not silently turn the menu German again.
    #[test]
    fn echte_tabellen_lesbar() {
        let quelle: Vec<String> = erster_wert(wert_text(include_str!("../ui/sprachen/quelle.js")).unwrap()).unwrap();
        let englisch: Vec<Option<String>> = erster_wert(wert_text(include_str!("../ui/sprachen/en.js")).unwrap()).unwrap();
        let liste: serde_json::Map<String, serde_json::Value> = erster_wert(wert_text(include_str!("../ui/sprachen/liste.js")).unwrap()).unwrap();
        assert!(quelle.len() > 900 && quelle.len() == englisch.len());
        assert!(quelle.iter().any(|t| t == "Neurogram Einstellungen"));
        assert!(liste.contains_key("de") && liste.len() >= 20);
    }

    #[test]
    fn zweite_anweisung_stoert_nicht() {
        let quelle = "// Generated\nwindow.NG_QUELLE = [\"heute\",\"a; b\"];\nwindow.NG_MUSTER = [1,2];\n";
        assert_eq!(erster_wert::<Vec<String>>(wert_text(quelle).unwrap()).unwrap(), vec!["heute".to_string(), "a; b".to_string()]);
        let sprache = "(window.NG_SPRACHEN ||= {})[\"fr\"] = [\"x\",null];\n";
        assert_eq!(erster_wert::<Vec<Option<String>>>(wert_text(sprache).unwrap()).unwrap(), vec![Some("x".to_string()), None]);
    }
}
