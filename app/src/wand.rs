//! Live wallpaper: the graph page runs in a borderless window that is tucked behind the desktop
//! icons (the "WorkerW" trick), on one monitor or spanning all of them.

use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder, Wry};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

fn ja() -> bool {
    true
}

/// The wallpaper is always the bare network: the window is transparent, so every monitor keeps
/// showing its own Windows wallpaper behind it.
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Wahl {
    /// "haupt" (primary monitor), "alle", or a monitor index as text
    pub ziel: String,
    /// off keeps the monitor choice for the next time it is switched on
    #[serde(default = "ja")]
    pub an: bool,
}

#[derive(Default)]
pub struct Wand {
    pub stand: Mutex<Option<Wahl>>,
    pub schalter: Mutex<Option<CheckMenuItem<Wry>>>,
}

fn datei() -> std::path::PathBuf {
    kern::pfade::daten().join("wand.json")
}

/// The last choice, switched on or not (a fresh install: primary monitor, off).
pub fn letzte() -> Wahl {
    std::fs::read_to_string(datei())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or(Wahl { ziel: "haupt".into(), an: false })
}

pub fn gespeichert() -> Option<Wahl> {
    Some(letzte()).filter(|w| w.an)
}

/// Tray and quick switch: on with the last monitor choice, or off.
pub fn umschalten(app: &AppHandle) {
    let neu = if stand(app).is_some() { None } else { Some(Wahl { an: true, ..letzte() }) };
    setzen(app, neu);
}

/// Physical rectangle (x, y, w, h) the wallpaper covers.
fn flaeche(app: &AppHandle, ziel: &str) -> Option<(i32, i32, i32, i32, Vec<(i32, i32, i32, i32)>)> {
    let mons = app.available_monitors().ok()?;
    let rects: Vec<_> = mons
        .iter()
        .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32))
        .collect();
    let wahl: Vec<_> = if ziel == "alle" {
        rects.clone()
    } else if ziel == "haupt" {
        let h = app.primary_monitor().ok().flatten();
        let r = h
            .map(|m| (m.position().x, m.position().y, m.size().width as i32, m.size().height as i32))
            .or_else(|| rects.iter().copied().find(|r| r.0 == 0 && r.1 == 0))
            .or(rects.first().copied())?;
        vec![r]
    } else {
        let i: usize = ziel.parse().ok()?;
        vec![*rects.get(i).or(rects.first())?]
    };
    let x0 = wahl.iter().map(|r| r.0).min()?;
    let y0 = wahl.iter().map(|r| r.1).min()?;
    let x1 = wahl.iter().map(|r| r.0 + r.2).max()?;
    let y1 = wahl.iter().map(|r| r.1 + r.3).max()?;
    Some((x0, y0, x1 - x0, y1 - y0, wahl.iter().map(|r| (r.0 - x0, r.1 - y0, r.2, r.3)).collect()))
}

pub fn bildschirme(app: &AppHandle) -> Value {
    let mons = app.available_monitors().unwrap_or_default();
    let haupt = app.primary_monitor().ok().flatten().map(|m| (m.position().x, m.position().y));
    json!(mons.iter().enumerate().map(|(i, m)| json!({
        "nr": i, "name": m.name().cloned().unwrap_or_default(), "b": m.size().width, "h": m.size().height,
        "x": m.position().x, "y": m.position().y, "haupt": haupt == Some((m.position().x, m.position().y))
    })).collect::<Vec<_>>())
}

pub fn stand(app: &AppHandle) -> Option<Wahl> {
    app.state::<Wand>().stand.lock().unwrap_or_else(|p| p.into_inner()).clone()
}

// Each wallpaper window gets a fresh label: the old one is still being torn down when a new
// choice (e.g. all monitors) builds the next one, and a reused label would be refused.
static NR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
fn fenster(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    // the newest one, in case an old one is still closing
    app.webview_windows().into_iter()
        .filter_map(|(l, w)| l.strip_prefix("wand").and_then(|n| n.parse::<usize>().ok()).map(|n| (n, w)))
        .max_by_key(|(n, _)| *n).map(|(_, w)| w)
}

