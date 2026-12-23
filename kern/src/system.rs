//! What else this PC is doing: a game or a film in full screen, a coding tool, programs the
//! user named. The service gives its memory back while it is in the way and is ready again
//! when it is needed.

use crate::pfade::Einstellungen;

/// Agentic coding tools, by the name of their program (lower case, without ".exe").
pub const WERKZEUGE: [&str; 11] = ["claude", "codex", "cursor", "windsurf", "antigravity", "gemini", "opencode", "aider", "goose", "kiro", "cline"];

/// The names people know these tools by.
pub fn werkzeug_name(programm: &str) -> &str {
    match programm {
        "claude" => "Claude",
        "codex" => "Codex",
        "cursor" => "Cursor",
        "windsurf" => "Windsurf",
        "antigravity" => "Antigravity",
        "gemini" => "Gemini",
        "opencode" => "OpenCode",
        "aider" => "Aider",
        "goose" => "Goose",
        "kiro" => "Kiro",
        "cline" => "Cline",
        n => n,
    }
}

#[derive(Default, Clone, Debug, PartialEq, serde::Serialize)]
pub struct Spiel {
    pub name: String,
    /// It owns the screen (exclusive Direct3D): no other window can be shown over it.
    pub allein: bool,
}

#[derive(Default, Clone, serde::Serialize)]
pub struct Umfeld {
    /// Coding tools that are open right now.
    pub werkzeuge: Vec<String>,
    /// The game that is open right now, also in a window or behind other windows.
    pub spiel: Option<Spiel>,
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
    let bild = vollbild();
    let spiel = spiel(bild, e.spiele_discord);
    let genannt = namen(&e.frei_programme).into_iter().find(|n| laufend.iter().any(|p| p == n));
    let (im_weg, frist) = im_weg(genannt, spiel.as_ref(), bild, e.frei_vollbild);
    Umfeld { werkzeuge, spiel, im_weg, frist }
}

/// A program the user named or a real game: make room soon. Anything else in full screen
/// (a film, an editor) only when nothing was asked for a good while.
fn im_weg(genannt: Option<String>, spiel: Option<&Spiel>, bild: u8, erlaubt: bool) -> (Option<String>, u64) {
    if let Some(n) = genannt {
        return (Some(format!("„{n}“ läuft")), 120);
    }
    match (spiel, bild) {
        _ if !erlaubt => (None, 0),
        (Some(s), _) => (Some(format!("„{}“ läuft", s.name)), 120),
        (None, 2) => (Some("ein Spiel läuft im Vollbild".to_string()), 120),
        (None, 1) => (Some("ein Programm läuft im Vollbild".to_string()), 600),
        _ => (None, 0),
    }
}

/// How games are recognised: `listen/spiele.json`, everything in lower case. See `listen.rs`.
pub struct Spiele {
    /// Folders game shops install into; the folder after them carries the game's name.
    pub ordner: Vec<Vec<String>>,
    /// What lies in those folders without being a game.
    pub kein_spiel: Vec<String>,
    /// Programs that other lists take for a game.
    pub kein_programm: Vec<String>,
    /// Games that lie elsewhere: the program without ".exe", with folders in front ("a/b/game")
    /// where its name alone says too little -> the game's name.
    pub programme: std::collections::BTreeMap<String, String>,
}

/// The game's name from its program, None if the list does not have it.
#[cfg_attr(not(windows), allow(dead_code))]
fn spiel_aus_liste(pfad: &str, programme: &std::collections::BTreeMap<String, String>) -> Option<String> {
    let klein = pfad.to_lowercase().replace('\\', "/");
    let klein = klein.strip_suffix(".exe").unwrap_or(&klein);
    let mut ab = Some(0);
    // the whole path first, then shorter and shorter ends of it: the most exact entry counts
    while let Some(i) = ab {
        if let Some(name) = programme.get(&klein[i..]) {
            return Some(name.clone());
        }
        ab = klein[i..].find('/').map(|n| i + n + 1);
    }
    None
}

