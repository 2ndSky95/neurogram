//! The learning model: a small language model that runs on this computer, so that learning from
//! conversations costs no tokens and nothing leaves the machine.
//!
//! Neurogram fetches two things when the user picks a model: the program that runs it
//! (llama.cpp's server, MIT) and the model (one GGUF file). Both come from fixed addresses and are
//! only used if their checksum is the one written here.
//!
//! It is loaded only while there is something to learn. The helper stops it as soon as it has
//! nothing to do, a game starts or the user frees the memory; the service stops it when it ends.
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow, bail};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::pfade::Einstellungen;

/// The value of `lernen` and `verdichten` that stands for this model.
pub const EIGEN: &str = "eigen";

#[derive(Serialize, Clone, Copy)]
pub struct Eintrag {
    /// Folder name under the models folder.
    pub name: &'static str,
    pub titel: &'static str,
    pub hersteller: &'static str,
    pub lizenz: &'static str,
    pub text: &'static str,
    /// Download, and memory while it learns, in MB.
    pub laden_mb: u32,
    pub speicher_mb: u32,
    #[serde(skip)]
    datei: &'static str,
    #[serde(skip)]
    url: &'static str,
    #[serde(skip)]
    summe: &'static str,
}

/// From small to large.
pub const KATALOG: [Eintrag; 3] = [
    Eintrag {
        name: "qwen3.5-2b",
        titel: "Qwen 3.5 2B",
        text: "Für kleine und ältere Rechner. Übersieht eher einmal etwas.",
        hersteller: "Alibaba",
        lizenz: "Apache 2.0",
        laden_mb: 1280,
        speicher_mb: 2300,
        datei: "Qwen3.5-2B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf",
        summe: "aaf42c8b7c3cab2bf3d69c355048d4a0ee9973d48f16c731c0520ee914699223",
    },
    Eintrag {
        name: "qwen3.5-4b",
        titel: "Qwen 3.5 4B",
        text: "Der gute Mittelweg für die meisten Rechner.",
        hersteller: "Alibaba",
        lizenz: "Apache 2.0",
        laden_mb: 2740,
        speicher_mb: 4000,
        datei: "Qwen3.5-4B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/main/Qwen3.5-4B-Q4_K_M.gguf",
        summe: "00fe7986ff5f6b463e62455821146049db6f9313603938a70800d1fb69ef11a4",
    },
    Eintrag {
        name: "qwen3.5-9b",
        titel: "Qwen 3.5 9B",
        text: "Am gründlichsten. Für Rechner mit einer großen Grafikkarte.",
        hersteller: "Alibaba",
        lizenz: "Apache 2.0",
        laden_mb: 5680,
        speicher_mb: 7300,
        datei: "Qwen3.5-9B-Q4_K_M.gguf",
        url: "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/main/Qwen3.5-9B-Q4_K_M.gguf",
        summe: "03b74727a860a56338e042c4420bb3f04b2fec5734175f4cb9fa853daf52b7e8",
    },
];

pub fn eintrag(name: &str) -> Option<&'static Eintrag> {
    KATALOG.iter().find(|e| e.name == name)
}

/// The largest model this computer runs with room to spare for everything else. `karte_mb`: the
/// memory of its graphics card, 0 = none or not known.
pub fn vorschlag(karte_mb: u64, ram_mb: u64) -> &'static str {
    // on the card, or in main memory where the processor has to do it (slower, so no large one)
    if karte_mb >= 11_000 {
        "qwen3.5-9b"
    } else if karte_mb >= 5_500 || ram_mb >= 15_000 {
        "qwen3.5-4b"
    } else {
        "qwen3.5-2b"
    }
}

/// Version of the program that runs the model.
const BAU: &str = "b13171";
const BAU_URL: &str = "https://github.com/ggml-org/llama.cpp/releases/download";

