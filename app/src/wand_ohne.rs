//! Live wallpaper: only Windows can tuck a window behind the desktop icons. On other systems
//! the same interface answers "not available", so the rest of the program needs no special case.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Wry};

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Wahl {
    pub ziel: String,
    #[serde(default)]
    pub an: bool,
}

#[derive(Default)]
pub struct Wand {
    pub stand: Mutex<Option<Wahl>>,
    pub schalter: Mutex<Option<CheckMenuItem<Wry>>>,
}

pub fn letzte() -> Wahl {
    Wahl { ziel: "haupt".into(), an: false }
}

pub fn gespeichert() -> Option<Wahl> {
    None
}

pub fn umschalten(_: &AppHandle) {}

pub fn bildschirme(_: &AppHandle) -> Value {
    json!([])
}

pub fn stand(_: &AppHandle) -> Option<Wahl> {
    None
}

pub fn setzen(_: &AppHandle, _: Option<Wahl>) {}

pub fn abbauen(_: &AppHandle) {}

pub fn bild(_: &AppHandle) -> Value {
    Value::Null
}

pub fn wiederherstellen(_: &AppHandle) {}

pub fn maus(_: &AppHandle) -> Option<[i32; 2]> {
    None
}

/// Other systems have no accent colour to ask for here.
pub fn akzent() -> Option<[u8; 3]> {
    None
}

/// Not asked on other systems: the wallpaper is Windows only.
pub fn leerlauf() -> u32 {
    0
}
