//! Neurogram command line: service, Claude Code hook and tools, import, maintenance.
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use kern::{anbinden, claude, client, db, dienst, einlesen, pfade::Einstellungen, suche};
use serde_json::json;

const HILFE: &str = "ngr dienst | einblenden | kern | werkzeuge | einlesen [--neu] | suche <frage> | status | beenden
ngr einstellen notizen=<ordner|aus> modelle=<ordner> verlaeufe=ja|nein grafikkarte=ja|nein
ngr uebernehmen <alte datenbank>   (Vektoren übernehmen)
ngr modell <name> [--prozessor] [--holen]   (ein Modell laden und prüfen; --holen lädt es vorher aus dem Katalog)
ngr lernmodell <name> [--holen] [datei]   (Lernmodell laden und mit einem Gespräch ausprobieren)
ngr server [--port 47800] [--adresse 0.0.0.0] [--name Zuhause]   (ein Gedächtnis fürs Netzwerk: für die eigenen Geräte oder ein Team)
ngr zugang neu <name> lesen|schreiben|verwalten | liste | weg <name>   (Zugänge zum Server)
ngr claude ein|aus                 (Hook und Werkzeuge in Claude Code)
ngr verbinden                      (zeigt, welche KI-Werkzeuge Neurogram kennt und welche verbunden sind)
ngr verbinden <werkzeug> [--hooks] [--hinweis]   (Codex, Gemini CLI, Cursor, Antigravity, Grok Build …)
ngr trennen <werkzeug>             (nimmt den Eintrag wieder heraus)\nngr aufraeumen                     (vor dem Deinstallieren)";