/// The package for this computer and its checksum. The Vulkan ones run on every maker's graphics
/// card and also carry the part for the processor.
fn paket() -> Option<(&'static str, &'static str)> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some(("bin-win-vulkan-x64.zip", "71436f810fce3195ce5f90603184cc14da31f5401c60d1624ef8c723ff74a0cd")),
        ("linux", "x86_64") => Some(("bin-ubuntu-vulkan-x64.tar.gz", "40233e459624654c2d05cc4e43df51c3072be4ac255e3d83e69380fe1a2708b0")),
        ("linux", "aarch64") => Some(("bin-ubuntu-vulkan-arm64.tar.gz", "ca976ee4314b0555021d4592864b46f0529731bb13defbcd88d3b035d03c139f")),
        ("macos", "aarch64") => Some(("bin-macos-arm64.tar.gz", "2aabc6be47f7287c30c734c6af2118a765b8e1db17bde84af3a34c134561d84b")),
        ("macos", "x86_64") => Some(("bin-macos-x64.tar.gz", "bae9cd399cb4d676a85c736edbc7c0ef4e186a5be615efd0b8d17bdaaff04b86")),
        _ => None,
    }
}

fn programm_ordner(modelle: &Path) -> PathBuf {
    modelle.join(format!("llama-{BAU}"))
}

/// The server program inside its folder; the packages differ in how deep it lies.
fn programm(modelle: &Path) -> Option<PathBuf> {
    let name = if cfg!(windows) { "llama-server.exe" } else { "llama-server" };
    let ordner = programm_ordner(modelle);
    let direkt = ordner.join(name);
    if direkt.is_file() {
        return Some(direkt);
    }
    std::fs::read_dir(ordner).ok()?.flatten().map(|d| d.path().join(name)).find(|p| p.is_file())
}

/// The model is there but not the program: an update of Neurogram brought a newer one.
pub fn programm_fehlt(modelle: &Path, name: &str) -> bool {
    eintrag(name).is_some_and(|e| modelle.join(name).join(e.datei).is_file()) && programm(modelle).is_none()
}

/// Is everything there to run this model?
pub fn da(modelle: &Path, name: &str) -> bool {
    eintrag(name).is_some_and(|e| modelle.join(name).join(e.datei).is_file()) && programm(modelle).is_some()
}

/// The models for the window.
pub fn liste(modelle: &Path) -> Vec<Value> {
    KATALOG
        .iter()
        .map(|e| {
            let mut v = serde_json::to_value(e).unwrap_or_default();
            v["da"] = da(modelle, e.name).into();
            v
        })
        .collect()
}

// --- fetching ----------------------------------------------------------------------------------