/// Our own list first, then the folders of the shops, then what Discord knows.
#[cfg_attr(not(windows), allow(dead_code))]
fn spiel_bekannt(pfad: &str, spiele: &Spiele, discord: &std::collections::BTreeMap<String, String>) -> Option<String> {
    spiel_aus_liste(pfad, &spiele.programme).or_else(|| spiel_aus_pfad(pfad, spiele)).or_else(|| {
        let teile: Vec<String> = pfad.split(['\\', '/']).map(str::to_lowercase).collect();
        let programm = teile.last().map(|t| t.strip_suffix(".exe").unwrap_or(t).to_string()).unwrap_or_default();
        let kein = spiele.kein_programm.contains(&programm) || teile.iter().any(|t| spiele.kein_spiel.contains(t));
        if kein { None } else { spiel_aus_liste(pfad, discord) }
    })
}

/// The game's name from where its program lies, None if that is no folder for games.
#[cfg_attr(not(windows), allow(dead_code))]
fn spiel_aus_pfad(pfad: &str, spiele: &Spiele) -> Option<String> {
    let teile: Vec<&str> = pfad.split(['\\', '/']).collect();
    let klein: Vec<String> = teile.iter().map(|t| t.to_lowercase()).collect();
    for ordner in &spiele.ordner {
        let Some(i) = klein.windows(ordner.len()).position(|w| w.iter().zip(ordner).all(|(a, b)| a == b)) else { continue };
        let n = i + ordner.len();
        // the program itself has to lie below the game's folder
        if n + 1 < teile.len() && !spiele.kein_spiel.contains(&klein[n]) {
            return Some(teile[n].to_string());
        }
        return None;
    }
    None
}

/// Program name without folder and ".exe".
#[cfg_attr(not(windows), allow(dead_code))]
fn programm_name(pfad: &str) -> String {
    let n = pfad.rsplit(['\\', '/']).next().unwrap_or(pfad);
    let ab = n.len().saturating_sub(4);
    if n.is_char_boundary(ab) && n[ab..].eq_ignore_ascii_case(".exe") { n[..ab].to_string() } else { n.to_string() }
}

#[cfg(not(windows))]
fn spiel(_bild: u8, _discord: bool) -> Option<Spiel> {
    None
}

/// The game in front, or the one seen in front before as long as it keeps running: switching to
/// the browser for a moment does not end it.
#[cfg(windows)]
fn spiel(bild: u8, discord: bool) -> Option<Spiel> {
    static OFFEN: std::sync::Mutex<Option<(u32, String, String)>> = std::sync::Mutex::new(None);
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> isize;
        fn GetWindowThreadProcessId(fenster: isize, pid: *mut u32) -> u32;
    }
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut pid) };
    let vorn = programm_von(pid);
    let mut offen = OFFEN.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(p) = &vorn {
        // Windows' own list of games has other programs in it now and then: full screen has to agree
        let andere = if discord { crate::listen::spiele_discord() } else { Default::default() };
        let name = spiel_bekannt(p, &crate::listen::spiele(), &andere).or_else(|| (bild > 0 && windows_kennt_spiel(p)).then(|| programm_name(p)));
        if let Some(n) = name {
            *offen = Some((pid, p.clone(), n.clone()));
            return Some(Spiel { name: n, allein: bild == 2 });
        }
    }
    if let Some((pid, pfad, name)) = offen.clone() {
        if programm_von(pid).as_ref() == Some(&pfad) {
            return Some(Spiel { name, allein: bild == 2 });
        }
        *offen = None;
    }
    // unknown, but it owns the screen: a game for as long as it does
    if bild == 2 { vorn.map(|p| Spiel { name: programm_name(&p), allein: true }) } else { None }
}

/// Full path of a running program.
#[cfg(windows)]
fn programm_von(pid: u32) -> Option<String> {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn OpenProcess(recht: u32, erben: i32, pid: u32) -> isize;
        fn QueryFullProcessImageNameW(h: isize, art: u32, name: *mut u16, laenge: *mut u32) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }
    const NUR_ANSEHEN: u32 = 0x1000; // PROCESS_QUERY_LIMITED_INFORMATION
    if pid == 0 {
        return None;
    }
    unsafe {
        let h = OpenProcess(NUR_ANSEHEN, 0, pid);
        if h == 0 {
            return None;
        }
        let mut name = [0u16; 1024];
        let mut n = name.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, name.as_mut_ptr(), &mut n) != 0;
        CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&name[..n as usize]))
    }
}

