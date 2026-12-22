//! Neurogram command line: service, Claude Code hook and tools, import, maintenance.
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use kern::{anbinden, claude, client, db, dienst, einlesen, entfernen, pfade::Einstellungen, suche};
use serde_json::json;

const HILFE: &str = "ngr service | index [--full] | search <question> | status | stop
ngr set notes=<folder|off> models=<folder> history=yes|no gpu=yes|no power=quiet|brief|full
ngr import-vectors <old database>   (take over vectors)
ngr catalog                         (names of all models that can be downloaded)
ngr model <name> [--cpu] [--download]   (load and check a model; --download fetches it from the catalogue first)
ngr learning-model <name> [--download] [file]   (load a learning model and try it on a conversation)
ngr server [--port 47800] [--address 0.0.0.0] [--name Home] [--data <folder>]   (one memory for the network: for your own devices or a team)
ngr access add <name> read|write|manage | list | remove <name>   (access keys of the server)
ngr claude on|off                   (hook and tools in Claude Code)
ngr connect                         (shows which AI tools Neurogram knows and which are connected)
ngr connect <tool> [--hooks] [--note]   (Codex, Gemini CLI, Cursor, Antigravity, Grok Build …)
ngr disconnect <tool>               (takes the entry out again)
ngr cleanup [--knowledge]           (before uninstalling: undoes everything; --knowledge deletes the knowledge file too)
ngr inject | core | mcp | health    (called by the AI tools and by Docker)
The earlier German commands still work.";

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
    // the commands have English names; inside they keep their earlier German ones
    let a: Vec<String> = kern::befehle::nach_innen(std::env::args().skip(1).collect());
    // --data: the data folder as an argument, for starters that cannot set NEUROGRAM_DATEN (Windows tasks)
    if let Some(p) = a.iter().position(|x| x == "--daten" && a[0] != "suche").and_then(|i| a.get(i + 1)) {
        // SAFETY: set before any other thread exists.
        unsafe { std::env::set_var("NEUROGRAM_DATEN", p) };
    }
    let befehl = a.first().map(String::as_str).unwrap_or("");
    match befehl {
        "dienst" => {
            let hat = |w: &str| a[1..].iter().any(|x| x == w);
            dienst::starten(hat(kern::paket::DRAUSSEN), hat(client::ANSTOSS))
        }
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
                    println!("{:<12} {} MB{}", m.name, m.laden_mb, if kern::lernmodell::da(&e.modelle(), m.name) { "  downloaded" } else { "" });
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
                    println!("{}\n({:?}, {} tokens read, {} written, {} MB graphics memory)", l.text, t.elapsed(), l.ein, l.aus, kern::lernmodell::grafik_mb());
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
                    println!("Access “{name}” ({}). The key is shown only now:\n\n    {t}\n", kern::befehle::rolle_aussen(rolle));
                }
                (Some("weg"), Some(name)) => println!("{}", if kern::server::weg(name)? { "Access removed." } else { "There is no such access." }),
                _ => {
                    let l = kern::server::liste();
                    if l.is_empty() {
                        println!("No access yet. Create one: ngr access add <name> read|write|manage");
                    }
                    for z in l {
                        println!("{:<24} {:<10} since {}", z.name, kern::befehle::rolle_aussen(&z.rolle), z.angelegt);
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
            let r = einlesen::Rechner { modelle: e.modelle(), modell: e.suchmodell.clone(), id: e.vektor_id().unwrap_or_default(), gpu: e.grafikkarte, abfrage: fern.as_ref(), takt: kern::modell::Takt::VOLL, hoechstens: usize::MAX, schon: 0, halt: &|| false };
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
                let n = kern::modell::Netz::laden(&ordner, gpu, 32, 160, 0)?;
                let geladen = t.elapsed();
                let t = Instant::now();
                let s = n.bewerten(&texte.iter().map(|x| (frage.to_string(), x.clone())).collect::<Vec<_>>())?;
                println!("{name}: reranker on {}, loaded in {geladen:.1?}, answer in {:.0?}\nmatching {:.3}, not matching {:.3}", n.geraet, t.elapsed(), s[0], s[1]);
                if s[0] <= s[1] {
                    anyhow::bail!("{name} does not rate the matching text above the other one.");
                }
            } else {
                let m = kern::modell::Einbetter::laden(&ordner, gpu, 0)?;
                let geladen = t.elapsed();
                let t = Instant::now();
                let q = m.frage(frage)?;
                let dauer = t.elapsed();
                let v = m.einbetten(&texte)?;
                let nah = |x: &[f32]| q.iter().zip(x).map(|(a, b)| a * b).sum::<f32>();
                println!("{name}: {} numbers on {}, loaded in {geladen:.1?}, question in {dauer:.0?}\nmatching {:.3}, not matching {:.3}", q.len(), m.geraet(), nah(&v[0]), nah(&v[1]));
                if nah(&v[0]) <= nah(&v[1]) + 0.02 {
                    anyhow::bail!("{name} does not tell matching from not matching clearly enough.");
                }
            }
            Ok(())
        }
        "suche" => {
            let frage = a[1..].join(" ");
            let t = Instant::now();
            let r = client::anfrage("/suche", &json!({"frage": frage, "n": 3}), Duration::from_secs(60))?;
            println!("{}\n({} ms in the service, {:?} in total)", r["text"].as_str().unwrap_or(""), r["ms"], t.elapsed());
            Ok(())
        }
        "status" => {
            println!("{}", serde_json::to_string_pretty(&client::anfrage("/status", &json!({}), Duration::from_secs(5))?)?);
            Ok(())
        }
        "beenden" => {
            // --update: the installer needs the files, the user did not quit
            let update = a.iter().any(|x| x == "--update");
            if kern::paket::umgeleitet() && a.last().map(String::as_str) != Some(kern::paket::DRAUSSEN) {
                // below another app's package the sign that it was quit would be a private copy
                kern::paket::draussen_rufen(if update { "beenden --update" } else { "beenden" })?;
                let t = Instant::now();
                while client::laeuft() && t.elapsed() < Duration::from_secs(15) {
                    std::thread::sleep(Duration::from_millis(300));
                }
                return Ok(());
            }
            if !client::beenden(!update, Duration::from_secs(10)) {
                bail!("The service does not end.");
            }
            Ok(())
        }
        "einstellen" => {
            let mut e = Einstellungen::laden();
            for kv in &a[1..] {
                let Some((k, v)) = kv.split_once('=') else { bail!("{kv}: expected name=value") };
                let ja = matches!(v, "ja" | "an" | "1" | "true");
                match k {
                    "notizen" => e.notizen = (v != "aus").then(|| PathBuf::from(v)),
                    "modelle" => e.modelle = Some(PathBuf::from(v)),
                    "datenbank" => e.datenbank = Some(PathBuf::from(v)),
                    "verlaeufe" => e.verlaeufe = ja,
                    "verlaeufe_codex" => e.verlaeufe_codex = ja,
                    "grafikkarte" => e.grafikkarte = ja,
                    "einblenden_ab" => e.einblenden_ab = v.parse()?,
                    "leistung" if matches!(v, "leise" | "kurz" | "voll") => e.leistung = v.into(),
                    "leistung" => bail!("power: quiet, brief or full"),
                    _ => bail!("unknown setting: {k}"),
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
            println!("{n} vectors taken over");
            Ok(())
        }
        "aufraeumen" => {
            // Used by the uninstaller and by the window. Never by an update.
            let hat = |w: &str| a[1..].iter().any(|x| x == w);
            if hat("--check") {
                // is there knowledge the uninstaller has to ask about?
                std::process::exit(if entfernen::wissen().is_some() { 0 } else { 3 });
            }
            if hat("--rest") {
                // the window that asked for the removal is just closing
                std::thread::sleep(Duration::from_secs(3));
                entfernen::fenster_rest();
                return Ok(());
            }
            if kern::paket::umgeleitet() {
                bail!("Please run this in a terminal of your own, not inside another app: Windows would keep the changes in a private copy.");
            }
            let b = entfernen::alles(hat("--wissen"), hat("--alle-konten"));
            if hat("--json") {
                println!("{}", json!({"fehler": b.fehler, "notizen": b.notizen, "wissen": b.wissen}));
                return Ok(());
            }
            println!("Everything Neurogram had set up is undone. Restart AI tools that are open.");
            if let Some(p) = &b.notizen {
                println!("Notes that existed only in the knowledge file are now in: {}", p.display());
            }
            if let Some(p) = &b.wissen {
                println!("The knowledge is kept: {}\nTo delete it too: ngr cleanup --knowledge", p.display());
            }
            for f in &b.fehler {
                eprintln!("Not undone: {f}");
            }
            Ok(())
        }
        "verbinden" | "trennen" => {
            let orte = anbinden::Orte::echt();
            match a.get(1).map(String::as_str) {
                Some("claude") if befehl == "verbinden" => {
                    wunsch_claude(true)?;
                    claude::hook_eintragen()?;
                    println!("Claude Code: hooks entered, tools: {}", claude::werkzeuge_eintragen()?);
                }
                Some("claude") => {
                    wunsch_claude(false)?;
                    claude::hook_austragen()?;
                    claude::werkzeuge_austragen();
                }
                Some(id) => {
                    let hat = |x: &str| a.iter().any(|y| y == x);
                    anbinden::setzen(&orte, id, befehl == "verbinden", hat("--hooks"), hat("--hinweis"))?;
                    println!("{}", if befehl == "verbinden" { "Connected. Restart the tool once." } else { "Disconnected." });
                    if anbinden::hooks_warten(&orte, id) {
                        println!("At its next start Codex asks about the new hooks (“Hooks need review”). Only after you approve them does Neurogram add memories there by itself.");
                    }
                }
                None => {
                    println!("{:<16} {:<20} {:<12} {}", "Id", "Tool", "State", "File");
                    for w in anbinden::stand(&orte).as_array().into_iter().flatten() {
                        let s = if w["verbunden"] == true { "connected" } else if w["da"] == true { "found" } else { "-" };
                        println!("{:<16} {:<20} {:<12} {}", w["id"].as_str().unwrap_or(""), w["name"].as_str().unwrap_or(""), s, w["datei"].as_str().unwrap_or(""));
                    }
                    println!("\nFor another tool with MCP:\n{}", anbinden::schnipsel());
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
                println!("Tools entered: {}", claude::werkzeuge_eintragen()?);
            }
            Ok(())
        }
        _ => {
            println!("{HILFE}");
            Ok(())
        }
    }
}
