//! Where things live, and the per-user settings.
//!
//! Per user (each Windows user has their own knowledge): %LOCALAPPDATA%\Neurogram\
//!   neurogram.db, einstellungen.json, protokoll.log
//! Per machine (shared, downloaded once): %PROGRAMDATA%\Neurogram\modelle\
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const NAME: &str = "Neurogram";
pub const STANDARD_PORT: u16 = 47821;

pub fn daten() -> PathBuf {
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
    /// Hook + tools in Claude Code.
    #[serde(default = "ja")]
    pub claude: bool,
    #[serde(default = "ja")]
    pub autostart: bool,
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
    /// Second pass with the reranker (folder bge-reranker-v2-m3).
    #[serde(default = "ja")]
    pub nachsortieren: bool,
    /// Minutes the models stay loaded without requests; 0 = always.
    #[serde(default)]
    pub modell_halten_min: u32,
    /// Memories per prompt (automatic injection).
    #[serde(default = "drei")]
    pub einblenden_anzahl: u32,
    /// Characters per injected snippet.
    #[serde(default = "sechshundert")]
    pub einblenden_zeichen: u32,
    /// Core facts at session start, with a token budget.
    #[serde(default = "ja")]
    pub kern_an: bool,
    #[serde(default = "kern_token_standard")]
    pub kern_token: u32,
    /// Often-used documents rank a little higher.
    #[serde(default = "ja")]
    pub rang_nutzung: bool,
    /// Who writes learned facts and overview cards: "aus", "claude" or "lokal".
    #[serde(default = "aus")]
    pub lernen: String,
    #[serde(default = "aus")]
    pub verdichten: String,
    /// Claude model for the helper (claude -p --model ...).
    #[serde(default = "haiku")]
    pub helfer_claude: String,
    /// Local writer: OpenAI-compatible address (Ollama, LM Studio) and model name.
    #[serde(default = "lokal_adresse_standard")]
    pub lokal_adresse: String,
    #[serde(default)]
    pub lokal_modell: String,
    /// Minutes without Claude requests before the helper may work.
    #[serde(default = "zehn")]
    pub ruhe_min: u32,
}

fn suchmodell_standard() -> String {
    "bge-m3".into()
}
fn drei() -> u32 {
    3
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
fn haiku() -> String {
    "haiku".into()
}
fn lokal_adresse_standard() -> String {
    "http://127.0.0.1:11434/v1".into()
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
        std::fs::read_to_string(einstellungen_datei())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn speichern(&self) -> anyhow::Result<()> {
        std::fs::create_dir_all(daten())?;
        std::fs::write(einstellungen_datei(), serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    pub fn modelle(&self) -> PathBuf {
        self.modelle.clone().unwrap_or_else(modelle_standard)
    }

    pub fn datenbank(&self) -> PathBuf {
        self.datenbank.clone().unwrap_or_else(|| daten().join("neurogram.db"))
    }

    pub fn port(&self) -> u16 {
        self.port.unwrap_or(STANDARD_PORT)
    }
}

/// Folder next to the running executable (where ngr.exe and neurogram.exe live).
pub fn programm() -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default()
}

/// Appends one line to the log (best effort).
pub fn melden(text: &str) {
    use std::io::Write;
    let _ = std::fs::create_dir_all(daten());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(protokoll()) {
        let _ = writeln!(f, "{} {text}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    }
}
