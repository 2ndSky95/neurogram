//! The small note while a game runs and a coding tool is still open: it could ask something and
//! bring the search model back onto the graphics card.
//!
//! It must not get on anyone's nerves: once per game, never with the focus, never over a game that
//! owns the screen (then it waits until the player switches out), and it leaves by itself.
use std::sync::Mutex;
use std::time::{Duration, Instant};

use kern::client;
use kern::pfade::Einstellungen;
use kern::system::werkzeug_name;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

const FENSTER: &str = "spielhinweis";
const BREITE: f64 = 380.0;
const HOEHE: f64 = 150.0;
const RAND: f64 = 16.0;
/// A game that is started again soon (crash, restart) brings no second note.
const PAUSE: Duration = Duration::from_secs(3600);

/// What the note says; the window asks for it when its page is ready.
static STAND: Mutex<Value> = Mutex::new(Value::Null);

#[tauri::command]
pub fn spiel_stand() -> Value {
    STAND.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

#[derive(Default)]
struct Merker {
    /// The game that is already dealt with.
    spiel: Option<String>,
    zuletzt: Option<Instant>,
    /// Nothing was open when the game began: whoever opens a tool later knows about it.
    offen: bool,
}

impl Merker {
    /// Is it time for the note? `allein`: the game owns the screen.
    fn soll(&mut self, spiel: Option<&str>, allein: bool, werkzeug: bool, jetzt: Instant) -> bool {
        let Some(spiel) = spiel else {
            self.spiel = None;
            return false;
        };
        if self.spiel.as_deref() != Some(spiel) {
            self.spiel = Some(spiel.to_string());
            self.offen = werkzeug && self.zuletzt.is_none_or(|z| jetzt.duration_since(z) >= PAUSE);
        }
        // closed in the meantime: nothing left to say
        self.offen &= werkzeug;
        if !self.offen || allein {
            return false;
        }
        self.offen = false;
        self.zuletzt = Some(jetzt);
        true
    }
}

/// Watches in the background for as long as the program runs.
pub fn beobachten(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let mut merker = Merker::default();
        loop {
            std::thread::sleep(Duration::from_secs(10));
            let Ok(s) = client::anfrage("/umfeld", &json!({}), Duration::from_secs(3)) else { continue };
            let u = &s["umfeld"];
            let werkzeuge: Vec<&str> = u["werkzeuge"].as_array().into_iter().flatten().filter_map(|w| w.as_str()).map(werkzeug_name).collect();
            let faellig = merker.soll(u["spiel"]["name"].as_str(), u["spiel"]["allein"] == true, !werkzeuge.is_empty(), Instant::now());
            if faellig && Einstellungen::laden().spiel_hinweis {
                *STAND.lock().unwrap_or_else(|p| p.into_inner()) =
                    json!({"spiel": u["spiel"]["name"], "werkzeuge": werkzeuge, "geladen": s["geladen"], "speicher": s["speicher"]});
                zeigen(&app);
            }
        }
    });
}

/// Bottom right on the main screen, above everything, without taking the keyboard from the game.
fn zeigen(app: &AppHandle) {
    if let Some(alt) = app.get_webview_window(FENSTER) {
        let _ = alt.destroy();
    }
    let Some(schirm) = app.primary_monitor().ok().flatten() else { return };
    let (f, platz) = (schirm.scale_factor(), schirm.work_area());
    let x = (platz.position.x as f64 + platz.size.width as f64) / f - BREITE - RAND;
    let y = (platz.position.y as f64 + platz.size.height as f64) / f - HOEHE - RAND;
    let w = WebviewWindowBuilder::new(app, FENSTER, WebviewUrl::App("spielhinweis.html".into()))
        .title("Neurogram")
        .inner_size(BREITE, HOEHE)
        .position(x, y)
        .decorations(false)
        .resizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .build();
    match w {
        // the page closes itself; should it ever hang, nothing may stay on top of the game
        Ok(w) => {
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(120));
                let _ = w.destroy();
            });
        }
        Err(f) => kern::pfade::melden(&format!("Hinweis beim Spielen nicht gezeigt: {f}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn einmal_je_spiel() {
        let (mut m, t) = (Merker::default(), Instant::now());
        assert!(!m.soll(None, false, true, t));
        assert!(m.soll(Some("Doom"), false, true, t));
        assert!(!m.soll(Some("Doom"), false, true, t));
        // started again after a crash: still quiet; an hour later it may speak again
        assert!(!m.soll(None, false, true, t));
        assert!(!m.soll(Some("Doom"), false, true, t + Duration::from_secs(300)));
        assert!(!m.soll(None, false, true, t));
        assert!(m.soll(Some("Doom"), false, true, t + PAUSE));
    }

    #[test]
    fn wartet_auf_den_wechsel_aus_dem_spiel() {
        let (mut m, t) = (Merker::default(), Instant::now());
        assert!(!m.soll(Some("Doom"), true, true, t));
        assert!(!m.soll(Some("Doom"), true, true, t));
        assert!(m.soll(Some("Doom"), false, true, t));
        // the tool was closed while the note waited
        let mut m = Merker::default();
        assert!(!m.soll(Some("Doom"), true, true, t));
        assert!(!m.soll(Some("Doom"), false, false, t));
        assert!(!m.soll(Some("Doom"), false, true, t));
    }

    #[test]
    fn schweigt_wenn_nichts_offen_war() {
        let (mut m, t) = (Merker::default(), Instant::now());
        assert!(!m.soll(Some("Doom"), false, false, t));
        // opened on purpose in the middle of the game
        assert!(!m.soll(Some("Doom"), false, true, t));
    }
}
