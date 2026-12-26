//! Where things live, and the per-user settings.
//!
//! Per user (each Windows user has their own knowledge): %LOCALAPPDATA%\Neurogram\
//!   neurogram.ng (the knowledge file), einstellungen.json, protokoll.log
//! Per machine (shared, downloaded once): %PROGRAMDATA%\Neurogram\modelle\
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const NAME: &str = "Neurogram";
/// Knowledge file: SQLite inside, own ending so Windows opens it with the Neurogram reader.
pub const DATEI: &str = "neurogram.ng";
const DATEI_ALT: &str = "neurogram.db";

/// Renames neurogram.db to neurogram.ng. Call only while nothing has the file open (the service
/// does, right after taking its lock). If anything fails the old name simply stays in use.
pub fn datei_umziehen() {
    let (neu, alt) = (daten().join(DATEI), daten().join(DATEI_ALT));
    if neu.exists() || !alt.exists() {
        return;
    }
    // fold the write-ahead log into the file first, so one file holds everything
    if let Ok(con) = rusqlite::Connection::open(&alt) {
        let _ = con.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
    }
    if std::fs::rename(&alt, &neu).is_ok() {
        for e in ["-wal", "-shm"] {
            let a = daten().join(format!("{DATEI_ALT}{e}"));
            if std::fs::rename(&a, daten().join(format!("{DATEI}{e}"))).is_err() {
                let _ = std::fs::remove_file(a);
            }
        }
        melden("Wissensdatei heißt jetzt neurogram.ng");
    }
}
pub const STANDARD_PORT: u16 = 47821;
/// Value of `suchmodell` when the vectors come from an address instead of a model folder.
pub const FERN: &str = "@schnittstelle";

/// A search model behind an OpenAI-compatible address.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Anbieter {
    /// Shown in the window: "NVIDIA", "Ollama", ...
    pub name: String,
    /// Base address, usually ending in /v1.
    pub adresse: String,
    pub modell: String,
    /// The access key, protected with the user's Windows account (never the plain key).
    pub schluessel: String,
    /// Send input_type query/passage with every request (NVIDIA wants it).
    pub eingabe_typ: bool,
    /// Shorten the vectors to this many numbers where the model allows it; 0 = full length.
    pub dim: u32,
}

/// Fine tuning of the search. The defaults are what Neurogram always did.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Feinsuche {
    /// Weight of the meaning list against the word list, 0..2 (1 = equal).
    pub bedeutung: f64,
    /// Candidates each of the two lists contributes.
    pub breite: u32,
    /// Candidates the reranker reads again.
    pub kandidaten: u32,
    /// Most sections of one note in a result.
    pub je_notiz: u32,
    /// Factor for chats against curated notes, 0.5..1 (1 = equal).
    pub chats: f64,
    /// Bonus for notes changed in the last weeks, 0..1 (0 = off).
    pub neues: f64,
    /// Sparing injection: text only from this confidence on, below it a title line.
    pub stark: f64,
    /// Notes found through their index card (what a note is about as a whole), 0 = off.
    pub karten: u32,
    /// Linked notes of the best hits that come along as candidates, 0 = off.
    pub nachbarn: u32,
    /// Weight of notes whose index entry shares words with the question, 0 = bonus only.
    pub stichwort: f64,
    /// Hits this much alike count as the same and come only once, 0 = off.
    pub doppelt: f64,
    /// Further good hits listed as a title line below the hits with text, 0 = none.
    pub titel_mehr: u32,
    /// Known values of a thing the question names (address, number) as one line on top.
    pub fakten: bool,
    /// What the note as a whole adds to the reranker's verdict on one of its sections, in
    /// proportion to that verdict: with 1 the section of the best fitting note counts double,
    /// the twelfth note adds nothing. 0 = off.
    pub karten_bonus: f64,
    /// Hits that fit by meaning while the search is not sure, in the automatic injection:
    /// "aus" (left out), "titel" (named as a title line), "erster" (the best one with a short
    /// text when nothing sure was found, the others as title lines) or "text" (with a short text).
    pub vermutet: String,
}

