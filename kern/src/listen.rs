//! The lists of models and games. They are files of this repository (`listen/*.json`): every build
//! carries them, and the window fetches the newest ones from GitHub once a day together with the
//! look for updates. So a new model or game arrives without a new version of Neurogram, and
//! without the internet the lists of the build are used.
//!
//! A fetched list can only add models. What the build knows about a model (address, checksum)
//! always wins, and a new one counts only with a fixed revision and a checksum for every file.
//! Addresses are put together here, a list can not name one of its own.
//!
//! Many more games come from the list Discord recognises them by. It is not ours to pass on, so
//! it is neither in this repository nor in a build: every computer fetches it from Discord itself,
//! once a week, if the setting `spiele_discord` is on. Nobody needs Discord or an account for it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use anyhow::{Result, anyhow, bail};
use serde::Deserialize;
use serde_json::Value;

use crate::{katalog, lernmodell, pfade, system};

const ORT: &str = "https://raw.githubusercontent.com/2ndSky95/neurogram/main/listen/";
const MODELLE: &str = include_str!("../../listen/modelle.json");
const SPIELE: &str = include_str!("../../listen/spiele.json");
/// No list is anywhere near this large.
const HOECHSTENS: u64 = 1 << 20;

const DISCORD: &str = "https://discord.com/api/v9/applications/detectable";
/// Discord's list has 13 MB; what is kept of it, under 1 MB.
const DISCORD_HOECHSTENS: u64 = 64 << 20;
const DISCORD_ALLE: Duration = Duration::from_secs(7 * 24 * 3600);
/// Fewer programs than this: that was not the list.
const DISCORD_MINDESTENS: usize = 1000;

/// Program (as in `system::Spiele`) -> name of the game.
pub type Programme = BTreeMap<String, String>;

pub struct Modelle {
    pub suche: Vec<katalog::Eintrag>,
    pub lernen: Vec<lernmodell::Eintrag>,
}

/// One list: the build's own, and the fetched one if that is not older.
struct Liste<T> {
    datei: &'static str,
    eingebaut: &'static str,
    /// Reads a list on top of the build's own (None = this is the build's own).
    lesen: fn(&Value, Option<&T>) -> Result<T>,
    /// What is in use, and the time of the fetched file it was read from.
    jetzt: Mutex<Option<(Option<SystemTime>, Arc<T>)>>,
}

static MODELL_LISTE: Liste<&'static Modelle> = Liste { datei: "modelle.json", eingebaut: MODELLE, lesen: modelle_lesen, jetzt: Mutex::new(None) };
static SPIEL_LISTE: Liste<system::Spiele> = Liste { datei: "spiele.json", eingebaut: SPIELE, lesen: spiele_lesen, jetzt: Mutex::new(None) };
static DISCORD_LISTE: Liste<Programme> = Liste { datei: "spiele-discord.json", eingebaut: "{}", lesen: programme_lesen, jetzt: Mutex::new(None) };

pub fn modelle() -> &'static Modelle {
    *MODELL_LISTE.holen(&ordner())
}

pub fn spiele() -> Arc<system::Spiele> {
    SPIEL_LISTE.holen(&ordner())
}

/// What was fetched from Discord, empty if nothing was.
pub fn spiele_discord() -> Arc<Programme> {
    DISCORD_LISTE.holen(&ordner())
}

fn ordner() -> PathBuf {
    pfade::daten().join("listen")
}

/// Fetches the newest lists. A list that can not be used is not kept.
pub fn aktualisieren() -> Result<()> {
    let o = ordner();
    MODELL_LISTE.aktualisieren(ORT, &o)?;
    SPIEL_LISTE.aktualisieren(ORT, &o)
}

/// The day a list was changed, as a number: 20261223.
fn stand(v: &Value) -> u64 {
    v["stand"].as_u64().unwrap_or(0)
}

impl<T> Liste<T> {
    fn eigene(&self) -> (Value, T) {
        let v: Value = serde_json::from_str(self.eingebaut).expect("list of the build");
        let t = (self.lesen)(&v, None).expect("list of the build");
        (v, t)
    }

    /// A fetched list on top of the build's own. A list older than this build is of no use.
    fn neuere(&self, text: &str) -> Result<T> {
        let v: Value = serde_json::from_str(text)?;
        let (alt, eigene) = self.eigene();
        if stand(&v) < stand(&alt) {
            bail!("{}: älter als dieses Neurogram", self.datei);
        }
        (self.lesen)(&v, Some(&eigene))
    }

