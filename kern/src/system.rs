//! What else this PC is doing: a game or a film in full screen, a coding tool, programs the
//! user named. The service gives its memory back while it is in the way and is ready again
//! when it is needed.

use crate::pfade::Einstellungen;

/// Agentic coding tools, by the name of their program (lower case, without ".exe").
pub const WERKZEUGE: [&str; 11] = ["claude", "codex", "cursor", "windsurf", "antigravity", "gemini", "opencode", "aider", "goose", "kiro", "cline"];

#[derive(Default, Clone, serde::Serialize)]
pub struct Umfeld {
    /// Coding tools that are open right now.
    pub werkzeuge: Vec<String>,
    /// Why the models should make room (None = nothing is in the way).
    pub im_weg: Option<String>,
    /// Seconds without a request before they do.
    pub frist: u64,
}

/// Program names from the user's list: "Blender.exe, cs2" -> ["blender", "cs2"].
pub fn namen(liste: &str) -> Vec<String> {
    liste
        .split([',', ';', '\n'])
        .map(|n| n.trim().to_lowercase())
        .map(|n| n.strip_suffix(".exe").map(str::to_string).unwrap_or(n))
        .filter(|n| !n.is_empty())
        .collect()
}

pub fn umfeld(e: &Einstellungen) -> Umfeld {
    let laufend = programme();
    let werkzeuge = WERKZEUGE.iter().filter(|w| laufend.iter().any(|p| p == *w)).map(|w| w.to_string()).collect();
    // A program the user named or a real game: make room soon. Anything else in full screen
    // (a film, an editor) only when nothing was asked for a good while.
    if let Some(n) = namen(&e.frei_programme).into_iter().find(|n| laufend.iter().any(|p| p == n)) {
        return Umfeld { werkzeuge, im_weg: Some(format!("„{n}“ läuft")), frist: 120 };
    }
    let (im_weg, frist) = match if e.frei_vollbild { vollbild() } else { 0 } {
        2 => (Some("ein Spiel läuft im Vollbild".to_string()), 120),
        1 => (Some("ein Programm läuft im Vollbild".to_string()), 600),
        _ => (None, 0),
    };
    Umfeld { werkzeuge, im_weg, frist }
}

/// 0 = nothing fills the screen, 1 = a program in full screen (film, presentation, borderless
/// game), 2 = a game that owns the screen (exclusive Direct3D).
#[cfg(windows)]
pub fn vollbild() -> u8 {
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHQueryUserNotificationState(zustand: *mut i32) -> i32;
    }
    let mut z = 0i32;
    if unsafe { SHQueryUserNotificationState(&mut z) } != 0 {
        return 0;
    }
    match z {
        3 => 2,
        2 | 4 => 1,
        _ => 0,
    }
}

#[cfg(not(windows))]
pub fn vollbild() -> u8 {
    0
}

/// Names of all running programs, lower case, without ".exe".
#[cfg(windows)]
pub fn programme() -> Vec<String> {
    #[repr(C)]
    struct Eintrag {
        groesse: u32,
        nutzung: u32,
        pid: u32,
        haufen: usize,
        modul: u32,
        faeden: u32,
        eltern: u32,
        rang: i32,
        merker: u32,
        name: [u16; 260],
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateToolhelp32Snapshot(art: u32, pid: u32) -> isize;
        fn Process32FirstW(bild: isize, e: *mut Eintrag) -> i32;
        fn Process32NextW(bild: isize, e: *mut Eintrag) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }
    const PROZESSE: u32 = 0x2;
    let mut liste = Vec::new();
    unsafe {
        let bild = CreateToolhelp32Snapshot(PROZESSE, 0);
        if bild == -1 {
            return liste;
        }
        let mut e: Eintrag = std::mem::zeroed();
        e.groesse = std::mem::size_of::<Eintrag>() as u32;
        let mut ok = Process32FirstW(bild, &mut e);
        while ok != 0 {
            let ende = e.name.iter().position(|&c| c == 0).unwrap_or(e.name.len());
            let n = String::from_utf16_lossy(&e.name[..ende]).to_lowercase();
            liste.push(n.strip_suffix(".exe").map(str::to_string).unwrap_or(n));
            ok = Process32NextW(bild, &mut e);
        }
        CloseHandle(bild);
    }
    liste
}

#[cfg(target_os = "linux")]
pub fn programme() -> Vec<String> {
    let Ok(ordner) = std::fs::read_dir("/proc") else { return Vec::new() };
    ordner
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()))
        .filter_map(|e| std::fs::read_to_string(e.path().join("comm")).ok())
        .map(|n| n.trim().to_lowercase())
        .collect()
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn programme() -> Vec<String> {
    let Ok(o) = std::process::Command::new("ps").args(["-axco", "comm"]).output() else { return Vec::new() };
    String::from_utf8_lossy(&o.stdout).lines().skip(1).map(|n| n.trim().to_lowercase()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namen_aus_der_liste() {
        assert_eq!(namen("Blender.exe, cs2;  \n Premiere "), ["blender", "cs2", "premiere"]);
        assert!(namen(" , ").is_empty());
    }

    #[test]
    fn eigener_prozess_wird_gefunden() {
        let ich = std::env::current_exe().unwrap().file_stem().unwrap().to_string_lossy().to_lowercase();
        let alle = programme();
        assert!(!alle.is_empty());
        // Linux cuts names to 15 characters
        assert!(alle.iter().any(|p| ich.starts_with(p.as_str()) || p.starts_with(ich.as_str())), "{ich} fehlt");
    }
}