/// The team's server with shared knowledge, as this user reaches it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Geteilt {
    pub name: String,
    /// http(s)://host:port
    pub adresse: String,
    /// The access token, protected like a provider key.
    pub schluessel: String,
    /// Ask the server with every search.
    pub suchen: bool,
    /// Claude may write there (merken with geteilt, aendern on shared notes).
    pub schreiben: bool,
    /// "team": shared knowledge next to the own. "eigen": the user's own server, one memory
    /// for all their devices (what is remembered goes there, its hits count like own ones).
    pub art: String,
    /// How many hits the server may add to a search.
    pub anzahl: usize,
}

impl Default for Geteilt {
    fn default() -> Self {
        Self { name: String::new(), adresse: String::new(), schluessel: String::new(), suchen: true, schreiben: false, art: "team".into(), anzahl: 3 }
    }
}

/// Fine values for learning from chats, the overview cards and for writing facts down.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Feinlernen {
    /// Most facts kept from one conversation, 1..15.
    pub fakten: u32,
    /// "streng", "normal" or "grosszuegig".
    pub strenge: String,
    /// Kinds of facts to keep: entscheidung, einstellung, pfad, vorliebe, korrektur, aufgabe.
    pub arten: Vec<String>,
    /// Characters from the end of a conversation the writer reads.
    pub lesen_zeichen: u32,
    /// Conversations shorter than this are skipped.
    pub min_zeichen: u32,
    /// Most conversations looked at per day, 0 = no limit (saves the Claude quota).
    pub je_tag: u32,
    /// Language of what is written: "" = like the source, "de", "en".
    pub sprache: String,
    /// Own extra instruction for learning.
    pub hinweis: String,
    /// Every fact written down gets the date it was learned.
    pub stempel: bool,
    /// Overview cards: most words, most bullet points, smallest area in documents.
    pub karte_woerter: u32,
    pub karte_punkte: u32,
    pub karte_ab: u32,
    pub karte_hinweis: String,
    /// Work only between these hours (0..24); equal values = any time.
    pub von_uhr: u32,
    pub bis_uhr: u32,
    /// Local language model: 0 = always the same wording, 1 = free.
    pub temperatur: f64,
    /// Remembered sentences: how many days back conversations are looked through.
    pub rueckblick_tage: u32,
}

impl Default for Feinlernen {
    fn default() -> Self {
        Self {
            fakten: 5,
            strenge: "normal".into(),
            arten: ["entscheidung", "einstellung", "pfad", "vorliebe", "korrektur"].iter().map(|x| x.to_string()).collect(),
            lesen_zeichen: 40_000,
            min_zeichen: 0,
            je_tag: 0,
            sprache: String::new(),
            hinweis: String::new(),
            stempel: false,
            karte_woerter: 180,
            karte_punkte: 8,
            karte_ab: 3,
            karte_hinweis: String::new(),
            von_uhr: 0,
            bis_uhr: 0,
            temperatur: 0.2,
            rueckblick_tage: 30,
        }
    }
}

impl Default for Feinsuche {
    fn default() -> Self {
        Self { bedeutung: 1.0, breite: 60, kandidaten: 24, je_notiz: 2, chats: 0.8, neues: 0.0, stark: 0.6, karten: 5, nachbarn: 3, stichwort: 0.0, doppelt: 0.92, titel_mehr: 3, fakten: true, karten_bonus: 1.0, vermutet: "erster".into() }
    }
}