    /// Reads again only when the fetched file changed; what was read before stays valid.
    fn holen(&self, ordner: &Path) -> Arc<T> {
        let datei = ordner.join(self.datei);
        let zeit = std::fs::metadata(&datei).and_then(|m| m.modified()).ok();
        let mut jetzt = self.jetzt.lock().unwrap_or_else(|p| p.into_inner());
        if let Some((z, t)) = &*jetzt {
            if *z == zeit {
                return t.clone();
            }
        }
        let neu = zeit.and_then(|_| std::fs::read_to_string(&datei).ok()).and_then(|t| self.neuere(&t).ok()).unwrap_or_else(|| self.eigene().1);
        let t = Arc::new(neu);
        *jetzt = Some((zeit, t.clone()));
        t
    }

    fn aktualisieren(&self, ort: &str, ordner: &Path) -> Result<()> {
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).build().into();
        let text = agent
            .get(&format!("{ort}{}", self.datei))
            .header("User-Agent", "Neurogram")
            .call()
            .map_err(|e| anyhow!("GitHub ist nicht erreichbar: {e}"))?
            .into_body()
            .into_with_config()
            .limit(HOECHSTENS)
            .read_to_string()?;
        self.neuere(&text)?;
        let datei = ordner.join(self.datei);
        if std::fs::read_to_string(&datei).is_ok_and(|da| da == text) {
            return Ok(());
        }
        ablegen(&datei, &text)
    }
}

/// The service may be reading: it sees the old file or the new one, never half of it.
fn ablegen(datei: &Path, text: &str) -> Result<()> {
    std::fs::create_dir_all(datei.parent().unwrap_or(Path::new(".")))?;
    let teil = datei.with_extension("teil");
    std::fs::write(&teil, text)?;
    std::fs::rename(&teil, datei)?;
    Ok(())
}

// --- models ------------------------------------------------------------------------------------

/// The entries of one part. In the build's own list every entry has to be right; in a fetched one
/// an entry that this version does not understand is left out.
fn eintraege<T: serde::Deserialize<'static>>(liste: &Value, eigene: Option<&[T]>, name: fn(&T) -> &str, pruefen: fn(&T) -> Result<()>) -> Result<Vec<T>> {
    let mut neu: Vec<T> = Vec::new();
    for v in liste.as_array().ok_or_else(|| anyhow!("keine Liste"))? {
        if eigene.is_some() && !fuer_uns(v["ab"].as_str().unwrap_or("0"), env!("CARGO_PKG_VERSION")) {
            continue;
        }
        // the entries live as long as the program, like those of the build
        let text: &'static str = Box::leak(v.to_string().into_boxed_str());
        let e = serde_json::from_str::<T>(text).map_err(anyhow::Error::from).and_then(|e| pruefen(&e).map(|()| e));
        match (e, eigene) {
            (Ok(e), _) => {
                let gleich = |a: &T| name(a).eq_ignore_ascii_case(name(&e));
                if !neu.iter().any(gleich) && !eigene.is_some_and(|l| l.iter().any(gleich)) {
                    neu.push(e);
                }
            }
            (Err(f), None) => bail!("{}: {f}", v["name"]),
            (Err(_), Some(_)) => {}
        }
    }
    Ok(neu)
}