/// Windows remembers which programs its game bar took for a game.
#[cfg(windows)]
fn windows_kennt_spiel(pfad: &str) -> bool {
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn RegOpenKeyExW(wurzel: isize, pfad: *const u16, optionen: u32, recht: u32, aus: *mut isize) -> i32;
        fn RegEnumKeyExW(k: isize, nr: u32, name: *mut u16, laenge: *mut u32, r: *mut u32, klasse: *mut u16, kl: *mut u32, zeit: *mut u64) -> i32;
        fn RegGetValueW(k: isize, unter: *const u16, wert: *const u16, arten: u32, art: *mut u32, daten: *mut u16, bytes: *mut u32) -> i32;
        fn RegCloseKey(k: isize) -> i32;
    }
    const BENUTZER: isize = 0x8000_0001u32 as i32 as isize; // HKEY_CURRENT_USER
    const LESEN: u32 = 0x20019;
    const TEXT: u32 = 2; // RRF_RT_REG_SZ
    let w = |t: &str| t.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let wert = w("MatchedExeFullPath");
    let mut da = false;
    unsafe {
        let mut k = 0isize;
        if RegOpenKeyExW(BENUTZER, w("System\\GameConfigStore\\Children").as_ptr(), 0, LESEN, &mut k) != 0 {
            return false;
        }
        for nr in 0.. {
            let mut name = [0u16; 256];
            let mut n = name.len() as u32;
            let leer = std::ptr::null_mut();
            if RegEnumKeyExW(k, nr, name.as_mut_ptr(), &mut n, leer, std::ptr::null_mut(), leer, std::ptr::null_mut()) != 0 {
                break;
            }
            let mut text = [0u16; 1024];
            let mut bytes = std::mem::size_of_val(&text) as u32;
            if RegGetValueW(k, name.as_ptr(), wert.as_ptr(), TEXT, leer, text.as_mut_ptr(), &mut bytes) == 0 {
                let ende = text.iter().position(|&c| c == 0).unwrap_or(text.len());
                if String::from_utf16_lossy(&text[..ende]).to_lowercase() == pfad.to_lowercase() {
                    da = true;
                    break;
                }
            }
        }
        RegCloseKey(k);
    }
    da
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

/// Hands memory that was freed back to the system. The C library on Linux keeps most of it
/// otherwise, and an unloaded model would still count as in use.
pub fn speicher_zurueck() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        unsafe extern "C" {
            fn malloc_trim(rest: usize) -> i32;
        }
        unsafe { malloc_trim(0) };
    }
}

/// Tells the system that this thread's work is not urgent: it may run on the economical cores
/// and at a low clock, which keeps the fan quiet. Best effort, an older system ignores it.
#[cfg(windows)]
pub fn faden_leise() {
    #[repr(C)]
    struct Drosselung {
        fassung: u32,
        maske: u32,
        zustand: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentThread() -> isize;
        fn SetThreadPriority(faden: isize, rang: i32) -> i32;
        fn SetThreadInformation(faden: isize, art: i32, daten: *const Drosselung, groesse: u32) -> i32;
    }
    const THREAD_POWER_THROTTLING: i32 = 3;
    const TEMPO: u32 = 1; // THREAD_POWER_THROTTLING_EXECUTION_SPEED
    let d = Drosselung { fassung: 1, maske: TEMPO, zustand: TEMPO };
    unsafe {
        SetThreadPriority(GetCurrentThread(), -1); // below normal
        SetThreadInformation(GetCurrentThread(), THREAD_POWER_THROTTLING, &d, std::mem::size_of::<Drosselung>() as u32);
    }
}

#[cfg(target_os = "macos")]
pub fn faden_leise() {
    unsafe extern "C" {
        fn pthread_set_qos_class_self_np(klasse: u32, rang: i32) -> i32;
    }
    unsafe { pthread_set_qos_class_self_np(0x11, 0) }; // QOS_CLASS_UTILITY
}

