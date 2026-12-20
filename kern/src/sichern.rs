//! Backup: a complete, consistent copy of the knowledge file in a folder the user chose,
//! one per day, the newest few kept.
//!
//! The copy is made page by page while the service keeps running. Pages that did not change
//! stay the same bytes at the same place, so a backup program that only stores differences
//! (restic, borg, a cloud folder) adds little from day to day.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Result, anyhow};
use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};

const ANFANG: &str = "neurogram-";
const ENDE: &str = ".ng";

/// Our copies in the folder, newest first.
fn kopien(ordner: &Path) -> Vec<PathBuf> {
    let mut l: Vec<PathBuf> = std::fs::read_dir(ordner)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(ANFANG) && n.ends_with(ENDE) && n.len() == ANFANG.len() + 10 + ENDE.len()))
        .collect();
    l.sort();
    l.reverse();
    l
}

/// Is there a copy of today already?
pub fn heute_da(ordner: &Path) -> bool {
    ordner.join(name_heute()).is_file()
}

fn name_heute() -> String {
    format!("{ANFANG}{}{ENDE}", chrono::Local::now().format("%Y-%m-%d"))
}

/// Writes today's copy (replacing an earlier one of today) and removes all but the newest `behalten`.
pub fn sichern(db: &Path, ordner: &Path, behalten: usize) -> Result<PathBuf> {
    if !ordner.is_dir() {
        return Err(anyhow!("Den Ordner für die Sicherung gibt es nicht: {}", ordner.display()));
    }
    let ziel = ordner.join(name_heute());
    // into a part file first: a copy that broke off never looks like a backup
    let teil = ordner.join(format!("{}.teil", name_heute()));
    let _ = std::fs::remove_file(&teil);
    {
        let quelle = Connection::open_with_flags(db, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        let mut kopie = Connection::open(&teil)?;
        {
            let b = Backup::new(&quelle, &mut kopie)?;
            // all pages in one go: one moment of the file, however much is written meanwhile
            let mut versuche = 0;
            loop {
                match b.step(-1)? {
                    StepResult::Done => break,
                    StepResult::More => {}
                    _ => {
                        // the file is busy for a moment
                        versuche += 1;
                        if versuche > 600 {
                            return Err(anyhow!("Die Wissensdatei war zu lange beschäftigt."));
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            }
        }
        // a single file without side files, whatever the journal mode of the original
        let _ = kopie.query_row("PRAGMA journal_mode=DELETE", [], |_| Ok(()));
    }
    for anhang in ["-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(ordner.join(format!("{}.teil{anhang}", name_heute())));
    }
    pruefen(&teil)?;
    let _ = std::fs::remove_file(&ziel);
    std::fs::rename(&teil, &ziel)?;
    for alt in kopien(ordner).into_iter().skip(behalten.max(1)) {
        let _ = std::fs::remove_file(alt);
    }
    Ok(ziel)
}

/// A copy counts only if it opens and holds the notes.
fn pruefen(datei: &Path) -> Result<()> {
    let con = Connection::open_with_flags(datei, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let ok: String = con.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
    if ok != "ok" {
        let _ = std::fs::remove_file(datei);
        return Err(anyhow!("Die Kopie ist beschädigt und wurde verworfen: {ok}"));
    }
    con.query_row("SELECT count(*) FROM quellen", [], |r| r.get::<_, i64>(0))?;
    Ok(())
}

/// What the window shows: the newest copy and how many there are.
pub fn stand(ordner: Option<&Path>) -> Value {
    let Some(o) = ordner else { return json!({"ordner": null, "anzahl": 0}) };
    let l = kopien(o);
    let letzte = l.first().map(|p| {
        let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
        json!({
            "name": name,
            "tag": &name[ANFANG.len()..ANFANG.len() + 10],
            "mb": std::fs::metadata(p).map(|m| m.len() as f64 / 1e6).unwrap_or(0.0),
        })
    });
    json!({"ordner": o.components().collect::<PathBuf>(), "da": o.is_dir(), "anzahl": l.len(), "letzte": letzte})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kopie_ist_vollstaendig_und_alte_gehen() {
        let o = std::env::temp_dir().join(format!("ng-sichern-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        std::fs::create_dir_all(o.join("ziel")).unwrap();
        let db = o.join("wissen.ng");
        let con = crate::db::oeffnen(&db).unwrap();
        con.execute("INSERT INTO quellen (pfad, art, titel, hash, inhalt) VALUES ('a.md', 'wissen', 'A', 'h', 'Der Inhalt der Notiz.')", []).unwrap();
        // older copies of other days, more than are kept
        for tag in ["2026-01-01", "2026-01-02", "2026-01-03"] {
            std::fs::write(o.join("ziel").join(format!("neurogram-{tag}.ng")), b"alt").unwrap();
        }
        std::fs::write(o.join("ziel").join("fremd.ng"), b"gehoert nicht uns").unwrap();
        // the original stays open and in use while the copy is made
        let datei = sichern(&db, &o.join("ziel"), 2).unwrap();
        assert!(heute_da(&o.join("ziel")));
        let kopie = Connection::open(&datei).unwrap();
        let text: String = kopie.query_row("SELECT inhalt FROM quellen WHERE pfad='a.md'", [], |r| r.get(0)).unwrap();
        assert_eq!(text, "Der Inhalt der Notiz.");
        let namen: Vec<String> = kopien(&o.join("ziel")).iter().map(|p| p.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(namen.len(), 2, "{namen:?}");
        assert!(namen.contains(&"neurogram-2026-01-03.ng".to_string()), "the newest older copy stays: {namen:?}");
        assert!(o.join("ziel").join("fremd.ng").is_file(), "files that are not ours are never touched");
        assert!(!std::fs::read_dir(o.join("ziel")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains(".teil")), "no leftovers");
        assert_eq!(stand(Some(&o.join("ziel")))["anzahl"], 2);
        assert!(sichern(&db, &o.join("gibt-es-nicht"), 2).is_err());
        drop((con, kopie));
        let _ = std::fs::remove_dir_all(&o);
    }
}
