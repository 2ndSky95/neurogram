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