fn summe(datei: &Path) -> Result<String> {
    let mut f = std::fs::File::open(datei)?;
    let (mut h, mut puffer) = (Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = f.read(&mut puffer)?;
        if n == 0 {
            break;
        }
        h.update(&puffer[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Fetches one file and checks it. What a broken download left behind is continued, not repeated.
fn datei_holen(url: &str, ziel: &Path, soll: &str, melden: &dyn Fn(u64, u64)) -> Result<()> {
    if ziel.is_file() {
        return Ok(());
    }
    std::fs::create_dir_all(ziel.parent().unwrap_or(Path::new(".")))?;
    let teil = ziel.with_file_name(format!("{}.teil", ziel.file_name().unwrap_or_default().to_string_lossy()));
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(30))).http_status_as_error(false).build().into();
    let da = std::fs::metadata(&teil).map(|m| m.len()).unwrap_or(0);
    let mut anfrage = agent.get(url).header("User-Agent", "Neurogram");
    if da > 0 {
        anfrage = anfrage.header("Range", &format!("bytes={da}-"));
    }
    let antwort = anfrage.call().map_err(|f| anyhow!("Der Download ging nicht: {f}"))?;
    let code = antwort.status().as_u16();
    // 416: the part is already the whole file; the checksum decides
    if code != 416 {
        if code != 200 && code != 206 {
            bail!("Der Download ging nicht: {code}");
        }
        let mut stand = if code == 206 { da } else { 0 };
        let laenge = antwort.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        let gesamt = stand + laenge;
        let mut aus = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&teil)?;
        aus.set_len(stand)?;
        aus.seek(std::io::SeekFrom::End(0))?;
        let mut ein = antwort.into_body().into_reader();
        let (mut puffer, mut gemeldet) = (vec![0u8; 1 << 20], 0u64);
        loop {
            let n = ein.read(&mut puffer).map_err(|_| anyhow!("Der Download ist abgebrochen. Beim nächsten Versuch geht es dort weiter."))?;
            if n == 0 {
                break;
            }
            aus.write_all(&puffer[..n])?;
            stand += n as u64;
            if stand - gemeldet >= 8 << 20 {
                gemeldet = stand;
                melden(stand, gesamt);
            }
        }
        if stand < gesamt {
            bail!("Der Download ist abgebrochen. Beim nächsten Versuch geht es dort weiter.");
        }
    }
    if summe(&teil)? != soll {
        let _ = std::fs::remove_file(&teil);
        bail!("Die Prüfsumme stimmt nicht. Die Datei wurde gelöscht.");
    }
    std::fs::rename(&teil, ziel)?;
    Ok(())
}

/// Unpacks with the system's own tar; Windows has one since 2018 that also reads zip files.
fn auspacken(paket: &Path, ziel: &Path) -> Result<()> {
    let tar = if cfg!(windows) {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join("tar.exe")
    } else {
        "tar".into()
    };
    // into a folder of its own first: a half unpacked program must not look like a whole one
    let neu = ziel.with_extension("neu");
    let _ = std::fs::remove_dir_all(&neu);
    std::fs::create_dir_all(&neu)?;
    let mut c = Command::new(tar);
    c.arg("-xf").arg(paket).arg("-C").arg(&neu);
    ohne_fenster(&mut c);
    let o = c.output().map_err(|f| anyhow!("Auspacken ging nicht: {f}"))?;
    if !o.status.success() {
        bail!("Auspacken ging nicht: {}", String::from_utf8_lossy(&o.stderr).trim());
    }
    let _ = std::fs::remove_dir_all(ziel);
    std::fs::rename(&neu, ziel)?;
    Ok(())
}

/// Fetches a model and the program that runs it, whatever of it is missing.
pub fn holen(modelle: &Path, name: &str, melden: &dyn Fn(u64, u64)) -> Result<()> {
    // two clicks must not write into the same file
    static EINER: Mutex<()> = Mutex::new(());
    let _g = EINER.try_lock().map_err(|_| anyhow!("Es wird schon ein Lernmodell geladen."))?;
    let e = eintrag(name).ok_or_else(|| anyhow!("{name}: unbekanntes Modell"))?;
    let (paket, paket_summe) = paket().ok_or_else(|| anyhow!("Für dieses System gibt es kein Lernmodell."))?;
    if programm(modelle).is_none() {
        let ordner = programm_ordner(modelle);
        let datei = modelle.join(format!("llama-{BAU}-{paket}"));
        datei_holen(&format!("{BAU_URL}/{BAU}/llama-{BAU}-{paket}"), &datei, paket_summe, melden)?;
        auspacken(&datei, &ordner)?;
        let _ = std::fs::remove_file(&datei);
        if programm(modelle).is_none() {
            bail!("Auspacken ging nicht: {}", "llama-server");
        }
        // versions of earlier releases are of no use any more
        for d in std::fs::read_dir(modelle)?.flatten() {
            let n = d.file_name().to_string_lossy().to_string();
            if d.path().is_dir() && d.path() != ordner && n.strip_prefix("llama-b").is_some_and(|z| !z.is_empty() && z.bytes().all(|b| b.is_ascii_digit())) {
                let _ = std::fs::remove_dir_all(d.path());
            }
        }
    }
    datei_holen(e.url, &modelle.join(name).join(e.datei), e.summe, melden)
}

/// Removes a model's file; the last one takes the program along.
pub fn loeschen(modelle: &Path, name: &str) -> Result<()> {
    let e = eintrag(name).ok_or_else(|| anyhow!("{name}: unbekanntes Modell"))?;
    std::fs::remove_dir_all(modelle.join(e.name))?;
    if !KATALOG.iter().any(|e| modelle.join(e.name).join(e.datei).is_file()) {
        let _ = std::fs::remove_dir_all(programm_ordner(modelle));
    }
    Ok(())
}

fn ohne_fenster(c: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // no console window, and everything else on the computer goes first
        c.creation_flags(0x0800_0000 | 0x0000_4000);
    }
    #[cfg(not(windows))]
    let _ = c;
}

// --- running -----------------------------------------------------------------------------------

struct Laufend {
    kind: Child,
    name: String,
    adresse: String,
    schluessel: String,
    kontext: usize,
    karte: bool,
    #[cfg(windows)]
    _gruppe: windows::Gruppe,
}