/// Remembers whether the user wants Claude Code connected: the service puts a lost wiring
/// back only while this is on, so disconnecting must turn it off.
fn wunsch_claude(an: bool) -> Result<()> {
    let mut e = Einstellungen::laden();
    if e.claude != an {
        e.claude = an;
        e.speichern()?;
    }
    Ok(())
}

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let befehl = a.first().map(String::as_str).unwrap_or("");
    match befehl {
        "dienst" => dienst::starten(),
        "server" => {
            let wert = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
            kern::server::starten(kern::server::Offen {
                adresse: wert("--adresse").or_else(|| std::env::var("NEUROGRAM_ADRESSE").ok()).unwrap_or_else(|| "0.0.0.0".into()),
                port: wert("--port").or_else(|| std::env::var("NEUROGRAM_PORT").ok()).and_then(|p| p.parse().ok()).unwrap_or(kern::server::PORT),
                name: wert("--name").or_else(|| std::env::var("NEUROGRAM_NAME").ok()).unwrap_or_else(|| "Team".into()),
            })
        }
        "gesund" => {
            // for Docker's health check: does the server answer on its port?
            let port = std::env::var("NEUROGRAM_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(kern::server::PORT);
            let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(3))).build().into();
            agent.get(&format!("http://127.0.0.1:{port}/gesund")).call()?;
            Ok(())
        }
        "katalog" => {
            // names of all models that can be fetched, one per line
            for n in kern::katalog::namen() {
                println!("{n}");
            }
            Ok(())
        }
        "lernmodell" => {
            let mut e = Einstellungen::laden();
            let Some(name) = a.get(1) else {
                for m in kern::lernmodell::KATALOG {
                    println!("{:<12} {} MB{}", m.name, m.laden_mb, if kern::lernmodell::da(&e.modelle(), m.name) { "  geladen" } else { "" });
                }
                return Ok(());
            };
            if a.iter().any(|x| x == "--holen") {
                kern::lernmodell::holen(&e.modelle(), name, &|_, _| {})?;
            }
            if let Some(datei) = a[2..].iter().find(|x| !x.starts_with("--")) {
                e.lern_modell = name.clone();
                let t = Instant::now();
                let r = kern::helfer::probe(&e, &std::fs::read_to_string(datei)?);
                if let Ok(l) = &r {
                    println!("{}\n({:?}, gelesen {} und geschrieben {} Token, {} MB Grafikspeicher)", l.text, t.elapsed(), l.ein, l.aus, kern::lernmodell::grafik_mb());
                }
                kern::lernmodell::beenden();
                r?;
            }
            Ok(())
        }
        "zugang" => {
            match (a.get(1).map(String::as_str), a.get(2)) {
                (Some("neu"), Some(name)) => {
                    let rolle = a.get(3).map(String::as_str).unwrap_or("lesen");
                    let t = kern::server::neu(name, rolle)?;
                    println!("Zugang „{name}“ ({rolle}). Der Schlüssel wird nur jetzt gezeigt:\n\n    {t}\n");
                }
                (Some("weg"), Some(name)) => println!("{}", if kern::server::weg(name)? { "Zugang entfernt." } else { "Diesen Zugang gibt es nicht." }),
                _ => {
                    let l = kern::server::liste();
                    if l.is_empty() {
                        println!("Noch keine Zugänge. Anlegen: ngr zugang neu <name> lesen|schreiben|verwalten");
                    }
                    for z in l {
                        println!("{:<24} {:<10} seit {}", z.name, z.rolle, z.angelegt);
                    }
                }
            }
            Ok(())
        }
        "einblenden" => {
            claude::einblenden(a.get(1).map(String::as_str).unwrap_or(""));
            Ok(())
        }
        "kern" => {
            claude::kern(a.get(1).map(String::as_str).unwrap_or(""));
            Ok(())
        }
        "werkzeuge" => claude::werkzeuge(),
        "einlesen" => {
            let e = Einstellungen::laden();
            let con = db::oeffnen(&e.datenbank())?;
            // a model behind an address has no folder to load from: open it here
            let fern = if e.suchmodell == kern::pfade::FERN { kern::modell::Einbetter::fuer(&e)? } else { None };
            let r = einlesen::Rechner { modelle: e.modelle(), modell: e.suchmodell.clone(), id: e.vektor_id().unwrap_or_default(), gpu: e.grafikkarte, abfrage: fern.as_ref() };
            let melden = |t: &str, _: usize, _: usize| eprintln!("{t}");
            let erg = einlesen::importieren(&con, &e, &r, a.iter().any(|x| x == "--neu"), &melden)?;
            println!("{}", serde_json::to_string(&erg)?);
            Ok(())
        }
        "modell" => {
            // Loads one model folder and shows whether it tells related from unrelated texts.
            let e = Einstellungen::laden();
            let name = a.get(1).map(String::as_str).unwrap_or("");
            let ordner = e.modelle().join(name);
            let gpu = e.grafikkarte && !a.iter().any(|x| x == "--prozessor");
            if a.iter().any(|x| x == "--holen") {
                // fetches the catalogue files first (servers and tests; the window has its own download)
                kern::katalog::holen(name, gpu, &e.modelle(), &|t| eprintln!("{t}"))?;
            }
            // a model that only knows English is asked in English
            let englisch = kern::katalog::eintrag(name).is_some_and(|e| e.sprache.contains("Englisch"));
            let frage = if englisch { "When does the data backup run?" } else { "Wann läuft die Datensicherung?" };
            let texte = if englisch {
                ["The backup starts every night at three o'clock on the server.".to_string(), "For the cake you need flour, eggs and sugar.".to_string()]
            } else {
                ["Das Backup startet jede Nacht um drei Uhr auf dem Server.".to_string(), "Für den Kuchen braucht man Mehl, Eier und Zucker.".to_string()]
            };
            let t = Instant::now();
            if kern::modell::art(&ordner) == Some("sortierer") {
                let n = kern::modell::Netz::laden(&ordner, gpu, 32, 160)?;
                let geladen = t.elapsed();
                let t = Instant::now();
                let s = n.bewerten(&texte.iter().map(|x| (frage.to_string(), x.clone())).collect::<Vec<_>>())?;
                println!("{name}: Nachsortierer auf {}, geladen in {geladen:.1?}, Antwort in {:.0?}\npassend {:.3}, unpassend {:.3}", n.geraet, t.elapsed(), s[0], s[1]);
                if s[0] <= s[1] {
                    anyhow::bail!("{name} hält den passenden Text nicht für besser als den unpassenden.");
                }
            } else {
                let m = kern::modell::Einbetter::laden(&ordner, gpu)?;
                let geladen = t.elapsed();
                let t = Instant::now();
                let q = m.frage(frage)?;
                let dauer = t.elapsed();
                let v = m.einbetten(&texte)?;
                let nah = |x: &[f32]| q.iter().zip(x).map(|(a, b)| a * b).sum::<f32>();
                println!("{name}: {} Zahlen auf {}, geladen in {geladen:.1?}, Frage in {dauer:.0?}\npassend {:.3}, unpassend {:.3}", q.len(), m.geraet(), nah(&v[0]), nah(&v[1]));
                if nah(&v[0]) <= nah(&v[1]) + 0.02 {
                    anyhow::bail!("{name} unterscheidet passend und unpassend nicht deutlich genug.");
                }
            }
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
            anbinden::alle_trennen(&anbinden::Orte::echt());
            let _ = std::process::Command::new("reg")
                .args(["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "Neurogram", "/f"])
                .output();
            // the .ng file type (opens knowledge files in the reader)
            for k in [r"HKCU\Software\Classes\.ng", r"HKCU\Software\Classes\Neurogram.Wissen"] {
                let _ = std::process::Command::new("reg").args(["delete", k, "/f"]).output();
            }
            Ok(())
        }
        "verbinden" | "trennen" => {
            let orte = anbinden::Orte::echt();
            match a.get(1).map(String::as_str) {
                Some("claude") if befehl == "verbinden" => {
                    wunsch_claude(true)?;
                    claude::hook_eintragen()?;
                    println!("Claude Code: Hooks eingetragen, Werkzeuge: {}", claude::werkzeuge_eintragen()?);
                }
                Some("claude") => {
                    wunsch_claude(false)?;
                    claude::hook_austragen()?;
                    claude::werkzeuge_austragen();
                }
                Some(id) => {
                    let hat = |x: &str| a.iter().any(|y| y == x);
                    anbinden::setzen(&orte, id, befehl == "verbinden", hat("--hooks"), hat("--hinweis"))?;
                    println!("{}", if befehl == "verbinden" { "Verbunden. Das Werkzeug einmal neu starten." } else { "Getrennt." });
                    if anbinden::hooks_warten(&orte, id) {
                        println!("Codex fragt beim nächsten Start nach den neuen Hooks („Hooks need review“). Erst nach der Freigabe blendet Neurogram dort von selbst ein.");
                    }
                }
                None => {
                    println!("{:<16} {:<20} {:<12} {}", "Kürzel", "Werkzeug", "Stand", "Datei");
                    for w in anbinden::stand(&orte).as_array().into_iter().flatten() {
                        let s = if w["verbunden"] == true { "verbunden" } else if w["da"] == true { "gefunden" } else { "-" };
                        println!("{:<16} {:<20} {:<12} {}", w["id"].as_str().unwrap_or(""), w["name"].as_str().unwrap_or(""), s, w["datei"].as_str().unwrap_or(""));
                    }
                    println!("\nFür ein anderes Werkzeug mit MCP:\n{}", anbinden::schnipsel());
                }
            }
            Ok(())
        }
        "claude" => {
            if a.get(1).map(String::as_str) == Some("aus") {
                wunsch_claude(false)?;
                claude::hook_austragen()?;
                claude::werkzeuge_austragen();
            } else {
                wunsch_claude(true)?;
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