fn modelle_lesen(v: &Value, eigene: Option<&&'static Modelle>) -> Result<&'static Modelle> {
    let eigene = eigene.copied();
    let mut m = Modelle {
        suche: eintraege(&v["suche"], eigene.map(|m| &m.suche[..]), |e| e.name, katalog::Eintrag::pruefen)?,
        lernen: eintraege(&v["lernen"], eigene.map(|m| &m.lernen[..]), |e| e.name, lernmodell::Eintrag::pruefen)?,
    };
    // both kinds share the models folder: one name, one model
    let vergeben = |n: &str, l: &Modelle| l.suche.iter().any(|e| e.name.eq_ignore_ascii_case(n)) || l.lernen.iter().any(|e| e.name.eq_ignore_ascii_case(n));
    if let Some(eigene) = eigene {
        m.suche.retain(|e| !vergeben(e.name, eigene));
        m.lernen.retain(|e| !vergeben(e.name, eigene));
    }
    let suche: Vec<&str> = m.suche.iter().map(|e| e.name).collect();
    m.lernen.retain(|e| !suche.iter().any(|n| n.eq_ignore_ascii_case(e.name)));
    if let Some(eigene) = eigene {
        m.suche.splice(0..0, eigene.suche.iter().cloned());
        m.lernen.splice(0..0, eigene.lernen.iter().cloned());
    }
    // entries are handed out for good; a list changes rarely and is small
    Ok(Box::leak(Box::new(m)))
}

/// "0.8" and "0.7.1" for 0.7.0: not yet.
fn fuer_uns(ab: &str, hier: &str) -> bool {
    let z = |v: &str| v.split('.').map(|t| t.parse::<u64>().unwrap_or(u64::MAX)).chain([0, 0, 0]).take(3).collect::<Vec<_>>();
    z(ab) <= z(hier)
}

/// Name of a model: it becomes a folder.
pub(crate) fn name_ok(n: &str) -> bool {
    pfad_ok(n) && !n.contains('/') && n.len() <= 64 && !n.to_lowercase().starts_with("llama-")
}

/// Path of a file in a repository, or a plain name: nothing that leads out of its folder.
pub(crate) fn pfad_ok(p: &str) -> bool {
    p.split('/').all(|t| {
        t.starts_with(|c: char| c.is_ascii_alphanumeric()) && !t.ends_with('.') && !t.contains("..") && t.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}

fn hex(s: &str, laenge: usize) -> bool {
    s.len() == laenge && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

pub(crate) fn summe_ok(s: &str) -> bool {
    hex(s, 64)
}

/// A repository on Hugging Face at one fixed state: what its owner uploads later changes nothing.
pub(crate) fn repo_ok(repo: &str, revision: &str) -> bool {
    repo.split('/').count() == 2 && pfad_ok(repo) && hex(revision, 40)
}

pub(crate) fn adresse(repo: &str, revision: &str, datei: &str) -> String {
    format!("https://huggingface.co/{repo}/resolve/{revision}/{datei}")
}

// --- games -------------------------------------------------------------------------------------

/// The games are taken from the newer list as a whole: a wrong entry can be taken out as well.
fn spiele_lesen(v: &Value, _: Option<&system::Spiele>) -> Result<system::Spiele> {
    let klein = |v: &Value| v.as_str().map(str::to_lowercase).filter(|t| !t.is_empty() && t.len() <= 200).ok_or_else(|| anyhow!("kein Name: {v}"));
    let reihe = |v: &Value| v.as_array().filter(|a| !a.is_empty()).ok_or_else(|| anyhow!("keine Liste: {v}"))?.iter().map(klein).collect::<Result<Vec<_>>>();
    let ordner = v["ordner"].as_array().filter(|a| !a.is_empty()).ok_or_else(|| anyhow!("ordner fehlt"))?.iter().map(reihe).collect::<Result<_>>()?;
    Ok(system::Spiele { ordner, kein_spiel: reihe(&v["kein_spiel"])?, kein_programm: reihe(&v["kein_programm"])?, programme: programme_lesen(v, None).and_then(|p| if p.is_empty() { Err(anyhow!("programme fehlt")) } else { Ok(p) })? })
}

fn programme_lesen(v: &Value, _: Option<&Programme>) -> Result<Programme> {
    let Some(programme) = v.get("programme") else { return Ok(Programme::new()) };
    programme
        .as_object()
        .ok_or_else(|| anyhow!("programme fehlt"))?
        .iter()
        .map(|(p, n)| {
            let n = n.as_str().filter(|n| !n.trim().is_empty() && n.len() <= 100).ok_or_else(|| anyhow!("{p}: kein Name"))?;
            if p.is_empty() || p.starts_with('/') || p.contains('\\') || p.to_lowercase().ends_with(".exe") {
                bail!("{p}: ohne .exe und mit / schreiben");
            }
            Ok((p.to_lowercase(), n.to_string()))
        })
        .collect()
}

/// Fetches Discord's list if the last one is a week old.
pub fn discord_aktualisieren() -> Result<()> {
    discord_holen(DISCORD, &ordner().join(DISCORD_LISTE.datei))
}

/// The user does not want it (any more).
pub fn discord_weg() {
    let _ = std::fs::remove_file(ordner().join(DISCORD_LISTE.datei));
}

fn discord_holen(url: &str, datei: &Path) -> Result<()> {
    if std::fs::metadata(datei).and_then(|m| m.modified()).is_ok_and(|z| z.elapsed().is_ok_and(|a| a < DISCORD_ALLE)) {
        return Ok(());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(120))).build().into();
    let antwort = agent.get(url).header("User-Agent", "Neurogram").call()?;
    let ein = std::io::BufReader::new(antwort.into_body().into_with_config().limit(DISCORD_HOECHSTENS).reader());
    let programme = discord_auswerten(serde_json::from_reader(ein)?);
    if programme.len() < DISCORD_MINDESTENS {
        bail!("zu wenige Spiele: {}", programme.len());
    }
    ablegen(datei, &serde_json::json!({ "programme": programme }).to_string())
}

#[derive(Deserialize)]
struct DiscordSpiel {
    name: String,
    executables: Option<Vec<DiscordProgramm>>,
}

#[derive(Deserialize)]
struct DiscordProgramm {
    name: String,
    os: Option<String>,
    is_launcher: Option<bool>,
}

/// Keeps what is needed to recognise a game on Windows. Names that start with ">" would need the
/// program's arguments as well, a launcher is no game yet, and other files are no programs.
fn discord_auswerten(spiele: Vec<DiscordSpiel>) -> Programme {
    let mut aus = Programme::new();
    for s in spiele {
        let name: String = s.name.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string();
        if name.is_empty() || name.len() > 100 {
            continue;
        }
        for p in s.executables.unwrap_or_default() {
            let datei = p.name.to_lowercase().replace('\\', "/");
            let Some(datei) = datei.strip_suffix(".exe").map(|d| d.trim_start_matches('/')) else { continue };
            if p.os.as_deref() == Some("win32") && p.is_launcher != Some(true) && !datei.starts_with('>') && !datei.is_empty() && !datei.ends_with(".exe") {
                aus.entry(datei.to_string()).or_insert_with(|| name.clone());
            }
        }
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn eigene() -> &'static Modelle {
        MODELL_LISTE.eigene().1
    }

    /// What the file in the repository has to fulfil, also for Neurograms that fetch it.
    #[test]
    fn listen_des_repos_sind_richtig() {
        let (v, m) = MODELL_LISTE.eigene();
        assert_eq!((m.suche.len(), m.lernen.len()), (v["suche"].as_array().unwrap().len(), v["lernen"].as_array().unwrap().len()), "a name twice");
        let (s, spiele) = SPIEL_LISTE.eigene();
        assert_eq!(spiele.programme.len(), s["programme"].as_object().unwrap().len(), "a game twice");
        for v in [&v, &s] {
            assert!(chrono::NaiveDate::parse_from_str(&stand(v).to_string(), "%Y%m%d").is_ok());
        }
        assert!(MODELLE.len().max(SPIELE.len()) < HOECHSTENS as usize / 2);
    }

    fn lernmodell(name: &str) -> Value {
        json!({"name": name, "titel": "N", "hersteller": "h", "lizenz": "MIT", "text": "t", "laden_mb": 1, "speicher_mb": 1,
            "repo": "a/b", "revision": "a".repeat(40), "datei": "n.gguf", "summe": "b".repeat(64)})
    }

    fn mit(lernen: Vec<Value>) -> Result<&'static Modelle> {
        MODELL_LISTE.neuere(&json!({"stand": 99990101, "suche": [], "lernen": lernen}).to_string())
    }

    #[test]
    fn neue_modelle_nur_mit_fester_adresse_und_pruefsumme() {
        let n = eigene().lernen.len();
        let m = mit(vec![lernmodell("neu-1b")]).unwrap();
        assert_eq!(m.lernen.len(), n + 1);
        assert_eq!(m.lernen[n].url(), format!("https://huggingface.co/a/b/resolve/{}/n.gguf", "a".repeat(40)));
        assert_eq!(m.suche.len(), eigene().suche.len());
        for (feld, wert) in [
            ("revision", "main"), ("summe", ""), ("summe", "xyz"), ("repo", "a/../b"), ("repo", "https://boese.example/a"), ("repo", "a"),
            ("datei", "../n.gguf"), ("datei", "x/n.gguf"), ("datei", "n.exe"), ("datei", "C:n.gguf"), ("name", ".."), ("name", ""), ("name", "a/b"),
            ("name", "a\\b"), ("name", "llama-b1"), ("name", "x."), ("name", "bge-m3"), ("ab", "999.0.0"), ("ab", "unsinn"),
        ] {
            let mut v = lernmodell("neu-1b");
            v[feld] = wert.into();
            assert_eq!(mit(vec![v]).unwrap().lernen.len(), n, "{feld}: {wert}");
        }
        for feld in ["summe", "revision", "repo", "datei"] {
            let mut v = lernmodell("neu-1b");
            v.as_object_mut().unwrap().remove(feld);
            assert_eq!(mit(vec![v]).unwrap().lernen.len(), n, "ohne {feld}");
        }
    }

    #[test]
    fn eingebaute_modelle_bleiben_wie_sie_sind() {
        let alt = eigene();
        let m = mit(vec![lernmodell(alt.lernen[0].name), lernmodell(&alt.lernen[0].name.to_uppercase())]).unwrap();
        assert_eq!(m.lernen.len(), alt.lernen.len());
        assert_eq!(m.lernen[0].url(), alt.lernen[0].url());
        // gone from the list, still in the build
        assert_eq!(mit(vec![]).unwrap().lernen.len(), alt.lernen.len());
    }

    #[test]
    fn suchmodell_braucht_jede_pruefsumme() {
        let mut v = serde_json::from_str::<Value>(MODELLE).unwrap()["suche"][1].clone();
        v["name"] = "neu".into();
        let mit = |v: &Value| MODELL_LISTE.neuere(&json!({"stand": 99990101, "suche": [v], "lernen": []}).to_string()).unwrap().suche.len() - eigene().suche.len();
        assert_eq!(mit(&v), 1);
        let mut ohne = v.clone();
        ohne["quelle"]["summen"].as_object_mut().unwrap().remove("tokenizer.json");
        assert_eq!(mit(&ohne), 0);
        v["quelle"]["art"] = "kommt-spaeter".into();
        assert_eq!(mit(&v), 0);
    }

    #[test]
    fn ab_welcher_version() {
        assert!(fuer_uns("0", "0.7.0") && fuer_uns("0.7", "0.7.0") && fuer_uns("0.9.3", "0.10.0"));
        assert!(!fuer_uns("0.8", "0.7.9") && !fuer_uns("x", "0.7.0"));
    }

    /// Fetched, used, and without a usable file the build's own list again.
    #[test]
    fn geholt_benutzt_und_ersetzt() {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let ort = format!("http://127.0.0.1:{}/", l.local_addr().unwrap().port());
        let antwort = std::sync::Arc::new(Mutex::new(String::new()));
        let a = antwort.clone();
        std::thread::spawn(move || {
            use std::io::{BufRead, Write};
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut zeilen = std::io::BufReader::new(s.try_clone().unwrap()).lines();
                while zeilen.next().is_some_and(|z| z.is_ok_and(|z| !z.is_empty())) {}
                let t = a.lock().unwrap().clone();
                let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{t}", t.len());
            }
        });
        let o = std::env::temp_dir().join(format!("ng-listen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        let liste: Liste<system::Spiele> = Liste { datei: "spiele.json", eingebaut: SPIELE, lesen: spiele_lesen, jetzt: Mutex::new(None) };
        let eigene = liste.eigene().1.programme.len();
        assert_eq!(liste.holen(&o).programme.len(), eigene);

        let neu = |stand: u64| json!({"stand": stand, "ordner": [["x"]], "kein_spiel": ["y"], "kein_programm": ["z"], "programme": {"Neu": "Neues Spiel"}}).to_string();
        *antwort.lock().unwrap() = neu(99990101);
        liste.aktualisieren(&ort, &o).unwrap();
        assert_eq!(liste.holen(&o).programme.get("neu").map(String::as_str), Some("Neues Spiel"));
        // a broken, an old and a far too large one change nothing
        for schlecht in ["<html>".to_string(), neu(20200101), format!("{}{}", neu(99990102), " ".repeat(HOECHSTENS as usize))] {
            *antwort.lock().unwrap() = schlecht;
            assert!(liste.aktualisieren(&ort, &o).is_err());
            assert_eq!(liste.holen(&o).programme.len(), 1);
        }
        std::fs::remove_dir_all(&o).unwrap();
        assert_eq!(liste.holen(&o).programme.len(), eigene);
    }

    #[test]
    fn von_discord_bleibt_was_ein_spiel_erkennt() {
        let p = |name: &str, os: &str, launcher: bool| json!({"name": name, "os": os, "is_launcher": launcher});
        let liste = json!([
            {"id": "1", "name": "Spiel\u{7} Eins", "executables": [p("Win64/Eins.exe", "win32", false), p("start.exe", "win32", true), p("eins.app", "darwin", false)]},
            {"id": "2", "name": "Zwei", "executables": [p(">javaw.exe", "win32", false), p("zwei.dll", "win32", false), p("win64/eins.exe", "win32", false), p(".exe", "win32", false)]},
            {"id": "3", "name": "Ohne", "executables": null},
            {"id": "4", "name": "Auch ohne"},
        ]);
        let programme = discord_auswerten(serde_json::from_value(liste).unwrap());
        assert_eq!(programme.into_iter().collect::<Vec<_>>(), [("win64/eins".to_string(), "Spiel Eins".to_string())]);
    }

    /// Needs the internet, like the next one.
    #[test]
    #[ignore]
    fn discord_echt() {
        let o = std::env::temp_dir().join(format!("ng-discord-{}", std::process::id()));
        let liste: Liste<Programme> = Liste { datei: "d.json", eingebaut: "{}", lesen: programme_lesen, jetzt: Mutex::new(None) };
        assert!(liste.holen(&o).is_empty());
        discord_holen(DISCORD, &o.join("d.json")).unwrap();
        let p = liste.holen(&o);
        println!("{} programs, {} bytes", p.len(), std::fs::metadata(o.join("d.json")).unwrap().len());
        assert!(p.len() > 5000 && p.get("hearthstone").is_some_and(|n| n == "Hearthstone"));
        // a week long nobody is asked again
        discord_holen("http://127.0.0.1:1/", &o.join("d.json")).unwrap();
        std::fs::remove_dir_all(&o).unwrap();
    }

    /// Asks Hugging Face and GitHub whether every file is there with the checksum of the list.
    /// Needs the internet: `cargo test -p neurogram-kern listen -- --ignored`
    #[test]
    #[ignore]
    fn dateien_im_netz_haben_die_pruefsumme() {
        use sha2::{Digest, Sha256};
        let m = eigene();
        let mut alle: Vec<(String, String)> = m.lernen.iter().map(|e| (e.url(), e.summe.to_string())).collect();
        for e in &m.suche {
            for gpu in [true, false] {
                alle.extend(e.dateien(gpu).unwrap_or_default().into_iter().map(|d| (d.url, d.summe)));
            }
        }
        alle.sort();
        alle.dedup();
        // our own files: GitHub names their checksums in the release
        let release = ureq::get("https://api.github.com/repos/2ndSky95/neurogram/releases/tags/modelle-1").header("User-Agent", "Neurogram").call().unwrap().into_body().read_to_string().unwrap();
        let release: Value = serde_json::from_str(&release).unwrap();
        let eigen = |url: &str| release["assets"].as_array()?.iter().find(|a| a["browser_download_url"] == url)?["digest"].as_str()?.strip_prefix("sha256:").map(str::to_string);
        let agent: ureq::Agent = ureq::Agent::config_builder().max_redirects(0).http_status_as_error(false).timeout_global(Some(Duration::from_secs(60))).build().into();
        let ist = |url: &str| -> Option<String> {
            if url.starts_with("https://github.com/") {
                return eigen(url);
            }
            // large files: Hugging Face names the checksum; the others are small enough to fetch
            let kopf = agent.head(url).call().ok()?;
            let genannt = kopf.headers().get("x-linked-etag").and_then(|v| v.to_str().ok()).map(|t| t.trim_matches('"').to_string());
            genannt.filter(|t| summe_ok(t)).or_else(|| {
                let mut h = Sha256::new();
                std::io::copy(&mut ureq::get(url).call().ok()?.into_body().into_reader(), &mut h).ok()?;
                Some(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
            })
        };
        let schlecht: Vec<String> = std::thread::scope(|s| {
            let ist = &ist;
            let alle: Vec<_> = alle.iter().map(|(url, soll)| s.spawn(move || (ist(url).as_ref() != Some(soll)).then(|| url.clone()))).collect();
            alle.into_iter().filter_map(|f| f.join().unwrap()).collect()
        });
        assert!(schlecht.is_empty(), "{}", schlecht.join("\n"));
        println!("{} files", alle.len());
    }
}
