pub mod anbinden;
pub mod befehle;
pub mod claude;
pub mod client;
pub mod db;
pub mod grafikspeicher;
pub mod katalog;
pub mod ki;
pub mod lernmodell;
pub mod listen;
pub mod namen;
pub mod paket;
pub mod pfade;
pub mod prozesse;
pub mod regeln;
pub mod sichern;
pub mod sprache;
pub mod system;
pub mod umgebung;
#[cfg(feature = "rechnen")]
pub mod dienst;
#[cfg(feature = "rechnen")]
pub mod einlesen;
#[cfg(feature = "rechnen")]
pub mod entfernen;
#[cfg(feature = "rechnen")]
pub mod fern;
#[cfg(feature = "rechnen")]
pub mod helfer;
#[cfg(feature = "rechnen")]
pub mod merk;
#[cfg(feature = "rechnen")]
pub mod modell;
#[cfg(feature = "rechnen")]
pub mod server;
#[cfg(feature = "rechnen")]
pub mod suche;
#[cfg(feature = "rechnen")]
pub mod text;

/// The windows reach the service through one command of the program that lets only listed
/// paths through. A page that calls a path missing there works in the browser preview and
/// fails in the real window, so the three places are compared here.
#[cfg(all(test, feature = "rechnen"))]
mod oberflaeche {
    use std::collections::BTreeSet;

    fn pfade_in(text: &str, davor: &[&str]) -> BTreeSet<String> {
        let mut aus = BTreeSet::new();
        for d in davor {
            for stueck in text.split(d).skip(1) {
                let name: String = stueck.chars().take_while(|c| c.is_ascii_lowercase() || *c == '_').collect();
                if stueck[name.len()..].starts_with('"') && !name.is_empty() {
                    aus.insert(format!("/{name}"));
                }
            }
        }
        aus
    }

    #[test]
    fn fenster_darf_was_es_ruft() {
        let wurzel = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
        let lies = |p: &str| std::fs::read_to_string(wurzel.join(p)).unwrap();
        let mut gerufen = BTreeSet::new();
        for d in std::fs::read_dir(wurzel.join("app/ui")).unwrap().flatten() {
            if d.path().extension().is_some_and(|e| e == "js") && d.file_name() != "probe.js" {
                gerufen.extend(pfade_in(&std::fs::read_to_string(d.path()).unwrap(), &["frag(\"/", "pfad: \"/"]));
            }
        }
        assert!(gerufen.len() >= 10, "{gerufen:?}");
        let haupt = lies("app/src/main.rs");
        let zeile = haupt.lines().find(|z| z.contains(".contains(&pfad.as_str())")).expect("list of allowed paths");
        let erlaubt = pfade_in(zeile, &["\"/"]);
        let kennt = pfade_in(&lies("kern/src/dienst.rs"), &["\"/"]);
        for p in &gerufen {
            assert!(erlaubt.contains(p), "the window calls {p}, but the program does not let it through");
            assert!(kennt.contains(p), "the window calls {p}, but the service does not know it");
        }
    }
}
