//! Live wallpaper: the graph page runs in a borderless window that is tucked behind the desktop
//! icons (the "WorkerW" trick), on one monitor or spanning all of them.

use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::menu::MenuItem;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, Wry};
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Wahl {
    /// "haupt" (primary monitor), "alle", or a monitor index as text
    pub ziel: String,
    /// show the normal Windows wallpaper behind the network
    pub durchsichtig: bool,
}

#[derive(Default)]
pub struct Wand {
    pub stand: Mutex<Option<Wahl>>,
    pub aus: Mutex<Option<MenuItem<Wry>>>,
}

fn datei() -> std::path::PathBuf {
    dirs::data_local_dir().unwrap_or_default().join("Neurogram").join("wand.json")
}

pub fn gespeichert() -> Option<Wahl> {
    serde_json::from_str(&std::fs::read_to_string(datei()).ok()?).ok()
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
    json!(mons.iter().enumerate().map(|(i, m)| json!({
        "nr": i, "name": m.name().cloned().unwrap_or_default(), "b": m.size().width, "h": m.size().height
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
    if let Some(w) = fenster(app) {
        let _ = w.destroy();
        neu_malen();
    }
    {
        let st = app.state::<Wand>();
        *st.stand.lock().unwrap_or_else(|p| p.into_inner()) = wahl.clone();
        if let Some(m) = st.aus.lock().unwrap_or_else(|p| p.into_inner()).as_ref() {
            let _ = m.set_enabled(wahl.is_some());
        }
    }
    match &wahl {
        Some(w) => {
            let _ = std::fs::write(datei(), serde_json::to_string(w).unwrap_or_default());
        }
        None => {
            let _ = std::fs::remove_file(datei());
            return;
        }
    }
    let wahl = wahl.unwrap();
    let Some((x, y, b, h, _)) = flaeche(app, &wahl.ziel) else { return };
    let Ok(w) = WebviewWindowBuilder::new(app, format!("wand{}", NR.fetch_add(1, std::sync::atomic::Ordering::Relaxed)), WebviewUrl::App("grafik.html?wand".into()))
        .title("Neurogram Hintergrund")
        .decorations(false)
        .skip_taskbar(true)
        .focused(false)
        .shadow(false)
        .resizable(false)
        .visible(false)
        .build()
    else {
        return;
    };
    let Ok(hwnd) = w.hwnd() else { return };
    let hwnd = hwnd.0 as HWND;
    let Some(hinter) = (unsafe { schreibtisch() }) else {
        let _ = w.destroy();
        return;
    };
    unsafe {
        let (eltern, darunter) = hinter;
        // a child window, not a popup, so explorer keeps it in place
        let stil = GetWindowLongPtrW(hwnd, GWL_STYLE);
        SetWindowLongPtrW(hwnd, GWL_STYLE, (stil & !(WS_POPUP as isize) & !(WS_CAPTION as isize)) | WS_CHILD as isize);
        if !darunter.is_null() {
            // 24H2+: Progman draws without a redirection bitmap, children must be layered to show up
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

/// What the wallpaper page needs: monitor rectangles inside the window and the Windows wallpaper.
pub fn bild(app: &AppHandle) -> Value {
    let wahl = stand(app);
    let schirme = wahl.as_ref().and_then(|w| flaeche(app, &w.ziel)).map(|f| f.4).unwrap_or_default();
    // the page loads the picture straight from disk through the "tapete" protocol (no huge IPC)
    let data = wahl.as_ref().filter(|w| w.durchsichtig).and_then(|_| tapete_pfad()).map(|p| {
        let stand = std::fs::metadata(&p).and_then(|m| m.modified()).ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
        format!("http://tapete.localhost/bild?{stand}")
    });
    json!({
        "schirme": schirme.iter().map(|r| json!({"x": r.0, "y": r.1, "b": r.2, "h": r.3})).collect::<Vec<_>>(),
        "durchsichtig": wahl.is_some_and(|w| w.durchsichtig),
        "bild": data,
    })
}

fn tapete_pfad() -> Option<String> {
    let mut puffer = [0u16; 520];
    let ok = unsafe { SystemParametersInfoW(SPI_GETDESKWALLPAPER, puffer.len() as u32, puffer.as_mut_ptr().cast(), 0) } != 0;
    let n = puffer.iter().position(|&c| c == 0).unwrap_or(0);
    (ok && n > 0).then(|| String::from_utf16_lossy(&puffer[..n]))
}

/// Answer for tapete://: the current Windows wallpaper file.
pub fn tapete_antwort() -> tauri::http::Response<Vec<u8>> {
    let bytes = tapete_pfad().and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    let art = if bytes.starts_with(&[0x89, b'P']) {
        "image/png"
    } else if bytes.starts_with(b"BM") {
        "image/bmp"
    } else {
        "image/jpeg"
    };
    tauri::http::Response::builder()
        .status(if bytes.is_empty() { 404 } else { 200 })
        .header("Content-Type", art)
        .header("Access-Control-Allow-Origin", "*")
        .body(bytes)
        .unwrap()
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
        Some([p.x - r.left, p.y - r.top])
    }
}

fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
