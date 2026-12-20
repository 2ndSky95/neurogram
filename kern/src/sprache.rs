//! Which language the system speaks, and which of ours fits it.

/// The display language of the system as a tag like "de-DE" or "pt-BR"; "en" if it cannot be told.
pub fn system() -> String {
    let roh = roh();
    // "de_DE.UTF-8@euro" -> "de-DE"
    let sauber: String = roh.split(['.', '@']).next().unwrap_or("").replace('_', "-");
    if sauber.is_empty() || sauber.eq_ignore_ascii_case("c") || sauber.eq_ignore_ascii_case("posix") {
        "en".into()
    } else {
        sauber
    }
}

#[cfg(windows)]
fn roh() -> String {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserPreferredUILanguages(flags: u32, zahl: *mut u32, puffer: *mut u16, laenge: *mut u32) -> i32;
    }
    const MUI_LANGUAGE_NAME: u32 = 0x8;
    let (mut zahl, mut laenge) = (0u32, 0u32);
    // first call tells the size, the second fills the list ("de-DE\0en-US\0\0")
    unsafe {
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut zahl, std::ptr::null_mut(), &mut laenge) == 0 || laenge == 0 {
            return String::new();
        }
        let mut puffer = vec![0u16; laenge as usize];
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut zahl, puffer.as_mut_ptr(), &mut laenge) == 0 {
            return String::new();
        }
        let ende = puffer.iter().position(|&c| c == 0).unwrap_or(puffer.len());
        String::from_utf16_lossy(&puffer[..ende])
    }
}

#[cfg(not(windows))]
fn roh() -> String {
    for name in ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(w) = std::env::var(name) {
            let erster = w.split(':').next().unwrap_or("").to_string();
            if !erster.is_empty() && !erster.eq_ignore_ascii_case("c") && !erster.eq_ignore_ascii_case("posix") {
                return erster;
            }
        }
    }
    // a program started from the macOS Dock has none of these variables
    #[cfg(target_os = "macos")]
    if let Ok(aus) = std::process::Command::new("defaults").args(["read", "-g", "AppleLocale"]).output() {
        return String::from_utf8_lossy(&aus.stdout).trim().to_string();
    }
    String::new()
}

/// Picks the language we have for a system tag: "pt-PT" -> "pt-BR", "zh-Hant-HK" -> "zh-TW", "nn-NO" -> "nb".
pub fn passend<'a>(tag: &str, vorhanden: &'a [String]) -> Option<&'a str> {
    let klein = tag.replace('_', "-").to_lowercase();
    if let Some(v) = vorhanden.iter().find(|v| v.to_lowercase() == klein) {
        return Some(v);
    }
    let mut teile = klein.split('-');
    let haupt = teile.next().unwrap_or("");
    let rest: Vec<&str> = teile.collect();
    let ziel = match haupt {
        "zh" if rest.iter().any(|r| ["tw", "hk", "mo", "hant"].contains(r)) => "zh-TW",
        "zh" => "zh-CN",
        "nn" | "no" => "nb",
        _ => "",
    };
    if !ziel.is_empty() {
        return vorhanden.iter().find(|v| v.as_str() == ziel).map(|v| v.as_str());
    }
    vorhanden.iter().find(|v| v.to_lowercase().split('-').next() == Some(haupt)).map(|v| v.as_str())
}

/// The language to use: the chosen one if we have it, otherwise the system's, otherwise English.
pub fn gewaehlt(wahl: &str, vorhanden: &[String]) -> String {
    if wahl != "auto" {
        if let Some(v) = vorhanden.iter().find(|v| v.as_str() == wahl) {
            return v.clone();
        }
    }
    passend(&system(), vorhanden).unwrap_or("en").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systemsprache_findet_die_naechste() {
        let da: Vec<String> = ["de", "en", "pt-BR", "zh-CN", "zh-TW", "nb", "fr"].iter().map(|s| s.to_string()).collect();
        assert_eq!(passend("de-AT", &da), Some("de"));
        assert_eq!(passend("pt_PT", &da), Some("pt-BR"));
        assert_eq!(passend("zh-Hant-HK", &da), Some("zh-TW"));
        assert_eq!(passend("zh-SG", &da), Some("zh-CN"));
        assert_eq!(passend("nn-NO", &da), Some("nb"));
        assert_eq!(passend("et-EE", &da), None);
        assert_eq!(gewaehlt("fr", &da), "fr");
        // an unknown choice follows the system, which always ends in a language we have
        assert!(da.contains(&gewaehlt("xx", &da)));
    }
}