impl Drop for Laufend {
    fn drop(&mut self) {
        let _ = self.kind.kill();
        let _ = self.kind.wait();
    }
}

static LAUFEND: Mutex<Option<Laufend>> = Mutex::new(None);
/// Freed by hand: the helper leaves the model alone until then.
static RUHE_BIS: Mutex<Option<Instant>> = Mutex::new(None);
/// So long a freed memory stays free.
const RUHE_NACH_HAND: Duration = Duration::from_secs(3600);

fn sperre<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

pub fn laeuft() -> bool {
    sperre(&LAUFEND).is_some()
}

/// Ends the model and gives its memory back. A question it is working on fails.
pub fn beenden() -> bool {
    sperre(&LAUFEND).take().is_some()
}

/// The user wants the memory now: stop, and do not come back by itself for an hour.
pub fn freigeben() -> bool {
    *sperre(&RUHE_BIS) = Some(Instant::now() + RUHE_NACH_HAND);
    beenden()
}

pub fn ruht() -> bool {
    sperre(&RUHE_BIS).is_some_and(|b| b > Instant::now())
}

/// The user asked for learning now: that ends the rest.
pub fn wecken() {
    *sperre(&RUHE_BIS) = None;
}

/// Graphics memory the running model holds, in MB (0 = none).
pub fn grafik_mb() -> u64 {
    let (pid, geschaetzt) = match &*sperre(&LAUFEND) {
        Some(l) => (l.kind.id(), if l.karte { eintrag(&l.name).map_or(0, |e| e.speicher_mb as u64) } else { 0 }),
        None => return 0,
    };
    #[cfg(windows)]
    if let Some(mb) = windows::grafik_mb(pid) {
        return mb;
    }
    let _ = pid;
    geschaetzt
}

/// Most characters of one conversation the model reads; more would need much more memory.
pub const LESEN_HOECHSTENS: u32 = 160_000;
/// Room for the answer and the instruction, in tokens.
const ANTWORT: usize = 3_000;

/// Room for text and answer in tokens: two characters per token is on the safe side for European
/// languages; for others the text is cut to fit (see `kuerzen`).
fn kontext(lesen_zeichen: u32) -> usize {
    (lesen_zeichen.clamp(30_000, LESEN_HOECHSTENS) as usize) / 2 + ANTWORT + 1_500
}

fn agent(sekunden: u64) -> ureq::Agent {
    // an own program on this computer: never through a proxy
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(sekunden))).proxy(None).http_status_as_error(false).build().into()
}

/// The last lines the program wrote, for an error the user can pass on.
fn letzte_zeilen(datei: &Path) -> String {
    let t = std::fs::read(datei).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    let z: Vec<&str> = t.lines().filter(|z| !z.trim().is_empty()).collect();
    z[z.len().saturating_sub(3)..].join(" | ").chars().take(400).collect()
}