/// Turn the wallpaper on (Some) or off (None); remembered for the next start.
pub fn setzen(app: &AppHandle, wahl: Option<Wahl>) {
    // the old window stays until the new one is up, so there is never a gap or a black frame
    let alt = fenster(app);
    {
        let st = app.state::<Wand>();
        *st.stand.lock().unwrap_or_else(|p| p.into_inner()) = wahl.clone();
        if let Some(m) = st.schalter.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            let _ = m.set_checked(wahl.is_some());
        }
    }
    let merken = match &wahl {
        Some(w) => Wahl { an: true, ..w.clone() },
        None => Wahl { an: false, ..letzte() },
    };
    let _ = std::fs::write(datei(), serde_json::to_string(&merken).unwrap_or_default());
    // every open window (settings panel in the graph window) shows the new state
    let _ = app.emit("hintergrund", json!({"an": merken.an, "ziel": merken.ziel}));
    match &wahl {
        Some(_) => {}
        None => {
            if let Some(w) = alt {
                let _ = w.destroy();
                neu_malen();
            }
            return;
        }
    }
    let wahl = wahl.unwrap();
    let weg = move |app: &AppHandle| {
        if let Some(w) = alt {
            let a = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(1500));
                let _ = a.run_on_main_thread(move || { let _ = w.destroy(); });
            });
        }
    };
    let Some((x, y, b, h, _)) = flaeche(app, &wahl.ziel) else { weg(app); return };
    let Ok(w) = WebviewWindowBuilder::new(app, format!("wand{}", NR.fetch_add(1, std::sync::atomic::Ordering::Relaxed)), WebviewUrl::App("grafik.html?wand".into()))
        .title("Neurogram Hintergrund")
        .decorations(false)
        .skip_taskbar(true)
        .focused(false)
        .shadow(false)
        .resizable(false)
        .transparent(true)
        .visible(false)
        .build()
    else {
        weg(app);
        return;
    };
    let Ok(hwnd) = w.hwnd() else { weg(app); return };
    let hwnd = hwnd.0 as HWND;
    let Some(hinter) = (unsafe { schreibtisch() }) else {
        let _ = w.destroy();
        weg(app);
        return;
    };
    unsafe {
        let (eltern, darunter) = hinter;
        // a child window, not a popup, so explorer keeps it in place
        let stil = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(hwnd, GWL_STYLE, (stil & !(WS_POPUP as isize) & !(WS_CAPTION as isize)) | WS_CHILD as isize);
        if !darunter.is_null() {
            // 24H2+: Progman draws without a redirection bitmap, children must be layered to show up
            // (the window itself is transparent, so the real desktop wallpaper of every monitor
            // shows through wherever the network is not drawn)
            let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED as isize);
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
        }
        SetParent(hwnd, eltern);
        let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let nach = if darunter.is_null() { HWND_TOP } else { darunter };
        SetWindowPos(hwnd, nach, x - vx, y - vy, b, h, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
    }
    weg(app);
}

/// Takes the wallpaper off the desktop because the program ends. It stays switched on for the next start.
pub fn abbauen(app: &AppHandle) {
    if let Some(w) = fenster(app) {
        let _ = w.destroy();
        neu_malen();
    }
}

/// Window to hang the wallpaper into and the sibling it goes below (the icon layer), if any.
unsafe fn schreibtisch() -> Option<(HWND, HWND)> {
    unsafe {
        let progman = FindWindowW(w("Progman").as_ptr(), std::ptr::null());
        if progman.is_null() {
            return None;
        }
        // ask explorer to create the WorkerW layer between wallpaper and icons
        let mut r = 0usize;
        SendMessageTimeoutW(progman, 0x052C, 0xD, 0x1, SMTO_NORMAL, 1000, &mut r);
        SendMessageTimeoutW(progman, 0x052C, 0, 0, SMTO_NORMAL, 1000, &mut r);
        // Windows 11 24H2 and later: icons and WorkerW are children of Progman
        let ansicht = FindWindowExW(progman, std::ptr::null_mut(), w("SHELLDLL_DefView").as_ptr(), std::ptr::null());
        if !ansicht.is_null() {
            return Some((progman, ansicht));
        }
        // older: a top-level WorkerW right after the one holding the icons
        let mut gefunden: HWND = std::ptr::null_mut();
        unsafe extern "system" fn suche(top: HWND, l: LPARAM) -> i32 {
            unsafe {
                let dv = FindWindowExW(top, std::ptr::null_mut(), w("SHELLDLL_DefView").as_ptr(), std::ptr::null());
                if !dv.is_null() {
                    let ww = FindWindowExW(std::ptr::null_mut(), top, w("WorkerW").as_ptr(), std::ptr::null());
                    *(l as *mut HWND) = ww;
                }
            }
            1
        }
        EnumWindows(Some(suche), &mut gefunden as *mut HWND as LPARAM);
        if gefunden.is_null() { None } else { Some((gefunden, std::ptr::null_mut())) }
    }
}

