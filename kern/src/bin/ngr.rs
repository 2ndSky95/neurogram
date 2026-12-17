//! Neurogram command line: service, Claude Code hook and tools, import, maintenance.
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use kern::{claude, client, db, dienst, einlesen, pfade::Einstellungen, suche};
use serde_json::json;

const HILFE: &str = "ngr dienst | einblenden | kern | werkzeuge | einlesen [--neu] | suche <frage> | status | beenden
ngr einstellen notizen=<ordner|aus> modelle=<ordner> verlaeufe=ja|nein grafikkarte=ja|nein
ngr uebernehmen <alte datenbank>   (Vektoren übernehmen)
ngr claude ein|aus                 (Hook und Werkzeuge in Claude Code)\nngr aufraeumen                     (vor dem Deinstallieren)";

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let befehl = a.first().map(String::as_str).unwrap_or("");
    match befehl {
        "dienst" => dienst::starten(),
        "einblenden" => {
            claude::einblenden();
            Ok(())
        }
        "kern" => {
            claude::kern();
            Ok(())
        }
        "werkzeuge" => claude::werkzeuge(),
        "einlesen" => {
            let e = Einstellungen::laden();
            let con = db::oeffnen(&e.datenbank())?;
            let r = einlesen::Rechner { modelle: e.modelle(), modell: e.suchmodell.clone(), gpu: e.grafikkarte, abfrage: None };
            let melden = |t: &str, _: usize, _: usize| eprintln!("{t}");
            let erg = einlesen::importieren(&con, &e, &r, a.iter().any(|x| x == "--neu"), &melden)?;
            println!("{}", serde_json::to_string(&erg)?);
            Ok(())
        }
        "suche" => {
            let frage = a[1..].join(" ");
            let t = Instant::now();
            let r = client::anfrage("/suche", &json!({"frage": frage, "n": 3}), Duration::from_secs(60))?;
            println!("{}\n({} ms im Dienst, {:?} gesamt)", r["text"].as_str().unwrap_or(""), r["ms"], t.elapsed());
            Ok(())
        }
        "status" => {
            println!("{}", serde_json::to_string_pretty(&client::anfrage("/status", &json!({}), Duration::from_secs(5))?)?);
            Ok(())
        }
        "beenden" => {
            let _ = client::anfrage("/beenden", &json!({}), Duration::from_secs(5));
            Ok(())
        }
        "einstellen" => {
            let mut e = Einstellungen::laden();
            for kv in &a[1..] {
                let Some((k, v)) = kv.split_once('=') else { bail!("{kv}: erwartet name=wert") };
                let ja = matches!(v, "ja" | "an" | "1" | "true");
                match k {
                    "notizen" => e.notizen = (v != "aus").then(|| PathBuf::from(v)),
                    "modelle" => e.modelle = Some(PathBuf::from(v)),
                    "datenbank" => e.datenbank = Some(PathBuf::from(v)),
                    "verlaeufe" => e.verlaeufe = ja,
                    "grafikkarte" => e.grafikkarte = ja,
                    "einblenden_ab" => e.einblenden_ab = v.parse()?,
                    _ => bail!("unbekannt: {k}"),
                }
            }
            e.speichern()?;
            println!("{}", serde_json::to_string_pretty(&e)?);
            Ok(())
        }
        "uebernehmen" => {
            let e = Einstellungen::laden();
            let con = db::oeffnen(&e.datenbank())?;
            let n = db::vektoren_uebernehmen(&con, &PathBuf::from(&a[1]), suche::MODELL_ID)?;
            println!("{n} Vektoren übernommen");
            Ok(())
        }
        "aufraeumen" => {
            // Used by the uninstaller: stop the service, undo Claude Code wiring and autostart.
            let _ = client::anfrage("/beenden", &json!({}), Duration::from_secs(5));
            let _ = claude::hook_austragen();
            claude::werkzeuge_austragen();
            let _ = std::process::Command::new("reg")
                .args(["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "Neurogram", "/f"])
                .output();
            Ok(())
        }
        "claude" => {
            if a.get(1).map(String::as_str) == Some("aus") {
                claude::hook_austragen()?;
                claude::werkzeuge_austragen();
            } else {
                claude::hook_eintragen()?;
                println!("Werkzeuge eingetragen: {}", claude::werkzeuge_eintragen()?);
            }
            Ok(())
        }
        _ => {
            println!("{HILFE}");
            Ok(())
        }
    }
}