#[cfg(target_os = "linux")]
pub fn faden_leise() {
    unsafe extern "C" {
        fn setpriority(art: i32, wer: u32, rang: i32) -> i32;
    }
    unsafe { setpriority(0, 0, 10) }; // on Linux this means the calling thread only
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
    fn spiele_am_ordner_erkannt() {
        let liste = crate::listen::spiele();
        let n = |p: &str| spiel_aus_pfad(p, &liste);
        assert_eq!(n(r"D:\SteamLibrary\steamapps\common\Cyberpunk 2077\bin\x64\Cyberpunk2077.exe").as_deref(), Some("Cyberpunk 2077"));
        assert_eq!(n(r"C:\Program Files\Epic Games\Fortnite\FortniteGame\Fortnite.exe").as_deref(), Some("Fortnite"));
        assert_eq!(n(r"C:\Riot Games\VALORANT\live\VALORANT.exe").as_deref(), Some("VALORANT"));
        // shops, tools sold there and everything else are no games
        assert_eq!(n(r"C:\Program Files (x86)\Epic Games\Launcher\Portal\EpicGamesLauncher.exe"), None);
        assert_eq!(n(r"C:\Riot Games\Riot Client\RiotClientServices.exe"), None);
        assert_eq!(n(r"D:\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe"), None);
        assert_eq!(n(r"D:\Steam\steamapps\common\lose.exe"), None);
        assert_eq!(n(r"C:\Program Files\Mozilla Firefox\firefox.exe"), None);
        assert_eq!(programm_name(r"C:\Spiele\Doom.EXE"), "Doom");
        assert_eq!(programm_name("ü"), "ü");
    }

    #[test]
    fn spiele_am_programm_erkannt() {
        let liste = crate::listen::spiele();
        let n = |p: &str| spiel_aus_liste(p, &liste.programme);
        assert_eq!(n(r"C:\Program Files (x86)\World of Warcraft\_retail_\Wow.exe").as_deref(), Some("World of Warcraft"));
        assert_eq!(n(r"D:\Spiele\runtime\java-runtime-delta\windows-x64\java-runtime-delta\bin\javaw.exe").as_deref(), Some("Minecraft"));
        assert_eq!(n(r"C:\Users\Ü\AppData\Local\Roblox\Versions\v1\RobloxPlayerBeta.exe").as_deref(), Some("Roblox"));
        // Java alone is no game, and neither is a program whose name only ends the same way
        assert_eq!(n(r"C:\Program Files\Java\bin\javaw.exe"), None);
        assert_eq!(n(r"C:\Tools\notwow.exe"), None);
        assert_eq!(n(r"C:\Program Files\Mozilla Firefox\firefox.exe"), None);
        assert_eq!(n(""), None);
    }

    #[test]
    fn discord_ergaenzt_und_irrt_sich_manchmal() {
        let liste = crate::listen::spiele();
        let discord = [("mein spiel/spiel", "Mein Spiel"), ("wow", "Falsch"), ("bin/krita", "Krita"), ("wallpaper64", "Wallpaper")].map(|(a, b)| (a.to_string(), b.to_string())).into();
        let n = |p: &str| spiel_bekannt(p, &liste, &discord);
        assert_eq!(n(r"D:\Mein Spiel\Spiel.exe").as_deref(), Some("Mein Spiel"));
        assert_eq!(n(r"D:\Anderes\Spiel.exe"), None);
        assert_eq!(n(r"D:\WoW\Wow.exe").as_deref(), Some("World of Warcraft"));
        assert_eq!(n(r"C:\Program Files\Krita (x64)\bin\krita.exe"), None);
        assert_eq!(n(r"D:\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe"), None);
    }

    #[test]
    fn wer_im_weg_ist_und_wie_schnell() {
        let s = Spiel { name: "Doom".into(), allein: false };
        // a game in a window counts like one in full screen
        assert_eq!(im_weg(None, Some(&s), 0, true), (Some("„Doom“ läuft".into()), 120));
        assert_eq!(im_weg(None, None, 1, true).1, 600);
        assert_eq!(im_weg(None, None, 0, true), (None, 0));
        // switched off: only what the user named
        assert_eq!(im_weg(None, Some(&s), 2, false), (None, 0));
        assert_eq!(im_weg(Some("blender".into()), None, 0, false), (Some("„blender“ läuft".into()), 120));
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