/// After removing the wallpaper, have Windows draw its own again.
fn neu_malen() {
    unsafe {
        let mut puffer = [0u16; 520];
        if SystemParametersInfoW(SPI_GETDESKWALLPAPER, puffer.len() as u32, puffer.as_mut_ptr().cast(), 0) != 0 {
            SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, puffer.as_mut_ptr().cast(), 0);
        }
    }
}

/// What the wallpaper page needs: the monitor rectangles inside its window.
pub fn bild(app: &AppHandle) -> Value {
    let schirme = stand(app).as_ref().and_then(|w| flaeche(app, &w.ziel)).map(|f| f.4).unwrap_or_default();
    json!({"schirme": schirme.iter().map(|r| json!({"x": r.0, "y": r.1, "b": r.2, "h": r.3})).collect::<Vec<_>>()})
}

/// Restore the wallpaper after login; explorer may still be starting.
pub fn wiederherstellen(app: &AppHandle) {
    let Some(w) = gespeichert() else { return };
    let app = app.clone();
    std::thread::spawn(move || {
        for _ in 0..30 {
            let da = unsafe { !FindWindowW(self::w("Progman").as_ptr(), std::ptr::null()).is_null() };
            if da {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
        std::thread::sleep(Duration::from_secs(2));
        let a = app.clone();
        let _ = app.run_on_main_thread(move || setzen(&a, Some(w)));
    });
}

/// Cursor position inside the wallpaper window (physical pixels); the icons get the clicks,
/// the wallpaper only watches the cursor for a soft hover.
pub fn maus(app: &AppHandle) -> Option<[i32; 2]> {
    let fenster = fenster(app)?;
    let hwnd = fenster.hwnd().ok()?.0 as HWND;
    unsafe {
        let mut p = POINT { x: 0, y: 0 };
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        if GetCursorPos(&mut p) == 0 || GetWindowRect(hwnd, &mut r) == 0 {
            return None;
        }
        if p.x < r.left || p.y < r.top || p.x >= r.right || p.y >= r.bottom {
            return None;
        }
        // Only the bare desktop counts. With a program window over this spot the network must not
        // react: it lit up behind whatever the user was working in, all day long.
        let oben = GetAncestor(WindowFromPoint(p), GA_ROOT);
        let mut name = [0u16; 32];
        let n = GetClassNameW(oben, name.as_mut_ptr(), name.len() as i32).max(0) as usize;
        let klasse = String::from_utf16_lossy(&name[..n]);
        if klasse != "Progman" && klasse != "WorkerW" {
            return None;
        }
        Some([p.x - r.left, p.y - r.top])
    }
}

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The accent colour of Windows as [red, green, blue]. Windows takes it from the desktop picture
/// when the user lets it, so a network in this colour suits the picture without reading it.
pub fn akzent() -> Option<[u8; 3]> {
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmGetColorizationColor(farbe: *mut u32, deckend: *mut i32) -> i32;
    }
    let (mut farbe, mut deckend) = (0u32, 0i32);
    if unsafe { DwmGetColorizationColor(&mut farbe, &mut deckend) } != 0 {
        return None;
    }
    Some([(farbe >> 16) as u8, (farbe >> 8) as u8, farbe as u8])
}

/// Seconds since the last key press or mouse move anywhere on this PC.
pub fn leerlauf() -> u32 {
    #[repr(C)]
    struct Eingabe {
        groesse: u32,
        zeit: u32,
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetLastInputInfo(e: *mut Eingabe) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetTickCount() -> u32;
    }
    let mut e = Eingabe { groesse: 8, zeit: 0 };
    unsafe {
        if GetLastInputInfo(&mut e) == 0 {
            return 0;
        }
        GetTickCount().wrapping_sub(e.zeit) / 1000
    }
}