// --- protecting access keys ---------------------------------------------------------------

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn aus_hex(s: &str) -> Option<Vec<u8>> {
    (s.len() % 2 == 0).then(|| (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect::<Option<Vec<u8>>>())?
}

#[cfg(windows)]
mod dpapi {
    use std::ffi::c_void;

    #[repr(C)]
    struct Blob {
        len: u32,
        data: *mut u8,
    }

    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptProtectData(ein: *const Blob, text: *const u16, extra: *const Blob, r: *mut c_void, p: *mut c_void, flags: u32, aus: *mut Blob) -> i32;
        fn CryptUnprotectData(ein: *const Blob, text: *mut *mut u16, extra: *const Blob, r: *mut c_void, p: *mut c_void, flags: u32, aus: *mut Blob) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(h: *mut c_void) -> *mut c_void;
    }

    /// Encrypts for the signed-in Windows user (Data Protection API), or decrypts again.
    pub fn wandeln(daten: &[u8], schuetzen: bool) -> Option<Vec<u8>> {
        let ein = Blob { len: daten.len() as u32, data: daten.as_ptr() as *mut u8 };
        let mut aus = Blob { len: 0, data: std::ptr::null_mut() };
        let null = std::ptr::null_mut();
        // SAFETY: both blobs live for the whole call; Windows allocates the output, which is
        // copied and then released with LocalFree as the API asks. Flag 1 = never show a prompt.
        unsafe {
            let ok = if schuetzen {
                CryptProtectData(&ein, std::ptr::null(), std::ptr::null(), null, null, 1, &mut aus)
            } else {
                CryptUnprotectData(&ein, std::ptr::null_mut(), std::ptr::null(), null, null, 1, &mut aus)
            };
            if ok == 0 || aus.data.is_null() {
                return None;
            }
            let v = std::slice::from_raw_parts(aus.data, aus.len as usize).to_vec();
            LocalFree(aus.data as *mut c_void);
            Some(v)
        }
    }
}

/// Protects an access key for the settings file. Windows: only this Windows user can read it
/// back. Elsewhere there is no such store: the key is kept readable and the settings file is
/// the user's own.
pub fn schuetzen(klar: &str) -> String {
    #[cfg(windows)]
    if let Some(b) = dpapi::wandeln(klar.as_bytes(), true) {
        return format!("dpapi:{}", hex(&b));
    }
    format!("klar:{}", hex(klar.as_bytes()))
}

pub fn entschuetzen(s: &str) -> Option<String> {
    if let Some(h) = s.strip_prefix("klar:") {
        return String::from_utf8(aus_hex(h)?).ok();
    }
    #[cfg(windows)]
    if let Some(h) = s.strip_prefix("dpapi:") {
        return String::from_utf8(dpapi::wandeln(&aus_hex(h)?, false)?).ok();
    }
    None
}

pub fn daten() -> PathBuf {
    // NEUROGRAM_DATEN: another data folder, for tests next to a running installation
    if let Some(p) = std::env::var_os("NEUROGRAM_DATEN").filter(|p| !p.is_empty()) {
        return PathBuf::from(p);
    }
    dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join(NAME)
}

pub fn modelle_standard() -> PathBuf {
    std::env::var_os("PROGRAMDATA").map(PathBuf::from).unwrap_or_else(daten).join(NAME).join("modelle")
}

pub fn einstellungen_datei() -> PathBuf {
    daten().join("einstellungen.json")
}

pub fn protokoll() -> PathBuf {
    daten().join("protokoll.log")
}