/// Starts the program and waits until the model is loaded. It is in `LAUFEND` from the first moment
/// and the lock is only held briefly, so it can be stopped while it still loads.
fn starten(e: &Einstellungen) -> Result<()> {
    let modelle = e.modelle();
    let m = eintrag(&e.lern_modell).ok_or_else(|| anyhow!("Das Lernmodell ist noch nicht geladen."))?;
    let datei = modelle.join(m.name).join(m.datei);
    let programm = programm(&modelle).filter(|_| datei.is_file()).ok_or_else(|| anyhow!("Das Lernmodell ist noch nicht geladen."))?;
    let kontext = kontext(e.schreiber.lesen_zeichen);
    // a free port; the key keeps other programs on this computer out
    let port = std::net::TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port();
    let mut zufall = [0u8; 24];
    getrandom::fill(&mut zufall).map_err(|f| anyhow!("{f}"))?;
    let schluessel: String = zufall.iter().map(|b| format!("{b:02x}")).collect();
    let protokoll = crate::pfade::daten().join("lernmodell.log");
    std::fs::create_dir_all(crate::pfade::daten())?;
    let aus = std::fs::File::create(&protokoll)?;
    let mut c = Command::new(&programm);
    c.arg("--model").arg(&datei);
    c.args(["--host", "127.0.0.1", "--port", &port.to_string(), "--ctx-size", &kontext.to_string()]);
    // one question at a time, nothing kept for later, no thinking aloud, no web page, no downloads
    c.args(["--parallel", "1", "--cache-ram", "0", "--reasoning", "off", "--no-webui", "--offline"]);
    // should this service ever die without stopping it, it lets go of the memory by itself
    c.args(["--sleep-idle-seconds", "300"]);
    if !e.grafikkarte {
        c.args(["--device", "none"]);
    }
    c.env("LLAMA_API_KEY", &schluessel).current_dir(programm.parent().unwrap_or(&modelle));
    c.stdin(Stdio::null()).stdout(aus.try_clone()?).stderr(aus);
    ohne_fenster(&mut c);
    let kind = c.spawn().map_err(|f| anyhow!("Das Lernmodell startet nicht: {f}"))?;
    #[cfg(windows)]
    let gruppe = windows::Gruppe::mit(&kind);
    let adresse = format!("http://127.0.0.1:{port}");
    *sperre(&LAUFEND) = Some(Laufend {
        kind,
        name: m.name.into(),
        adresse: adresse.clone(),
        schluessel,
        kontext,
        karte: false,
        #[cfg(windows)]
        _gruppe: gruppe,
    });
    let bis = Instant::now() + Duration::from_secs(300);
    loop {
        let beendet = match sperre(&LAUFEND).as_mut() {
            Some(l) => l.kind.try_wait()?,
            None => bail!(UNTERBROCHEN),
        };
        if let Some(s) = beendet {
            // Windows: a library the program needs is missing (STATUS_DLL_NOT_FOUND)
            if s.code() == Some(0xC000_0135u32 as i32) {
                bail!("Dem Lernmodell fehlt „Microsoft Visual C++ Redistributable“ (x64). Es ist kostenlos bei Microsoft zu haben.");
            }
            bail!("Das Lernmodell startet nicht: {}", letzte_zeilen(&protokoll));
        }
        if agent(5).get(format!("{adresse}/health")).call().is_ok_and(|a| a.status().as_u16() == 200) {
            break;
        }
        if Instant::now() > bis {
            bail!("Das Lernmodell startet nicht: {}", letzte_zeilen(&protokoll));
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    let karte = e.grafikkarte && auf_karte(&std::fs::read(&protokoll).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default());
    match sperre(&LAUFEND).as_mut() {
        Some(l) => l.karte = karte,
        None => bail!(UNTERBROCHEN),
    }
    crate::pfade::melden(&format!("Lernmodell {} gestartet ({})", m.titel, if karte { "Grafikkarte" } else { "Prozessor" }));
    Ok(())
}

/// Did the program put layers of the model onto a graphics card? It says "offloaded 33/33 layers to GPU".
fn auf_karte(protokoll: &str) -> bool {
    protokoll.lines().filter_map(|z| z.split_once("offloaded ")).any(|(_, r)| r.split('/').next().and_then(|n| n.trim().parse::<u32>().ok()).is_some_and(|n| n > 0))
}

struct Zugang {
    adresse: String,
    schluessel: String,
    kontext: usize,
}

/// Starts the model unless it runs already.
fn bereit(e: &Einstellungen) -> Result<Zugang> {
    let passt = sperre(&LAUFEND).as_mut().is_some_and(|l| l.name == e.lern_modell && l.kontext >= kontext(e.schreiber.lesen_zeichen) && matches!(l.kind.try_wait(), Ok(None)));
    if !passt {
        beenden();
        if let Err(f) = starten(e) {
            beenden();
            return Err(f);
        }
    }
    let g = sperre(&LAUFEND);
    let l = g.as_ref().ok_or_else(|| anyhow!(UNTERBROCHEN))?;
    Ok(Zugang { adresse: l.adresse.clone(), schluessel: l.schluessel.clone(), kontext: l.kontext })
}

fn fragen(z: &Zugang, pfad: &str, anfrage: &Value) -> Result<Value> {
    let mut r = agent(1800)
        .post(format!("{}{pfad}", z.adresse))
        .header("Content-Type", "application/json")
        .header("Authorization", &format!("Bearer {}", z.schluessel))
        .send(anfrage.to_string())
        .map_err(|f| if laeuft() { anyhow!("Das Lernmodell antwortet nicht: {f}") } else { anyhow!(UNTERBROCHEN) })?;
    let code = r.status().as_u16();
    let text = r.body_mut().with_config().limit(64 << 20).read_to_string().map_err(|f| if laeuft() { anyhow!("{f}") } else { anyhow!(UNTERBROCHEN) })?;
    let v: Value = serde_json::from_str(&text).unwrap_or_default();
    if code != 200 {
        bail!("Das Lernmodell antwortet nicht: {}", v["error"]["message"].as_str().unwrap_or(&text).chars().take(300).collect::<String>());
    }
    Ok(v)
}

/// Said when the model was stopped on purpose while it worked: no failure, it goes on later.
pub const UNTERBROCHEN: &str = "Das Lernen wurde unterbrochen, um Speicher frei zu machen.";

/// The end of `text` that fits: `ist` tokens have to become at most `soll`.
fn kuerzen(text: &str, ist: usize, soll: usize) -> &str {
    if ist <= soll {
        return text;
    }
    let zeichen = text.chars().count();
    let weg = zeichen - zeichen * soll / ist.max(1);
    text.char_indices().nth(weg).map_or("", |(i, _)| &text[i..])
}

/// What the model answered and how much it read and wrote.
pub struct Antwort {
    pub text: String,
    pub ein: u64,
    pub aus: u64,
}

/// One instruction about one text. `form`: a JSON schema the answer has to follow.
pub fn schreiben(e: &Einstellungen, anweisung: &str, text: &str, form: Option<&Value>) -> Result<Antwort> {
    let z = bereit(e)?;
    let platz = z.kontext - ANTWORT - 200;
    let zaehlen = |t: &str| -> Result<usize> { Ok(fragen(&z, "/tokenize", &json!({"content": t}))?["tokens"].as_array().map_or(0, Vec::len)) };
    let frei = platz.saturating_sub(zaehlen(anweisung)?);
    let mut text = text;
    // the cut is an estimate, so look again; three rounds are plenty
    for _ in 0..3 {
        let ist = zaehlen(text)?;
        if ist <= frei {
            break;
        }
        text = kuerzen(text, ist, frei * 97 / 100);
    }
    // small models tend to stop after the first find
    let liste = if form.is_some() { " Go through the whole text from beginning to end. Every decision, correction, address or preference is an entry of its own: do not stop after the first one and do not mix two topics in one entry." } else { "" };
    let mut anfrage = json!({
        "messages": [
            {"role": "system", "content": format!("You are a careful note-taking assistant. Follow the instructions exactly. Never invent anything: write down only what the text says.{liste}")},
            {"role": "user", "content": format!("{anweisung}\n\n---\n{text}")},
        ],
        "temperature": e.schreiber.temperatur.clamp(0.0, 1.5),
        "max_tokens": ANTWORT,
        "chat_template_kwargs": {"enable_thinking": false},
    });
    if let Some(f) = form {
        anfrage["response_format"] = json!({"type": "json_schema", "json_schema": {"name": "antwort", "strict": true, "schema": f}});
    }
    let v = fragen(&z, "/v1/chat/completions", &anfrage)?;
    let wahl = &v["choices"][0];
    let t = wahl["message"]["content"].as_str().unwrap_or("").trim();
    if t.is_empty() {
        bail!("Das Lernmodell antwortet nicht: {}", wahl["finish_reason"]);
    }
    Ok(Antwort { text: t.to_string(), ein: v["usage"]["prompt_tokens"].as_u64().unwrap_or(0), aus: v["usage"]["completion_tokens"].as_u64().unwrap_or(0) })
}

/// The form of the facts from one conversation.
pub fn fakten_form(hoechstens: u32) -> Value {
    let text = json!({"type": "string"});
    json!({"type": "array", "maxItems": hoechstens, "items": {
        "type": "object",
        "properties": {
            "titel": text, "bereich": text, "text": text,
            "art": {"type": "string", "enum": ["fakt", "vorliebe", "entscheidung", "korrektur", "ablauf", "erlebnis", "aufgabe"]},
            "wichtig": {"type": "integer", "enum": [1, 2, 3]},
        },
        "required": ["titel", "bereich", "text", "art", "wichtig"],
        "additionalProperties": false,
    }})
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(rechte: *const c_void, name: *const u16) -> isize;
        fn SetInformationJobObject(h: isize, art: i32, daten: *const c_void, groesse: u32) -> i32;
        fn AssignProcessToJobObject(h: isize, prozess: isize) -> i32;
        fn CloseHandle(h: isize) -> i32;
    }

    /// JOBOBJECT_EXTENDED_LIMIT_INFORMATION
    #[repr(C)]
    #[derive(Default)]
    struct Grenzen {
        zeiten: [i64; 2],
        merker: u32,
        klein: usize,
        gross: usize,
        prozesse: u32,
        kerne: usize,
        rang: u32,
        plan: u32,
        ea: [u64; 6],
        speicher: [usize; 4],
    }

    /// Windows ends everything in this group when the service is gone, however it ended.
    pub struct Gruppe(isize);

    impl Gruppe {
        pub fn mit(kind: &std::process::Child) -> Self {
            const ENDE_MIT_UNS: u32 = 0x2000; // JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            unsafe {
                let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
                if h != 0 {
                    let g = Grenzen { merker: ENDE_MIT_UNS, ..Default::default() };
                    SetInformationJobObject(h, 9, &g as *const _ as *const c_void, std::mem::size_of::<Grenzen>() as u32);
                    AssignProcessToJobObject(h, kind.as_raw_handle() as isize);
                }
                Gruppe(h)
            }
        }
    }

    impl Drop for Gruppe {
        fn drop(&mut self) {
            if self.0 != 0 {
                unsafe { CloseHandle(self.0) };
            }
        }
    }

    #[link(name = "pdh")]
    unsafe extern "system" {
        fn PdhOpenQueryW(quelle: *const u16, nutzer: usize, aus: *mut isize) -> i32;
        fn PdhAddEnglishCounterW(q: isize, pfad: *const u16, nutzer: usize, aus: *mut isize) -> i32;
        fn PdhCollectQueryData(q: isize) -> i32;
        fn PdhGetFormattedCounterArrayW(z: isize, form: u32, bytes: *mut u32, anzahl: *mut u32, aus: *mut c_void) -> i32;
        fn PdhCloseQuery(q: isize) -> i32;
    }

    /// PDH_FMT_COUNTERVALUE_ITEM_W with a large value
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Wert {
        name: *const u16,
        status: u32,
        zahl: i64,
    }

    /// What the task manager shows as "dedicated GPU memory" of a process.
    pub fn grafik_mb(pid: u32) -> Option<u64> {
        const GROSS: u32 = 0x400; // PDH_FMT_LARGE
        const MEHR: i32 = 0x8000_07D2u32 as i32; // PDH_MORE_DATA
        let pfad: Vec<u16> = format!("\\GPU Process Memory(pid_{pid}_*)\\Dedicated Usage").encode_utf16().chain(Some(0)).collect();
        unsafe {
            let mut q = 0isize;
            if PdhOpenQueryW(std::ptr::null(), 0, &mut q) != 0 {
                return None;
            }
            let lesen = || {
                let mut z = 0isize;
                if PdhAddEnglishCounterW(q, pfad.as_ptr(), 0, &mut z) != 0 || PdhCollectQueryData(q) != 0 {
                    return None;
                }
                let (mut bytes, mut n) = (0u32, 0u32);
                if PdhGetFormattedCounterArrayW(z, GROSS, &mut bytes, &mut n, std::ptr::null_mut()) != MEHR || bytes == 0 {
                    return None;
                }
                // the names lie behind the entries in the same block; u64 keeps it aligned
                let mut platz = vec![0u64; (bytes as usize).div_ceil(8)];
                if PdhGetFormattedCounterArrayW(z, GROSS, &mut bytes, &mut n, platz.as_mut_ptr() as *mut c_void) != 0 {
                    return None;
                }
                let werte = std::slice::from_raw_parts(platz.as_ptr() as *const Wert, n as usize);
                Some(werte.iter().filter(|w| w.status <= 1).map(|w| w.zahl.max(0) as u64).sum::<u64>() >> 20)
            };
            let mb = lesen();
            PdhCloseQuery(q);
            mb.filter(|m| *m > 0)
        }
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn form_der_grenzen() {
            // 144 bytes on 64-bit Windows; another size and the group would not hold
            assert_eq!(std::mem::size_of::<super::Grenzen>(), 144);
            assert_eq!(std::mem::size_of::<super::Wert>(), 24);
            assert!(super::grafik_mb(u32::MAX).is_none());
        }

        #[test]
        fn gruppe_nimmt_das_kind_mit() {
            let mut k = std::process::Command::new("ping").args(["-n", "60", "127.0.0.1"]).stdout(std::process::Stdio::null()).spawn().unwrap();
            drop(super::Gruppe::mit(&k));
            std::thread::sleep(std::time::Duration::from_secs(2));
            assert!(k.try_wait().unwrap().is_some());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vorschlag_passt_zum_rechner() {
        assert_eq!(vorschlag(12_288, 32_000), "qwen3.5-9b");
        assert_eq!(vorschlag(8_192, 16_000), "qwen3.5-4b");
        assert_eq!(vorschlag(0, 32_000), "qwen3.5-4b");
        assert_eq!(vorschlag(4_096, 8_000), "qwen3.5-2b");
        for (k, r) in [(0, 0), (6_000, 0), (24_000, 64_000)] {
            assert!(eintrag(vorschlag(k, r)).is_some());
        }
        assert!(eintrag(&Einstellungen::default().lern_modell).is_some());
    }

    #[test]
    fn katalog_ist_vollstaendig() {
        for e in KATALOG {
            assert!(e.url.starts_with("https://huggingface.co/") && e.url.ends_with(e.datei), "{}", e.name);
            assert!(e.summe.len() == 64 && e.summe.bytes().all(|b| b.is_ascii_hexdigit()), "{}", e.name);
        }
        assert!(paket().is_none_or(|p| p.1.len() == 64));
    }

    #[test]
    fn gekuerzt_bleibt_das_ende() {
        assert_eq!(kuerzen("abcdefghij", 10, 20), "abcdefghij");
        assert_eq!(kuerzen("abcdefghij", 10, 4), "ghij");
        assert_eq!(kuerzen("äöüßäöüßäö", 20, 10), "öüßäö");
        assert_eq!(kuerzen("", 5, 1), "");
    }

    #[test]
    fn karte_am_protokoll_erkannt() {
        assert!(auf_karte("load_tensors: offloading output layer to GPU\nload_tensors: offloaded 33/33 layers to GPU"));
        assert!(!auf_karte("load_tensors: offloaded 0/33 layers to GPU"));
        assert!(!auf_karte("nichts"));
    }

    /// A download that broke off goes on where it stopped, and a wrong file is never kept.
    #[test]
    fn download_geht_weiter_und_wird_geprueft() {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut kopf = Vec::new();
                let mut b = [0u8; 1];
                while !kopf.ends_with(b"\r\n\r\n") && s.read(&mut b).unwrap_or(0) == 1 {
                    kopf.push(b[0]);
                }
                let k = String::from_utf8_lossy(&kopf).to_lowercase();
                let a = if k.contains("range: bytes=1-") {
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: 2\r\nConnection: close\r\n\r\nbc"
                } else {
                    "HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc"
                };
                let _ = s.write_all(a.as_bytes());
            }
        });
        const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let ordner = std::env::temp_dir().join(format!("ng-lernmodell-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).unwrap();
        let url = format!("http://127.0.0.1:{port}/x");
        let (ziel, teil) = (ordner.join("x"), ordner.join("x.teil"));
        std::fs::write(&teil, b"a").unwrap();
        datei_holen(&url, &ziel, ABC, &|_, _| {}).unwrap();
        assert_eq!(std::fs::read(&ziel).unwrap(), b"abc");
        std::fs::remove_file(&ziel).unwrap();
        // the part was something else: thrown away, the next try starts afresh
        std::fs::write(&teil, b"z").unwrap();
        assert!(datei_holen(&url, &ziel, ABC, &|_, _| {}).is_err());
        assert!(!ziel.exists() && !teil.exists());
        datei_holen(&url, &ziel, ABC, &|_, _| {}).unwrap();
        let _ = std::fs::remove_dir_all(&ordner);
    }
}