fn zwei() -> u32 {
    2
}
fn ja() -> bool {
    true
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Einstellungen {
    /// Folder with Markdown notes (Obsidian vault or any folder). None = no notes.
    #[serde(default)]
    pub notizen: Option<PathBuf>,
    /// Read Claude Code conversations (~/.claude/projects).
    #[serde(default = "ja")]
    pub verlaeufe: bool,
    /// Read Codex conversations (~/.codex/sessions). Off unless the user chose it: whoever comes
    /// from an earlier version was never asked, and learning may hand these texts to an AI.
    #[serde(default)]
    pub verlaeufe_codex: bool,
    /// Hook + tools in Claude Code.
    #[serde(default = "ja")]
    pub claude: bool,
    /// Start with the computer. Off for a new installation (`neu`); a settings file from before
    /// this field was written means yes, as it always did.
    #[serde(default = "ja")]
    pub autostart: bool,
    /// What a click on the icon next to the clock opens: "haupt" (settings), "reader" or "grafik".
    #[serde(default = "haupt")]
    pub symbol_klick: String,
    /// What closing the settings window means: "fragen" (ask), "weiter" (keeps running next to
    /// the clock) or "beenden" (quit, nothing stays in the background).
    #[serde(default = "fragen")]
    pub beim_schliessen: String,
    /// Folder for the daily copy of the knowledge file. None = no backup.
    #[serde(default)]
    pub sicherung_ordner: Option<PathBuf>,
    /// How many daily copies are kept.
    #[serde(default = "zwei")]
    pub sicherung_behalten: u32,
    /// Ask GitHub whenever the settings window opens whether there is a newer version. Nothing is installed without a click.
    #[serde(default = "ja")]
    pub updates: bool,
    /// Language of the windows: "auto" follows the system, otherwise a code such as "de", "en" or "pt-BR".
    #[serde(default = "auto")]
    pub sprache: String,
    /// Look of the windows: "dunkel", "hell" or "auto" (follows the system).
    #[serde(default = "dunkel")]
    pub thema: String,
    /// Design of the windows (colours, shapes, lettering); the names are in app/ui/gemeinsam.js.
    #[serde(default = "design_standard")]
    pub design: String,
    /// Use the graphics card if one works.
    #[serde(default = "ja")]
    pub grafikkarte: bool,
    #[serde(default)]
    pub modelle: Option<PathBuf>,
    #[serde(default)]
    pub datenbank: Option<PathBuf>,
    #[serde(default)]
    pub port: Option<u16>,
    /// Sub-folders of the notes folder that hold chat archives rather than curated notes.
    #[serde(default = "chat_ordner_standard")]
    pub chat_ordner: Vec<String>,
    /// Automatic injection only when the reranker is at least this sure (0..1).
    #[serde(default = "einblenden_standard")]
    pub einblenden_ab: f64,
    /// Set once the first setup has finished.
    #[serde(default)]
    pub eingerichtet: bool,
    /// Embedding model = folder name under the models folder; "" = keywords only.
    #[serde(default = "suchmodell_standard")]
    pub suchmodell: String,
    /// The address to ask when `suchmodell` is FERN.
    #[serde(default)]
    pub such_anbieter: Option<Anbieter>,
    /// Second pass with a reranker (folder name under the models folder).
    #[serde(default = "ja")]
    pub nachsortieren: bool,
    #[serde(default = "sortierer_standard")]
    pub sortierer: String,
    #[serde(default)]
    pub suche: Feinsuche,
    #[serde(default)]
    pub schreiber: Feinlernen,
    /// Where the knowledge lives: "notizen" (the folder is the original and is read every
    /// minute) or "datenbank" (the knowledge file is the original; the folder is left alone).
    #[serde(default = "ort_standard")]
    pub wissen_ort: String,
    /// The team's server with shared knowledge (None = only the own memory).
    #[serde(default)]
    pub server: Option<Geteilt>,
    /// How hard Neurogram may work the computer: "leise" (one small calculation per question,
    /// reading in slowly with pauses), "kurz" (the same, and the memory is free again right
    /// after the search) or "voll" (with the reranker and every core).
    #[serde(default = "leise")]
    pub leistung: String,
    /// Minutes the models stay loaded without requests; 0 = always.
    #[serde(default = "fuenfzehn")]
    pub modell_halten_min: u32,
    /// When the models come into memory: "start" (with the service), "werkzeug" (once a coding
    /// tool is open, else with the first request) or "bedarf" (with the first request).
    #[serde(default = "mit_werkzeug")]
    pub modell_laden: String,
    /// The quiet time does not unload while a coding tool is open.
    #[serde(default = "ja")]
    pub halten_werkzeug: bool,
    /// Give memory back while a game or another program runs in full screen and nothing is asked.
    #[serde(default = "ja")]
    pub frei_vollbild: bool,
    /// Say so, once per game, when a coding tool is still open while a game runs.
    #[serde(default = "ja")]
    pub spiel_hinweis: bool,
    /// Fetch the list of games Discord knows, straight from Discord, once a week (Windows).
    #[serde(default = "ja")]
    pub spiele_discord: bool,
    /// Program names (comma separated) that get the memory too while they run.
    #[serde(default)]
    pub frei_programme: String,
    /// Memories per prompt (automatic injection).
    #[serde(default = "drei")]
    pub einblenden_anzahl: u32,
    /// Characters per injected snippet.
    #[serde(default = "sechshundert")]
    pub einblenden_zeichen: u32,
    /// Saving mode: weak hits as a title line only, nothing twice per session.
    #[serde(default = "ja")]
    pub einblenden_sparsam: bool,
    /// Messages with fewer words get no automatic memories ("yes, go on").
    #[serde(default = "drei")]
    pub einblenden_min_woerter: u32,
    /// The search tool: hits and characters per hit when the assistant names no number.
    #[serde(default = "fuenf")]
    pub werkzeug_anzahl: u32,
    #[serde(default = "sechshundert")]
    pub werkzeug_zeichen: u32,
    /// Core facts at session start, with a token budget.
    #[serde(default = "ja")]
    pub kern_an: bool,
    #[serde(default = "kern_token_standard")]
    pub kern_token: u32,
    /// What the core holds besides the user's own lines: what the user said should last,
    /// a map of the memory, what changed lately.
    #[serde(default = "ja")]
    pub kern_gelernt: bool,
    #[serde(default = "ja")]
    pub kern_karte: bool,
    #[serde(default = "ja")]
    pub kern_neu: bool,
    /// Keep lasting wishes and corrections the user states in a conversation, word for word.
    /// Needs no model and no account.
    #[serde(default = "ja")]
    pub merksaetze: bool,
    /// Often-used documents rank a little higher.
    #[serde(default = "ja")]
    pub rang_nutzung: bool,
    /// Who writes learned facts and overview cards: "aus", "claude", "codex", "eigen" (a model
    /// Neurogram runs itself, `lern_modell`) or "lokal" (an address).
    #[serde(default = "aus")]
    pub lernen: String,
    #[serde(default = "aus")]
    pub verdichten: String,
    /// Claude model for the helper (claude -p --model ...).
    #[serde(default = "haiku")]
    pub helfer_claude: String,
    /// Codex model for the helper: "sparsam" (the small one) or "gruendlich". Codex names its
    /// models anew every few months, so the name itself is looked up when it runs.
    #[serde(default = "sparsam")]
    pub helfer_codex: String,
    /// The model for "eigen", a name from `lernmodell::alle`.
    #[serde(default = "lern_modell_standard")]
    pub lern_modell: String,
    /// Local writer: OpenAI-compatible address (Ollama, LM Studio) and model name.
    #[serde(default = "lokal_adresse_standard")]
    pub lokal_adresse: String,
    #[serde(default)]
    pub lokal_modell: String,
    /// Access key for that address when it is a paid service (protected like a provider key).
    #[serde(default)]
    pub lokal_schluessel: String,
    /// Minutes without Claude requests before the helper may work.
    #[serde(default = "zehn")]
    pub ruhe_min: u32,
}

fn design_standard() -> String {
    "neurogram".into()
}
fn leise() -> String {
    "leise".into()
}
fn mit_werkzeug() -> String {
    "werkzeug".into()
}
fn fuenfzehn() -> u32 {
    15
}

fn ort_standard() -> String {
    "notizen".into()
}
fn suchmodell_standard() -> String {
    "bge-m3".into()
}
fn sortierer_standard() -> String {
    crate::katalog::SORTIERER.into()
}
fn drei() -> u32 {
    3
}
fn fuenf() -> u32 {
    5
}
fn sechshundert() -> u32 {
    600
}
fn kern_token_standard() -> u32 {
    1500
}
fn aus() -> String {
    "aus".into()
}
fn auto() -> String {
    "auto".into()
}
fn dunkel() -> String {
    "dunkel".into()
}
fn haupt() -> String {
    "haupt".into()
}
fn fragen() -> String {
    "fragen".into()
}
fn haiku() -> String {
    "haiku".into()
}
fn lern_modell_standard() -> String {
    "qwen3.5-4b".into()
}
fn lokal_adresse_standard() -> String {
    "http://127.0.0.1:11434/v1".into()
}
fn sparsam() -> String {
    "sparsam".into()
}
fn zehn() -> u32 {
    10
}

/// Vector key of a model folder (bge-m3 keeps the key of 0.1 so its vectors stay valid).
pub fn modell_id(name: &str) -> String {
    if name == "bge-m3" { "BAAI/bge-m3".into() } else { name.into() }
}

/// Folder for the helper's own Claude runs (its conversations are never read back in).
pub fn helfer_ordner() -> PathBuf {
    daten().join("helfer")
}

fn chat_ordner_standard() -> Vec<String> {
    vec!["claude.ai Export".into(), "Claude Code Chats".into(), ".alt-claude-memory".into()]
}

fn einblenden_standard() -> f64 {
    0.3
}

impl Default for Einstellungen {
    fn default() -> Self {
        serde_json::from_str("{}").unwrap()
    }
}

impl Einstellungen {
    pub fn laden() -> Self {
        Self::aus_datei(&einstellungen_datei())
    }

    fn aus_datei(datei: &Path) -> Self {
        match std::fs::read_to_string(datei) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(f) if f.kind() == std::io::ErrorKind::NotFound => Self::neu(),
            Err(_) => Self::default(),
        }
    }

    /// Where a new installation starts: nothing runs by itself until the user wants it.
    fn neu() -> Self {
        Self { autostart: false, ..Self::default() }
    }

    pub fn speichern(&self) -> anyhow::Result<()> {
        std::fs::create_dir_all(daten())?;
        std::fs::write(einstellungen_datei(), serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn modelle(&self) -> PathBuf {
        self.modelle.clone().unwrap_or_else(modelle_standard)
    }

    /// The knowledge file is the original; the notes folder is no longer read. Without a notes
    /// folder there is nothing else it could be: whoever starts with Neurogram alone is there.
    pub fn in_datenbank(&self) -> bool {
        self.wissen_ort == "datenbank" || self.notizen.is_none()
    }

    pub fn volle_leistung(&self) -> bool {
        self.leistung == "voll"
    }

    /// The reranker reads the best hits again. It is about fifty times the work of the search
    /// itself, so it needs the user's consent to full power as well as its own switch.
    pub fn sortiert(&self) -> bool {
        self.volle_leistung() && self.nachsortieren && !self.suchmodell.is_empty() && !self.sortierer.is_empty()
    }

    /// The window a click on the icon next to the clock opens. Before the setup is done there is
    /// only the tutorial, which lives in the settings window.
    pub fn symbol_fenster(&self) -> &str {
        match self.symbol_klick.as_str() {
            w @ ("reader" | "grafik") if self.eingerichtet => w,
            _ => "haupt",
        }
    }

    /// The search model as shown to the user.
    pub fn suchmodell_name(&self) -> String {
        if self.suchmodell == FERN {
            self.such_anbieter.as_ref().map(|a| format!("{} ({})", a.modell, a.name)).unwrap_or_else(|| "Schnittstelle".into())
        } else {
            self.suchmodell.clone()
        }
    }

    /// Key under which the vectors of the search model in use are stored; None = keywords only.
    /// Another model, another address or another vector length gets its own vectors.
    pub fn vektor_id(&self) -> Option<String> {
        if self.suchmodell.is_empty() {
            None
        } else if self.suchmodell == FERN {
            let a = self.such_anbieter.as_ref()?;
            let ort = a.adresse.trim().trim_end_matches('/').split("//").last().unwrap_or("").to_lowercase();
            Some(format!("fern:{ort}|{}|{}", a.modell.trim(), a.dim))
        } else {
            Some(modell_id(&self.suchmodell))
        }
    }

    /// The knowledge file. Up to 0.2 it was called neurogram.db; that name keeps working until
    /// `datei_umziehen` could rename it.
    pub fn datenbank(&self) -> PathBuf {
        if let Some(p) = &self.datenbank {
            return p.clone();
        }
        let (neu, alt) = (daten().join(DATEI), daten().join(DATEI_ALT));
        if !neu.exists() && alt.exists() { alt } else { neu }
    }

    pub fn port(&self) -> u16 {
        self.port.unwrap_or(STANDARD_PORT)
    }
}

/// Linux: an entry in ~/.config/autostart. macOS: a launch agent of this user.
#[cfg(not(windows))]
pub fn autostart_datei() -> PathBuf {
    if cfg!(target_os = "macos") {
        dirs::home_dir().unwrap_or_default().join("Library/LaunchAgents/app.neurogram.desktop.plist")
    } else {
        dirs::config_dir().unwrap_or_default().join("autostart/neurogram.desktop")
    }
}

/// Folder next to the running executable (where ngr.exe and neurogram.exe live).
pub fn programm() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

/// The first line of our command file on Windows, so that only our own one is replaced or removed.
pub const BEFEHL_MARKE: &str = "Neurogram: written by the program";

/// The file behind the command `neurogram` of one Windows account (`lokal`: its local app data).
pub fn befehl_datei(lokal: &Path) -> PathBuf {
    lokal.join("Microsoft").join("WindowsApps").join("neurogram.cmd")
}

pub fn befehl_ist_unser(datei: &Path) -> bool {
    std::fs::read_to_string(datei).is_ok_and(|t| t.contains(BEFEHL_MARKE))
}

/// Appends one line to the log (best effort).
pub fn melden(text: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(daten());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(protokoll()) {
        let _ = writeln!(f, "{} {text}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
    // the server also says it on the console (docker logs, journal)
    if std::env::var_os("NEUROGRAM_LAUT").is_some() {
        println!("{} {text}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schluessel_hin_und_zurueck() {
        let s = schuetzen("geheim-äöü-123");
        assert!(!s.contains("geheim"));
        #[cfg(windows)]
        assert!(s.starts_with("dpapi:"));
        assert_eq!(entschuetzen(&s).as_deref(), Some("geheim-äöü-123"));
        assert_eq!(entschuetzen("klar:6162").as_deref(), Some("ab"));
        assert_eq!(entschuetzen("unsinn"), None);
        assert_eq!(entschuetzen("dpapi:zz"), None);
    }

    #[test]
    fn autostart_nur_bei_neuen_aus() {
        let ordner = std::env::temp_dir().join(format!("neurogram-autostart-{}", std::process::id()));
        std::fs::create_dir_all(&ordner).unwrap();
        let datei = ordner.join("einstellungen.json");
        let _ = std::fs::remove_file(&datei);
        assert!(!Einstellungen::aus_datei(&datei).autostart, "new installation");
        for (inhalt, an) in [
            (r#"{"eingerichtet": true}"#, true),
            (r#"{"eingerichtet": true, "autostart": true}"#, true),
            (r#"{"eingerichtet": true, "autostart": false}"#, false),
        ] {
            std::fs::write(&datei, inhalt).unwrap();
            assert_eq!(Einstellungen::aus_datei(&datei).autostart, an, "{inhalt}");
        }
        let _ = std::fs::remove_dir_all(&ordner);
    }

    #[test]
    fn nachsortiert_wird_nur_mit_voller_leistung() {
        for (inhalt, ja) in [
            // settings from before this choice, with the reranker on as it always was
            (r#"{"eingerichtet": true, "nachsortieren": true}"#, false),
            (r#"{"leistung": "kurz"}"#, false),
            (r#"{"leistung": "voll"}"#, true),
            (r#"{"leistung": "voll", "nachsortieren": false}"#, false),
            (r#"{"leistung": "voll", "suchmodell": ""}"#, false),
        ] {
            let e: Einstellungen = serde_json::from_str(inhalt).unwrap();
            assert_eq!(e.sortiert(), ja, "{inhalt}");
        }
    }

    #[test]
    fn klick_auf_das_symbol() {
        for (inhalt, fenster) in [
            (r#"{"eingerichtet": true}"#, "haupt"),
            (r#"{"eingerichtet": true, "symbol_klick": "reader"}"#, "reader"),
            (r#"{"eingerichtet": true, "symbol_klick": "grafik"}"#, "grafik"),
            (r#"{"eingerichtet": true, "symbol_klick": "etwas"}"#, "haupt"),
            (r#"{"eingerichtet": false, "symbol_klick": "reader"}"#, "haupt"),
        ] {
            let e: Einstellungen = serde_json::from_str(inhalt).unwrap();
            assert_eq!(e.symbol_fenster(), fenster, "{inhalt}");
        }
    }

    #[test]
    fn vektor_id_je_modell() {
        let mut e = Einstellungen::default();
        assert_eq!(e.vektor_id().as_deref(), Some("BAAI/bge-m3"));
        e.suchmodell = String::new();
        assert_eq!(e.vektor_id(), None);
        e.suchmodell = FERN.into();
        assert_eq!(e.vektor_id(), None);
        e.such_anbieter = Some(Anbieter { adresse: "https://Beispiel.test/v1/".into(), modell: "m1".into(), ..Default::default() });
        assert_eq!(e.vektor_id().as_deref(), Some("fern:beispiel.test/v1|m1|0"));
    }
}
