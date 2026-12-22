//! Other coding assistants (Codex, Gemini CLI, Cursor …): registers the memory tools (MCP) in
//! each assistant's own user-level config and, where the assistant has hooks, the automatic
//! memories. A file is only touched at our own entry; one we cannot parse is left alone.
use std::path::{Path, PathBuf};

use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};

const NAME: &str = "neurogram";

#[derive(Clone, Copy, PartialEq)]
enum Wurzel {
    /// the user's home folder
    Heim,
    /// the per-user config folder (%APPDATA%, ~/Library/Application Support, ~/.config)
    Konfig,
}

#[derive(Clone, Copy, PartialEq)]
enum Form {
    /// JSON, servers under this key as {"command", "args"}
    Json(&'static str),
    /// VS Code, the profile's own file: {"servers": {name: {"type": "stdio", …}}}
    Vscode,
    /// GitHub Copilot (command line and the agents in VS Code):
    /// {"mcpServers": {name: {"type": "stdio", "command", "args", "tools": ["*"]}}}
    Copilot,
    /// OpenCode: {"mcp": {"servers": {name: {"type": "local", "command": […]}}}}; files of the
    /// older format keep the names directly under "mcp"
    Opencode,
    /// TOML with a [mcp_servers.name] table (Codex, Grok Build)
    Toml,
}

#[derive(Clone, Copy, PartialEq)]
enum Hooks {
    Keine,
    /// hooks.json next to the config, same shape as Claude Code's; plain text on stdout
    Codex,
    /// inside settings.json; the answer must be JSON, timeouts are milliseconds
    Gemini,
}

pub struct Werkzeug {
    pub id: &'static str,
    pub name: &'static str,
    wurzel: Wurzel,
    /// folders of which one exists when the assistant is installed
    erkennen: &'static [&'static str],
    /// possible config files; the first that exists is used, else the first whose folder exists
    dateien: &'static [&'static str],
    form: Form,
    hooks: Hooks,
    /// the assistant's own instruction file
    regeln: Option<&'static str>,
}

const fn w(id: &'static str, name: &'static str, wurzel: Wurzel, erkennen: &'static [&'static str], dateien: &'static [&'static str], form: Form) -> Werkzeug {
    Werkzeug { id, name, wurzel, erkennen, dateien, form, hooks: Hooks::Keine, regeln: None }
}

/// Devin: ~/.config/devin on Linux and macOS, %APPDATA%\devin on Windows.
const DEVIN: Werkzeug = if cfg!(windows) {
    w("devin", "Devin", Wurzel::Konfig, &["devin"], &["devin/mcp_config.json"], Form::Json("mcpServers"))
} else {
    w("devin", "Devin", Wurzel::Heim, &[".config/devin"], &[".config/devin/mcp_config.json"], Form::Json("mcpServers"))
};

pub const LISTE: &[Werkzeug] = &[
    Werkzeug { hooks: Hooks::Codex, regeln: Some(".codex/AGENTS.md"), ..w("codex", "OpenAI Codex", Wurzel::Heim, &[".codex"], &[".codex/config.toml"], Form::Toml) },
    Werkzeug { hooks: Hooks::Gemini, regeln: Some(".gemini/GEMINI.md"), ..w("gemini", "Gemini CLI", Wurzel::Heim, &[".gemini"], &[".gemini/settings.json"], Form::Json("mcpServers")) },
    w("antigravity", "Google Antigravity", Wurzel::Heim, &[".gemini/config", ".gemini/antigravity", ".antigravity"], &[".gemini/config/mcp_config.json", ".gemini/antigravity/mcp_config.json"], Form::Json("mcpServers")),
    w("cursor", "Cursor", Wurzel::Heim, &[".cursor"], &[".cursor/mcp.json"], Form::Json("mcpServers")),
    w("grok", "Grok Build", Wurzel::Heim, &[".grok"], &[".grok/config.toml"], Form::Toml),
    w("copilot", "GitHub Copilot", Wurzel::Heim, &[".copilot"], &[".copilot/mcp-config.json"], Form::Copilot),
    w("vscode", "VS Code", Wurzel::Konfig, &["Code/User"], &["Code/User/mcp.json"], Form::Vscode),
    w("windsurf", "Windsurf", Wurzel::Heim, &[".codeium/windsurf"], &[".codeium/windsurf/mcp_config.json"], Form::Json("mcpServers")),
    DEVIN,
    w("opencode", "OpenCode", Wurzel::Heim, &[".config/opencode"], &[".config/opencode/opencode.json"], Form::Opencode),
    w("kiro", "Kiro", Wurzel::Heim, &[".kiro"], &[".kiro/settings/mcp.json"], Form::Json("mcpServers")),
    w("qwen", "Qwen Code", Wurzel::Heim, &[".qwen"], &[".qwen/settings.json"], Form::Json("mcpServers")),
    w("claude-desktop", "Claude Desktop", Wurzel::Konfig, &["Claude"], &["Claude/claude_desktop_config.json"], Form::Json("mcpServers")),
];

/// Where the assistants keep their files; tests point both somewhere else.
pub struct Orte {
    pub heim: PathBuf,
    pub konfig: PathBuf,
    /// Windows: where Claude Desktop from the Microsoft Store keeps what others have in the
    /// config folder (inside its package).
    pub paket: Option<PathBuf>,
    /// CODEX_HOME: Codex keeps its files there instead of in ~/.codex.
    pub codex: Option<PathBuf>,
}

pub(crate) fn claude_paket(lokal: &Path) -> PathBuf {
    lokal.join("Packages").join("Claude_pzs8sxrjxfjjc").join("LocalCache").join("Roaming")
}

impl Orte {
    /// Everything below one folder (tests, and NEUROGRAM_HEIM for trying things out safely).
    pub fn unter(heim: &Path) -> Self {
        Orte { heim: heim.to_path_buf(), konfig: heim.join("konfig"), paket: None, codex: None }
    }
    pub fn echt() -> Self {
        if let Some(h) = std::env::var_os("NEUROGRAM_HEIM") {
            return Orte::unter(Path::new(&h));
        }
        let paket = if cfg!(windows) { dirs::data_local_dir().map(|d| claude_paket(&d)) } else { None };
        Orte { heim: dirs::home_dir().unwrap_or_default(), konfig: dirs::config_dir().unwrap_or_default(), paket, codex: std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()).map(PathBuf::from) }
    }
    /// A file or folder below the home folder, given with forward slashes.
    pub(crate) fn im_heim(&self, rel: &str) -> PathBuf {
        match (&self.codex, rel.strip_prefix(".codex")) {
            (Some(c), Some("")) => c.clone(),
            (Some(c), Some(r)) if r.starts_with('/') => c.join(&r[1..]),
            _ => self.heim.join(rel),
        }
    }
    fn ort(&self, w: &Werkzeug, rel: &str) -> PathBuf {
        if w.wurzel == Wurzel::Heim { self.im_heim(rel) } else { self.basis(w).join(rel) }
    }
    fn basis(&self, w: &Werkzeug) -> &Path {
        if w.wurzel == Wurzel::Heim {
            return &self.heim;
        }
        // the Store version of Claude Desktop reads only the folder inside its package
        match &self.paket {
            Some(p) if w.id == "claude-desktop" && p.join("Claude").is_dir() => p,
            _ => &self.konfig,
        }
    }
    fn datei(&self, w: &Werkzeug) -> PathBuf {
        let alle: Vec<PathBuf> = w.dateien.iter().map(|d| self.ort(w, d)).collect();
        alle.iter().find(|p| p.is_file()).or_else(|| alle.iter().find(|p| p.parent().is_some_and(Path::is_dir))).unwrap_or(&alle[0]).clone()
    }
    /// Every file our entry may stand in, also from a time when another one was the right one.
    fn alle_dateien(&self, w: &Werkzeug) -> Vec<PathBuf> {
        let mut alle: Vec<PathBuf> = w.dateien.iter().map(|d| self.ort(w, d)).collect();
        if w.wurzel == Wurzel::Konfig {
            alle.extend(w.dateien.iter().map(|d| self.konfig.join(d)));
        }
        alle.sort();
        alle.dedup();
        alle
    }
    fn da(&self, w: &Werkzeug) -> bool {
        w.erkennen.iter().any(|d| self.ort(w, d).is_dir())
    }
    /// Codex keeps its hooks in a file of their own, Gemini CLI inside its settings.
    fn hook_datei(&self, w: &Werkzeug) -> PathBuf {
        if w.hooks == Hooks::Codex { self.im_heim(".codex/hooks.json") } else { self.datei(w) }
    }
}

// --- files ----------------------------------------------------------------------------

/// The text of a file without a byte order mark; a missing file is an empty one.
fn lesen(p: &Path) -> Result<String> {
    match std::fs::read_to_string(p) {
        Ok(t) => Ok(t.trim_start_matches('\u{feff}').to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(anyhow!("{}: {e}", p.display())),
    }
}

/// A JSON object from a file. Anything else (comments, a typo) is an error, so that we never
/// write back less than the user had.
pub(crate) fn json_lesen(p: &Path) -> Result<Value> {
    let t = lesen(p)?;
    if t.trim().is_empty() {
        return Ok(json!({}));
    }
    match serde_json::from_str::<Value>(&t) {
        Ok(v) if v.is_object() => Ok(v),
        _ => bail!("{} lässt sich nicht als JSON lesen (Kommentare oder ein Tippfehler?). Neurogram ändert die Datei deshalb nicht.", p.display()),
    }
}

/// Writes next to the file and swaps it in, so a crash never leaves half a config.
pub(crate) fn schreiben(p: &Path, text: &str) -> Result<()> {
    if let Some(o) = p.parent() {
        std::fs::create_dir_all(o)?;
    }
    // a linked file (dotfiles kept elsewhere) stays a link: written in place
    if p.is_symlink() {
        return std::fs::write(p, text).map_err(|e| anyhow!("{}: {e}", p.display()));
    }
    let neu = p.with_extension("neurogram-neu");
    std::fs::write(&neu, text)?;
    // such files can hold keys: the new one is as private as the old one was
    if let Ok(m) = std::fs::metadata(p) {
        let _ = std::fs::set_permissions(&neu, m.permissions());
    }
    if let Err(e) = std::fs::rename(&neu, p) {
        let _ = std::fs::remove_file(&neu);
        return Err(anyhow!("{}: {e}", p.display()));
    }
    Ok(())
}

fn json_schreiben(p: &Path, v: &Value) -> Result<()> {
    schreiben(p, &(serde_json::to_string_pretty(v)? + "\n"))
}

// --- the tools (MCP) -------------------------------------------------------------------

fn eintrag(form: Form) -> Value {
    let exe = crate::claude::exe();
    match form {
        Form::Vscode => json!({"type": "stdio", "command": exe, "args": ["werkzeuge"]}),
        Form::Copilot => json!({"type": "stdio", "command": exe, "args": ["werkzeuge"], "tools": ["*"]}),
        Form::Opencode => json!({"type": "local", "command": [exe, "werkzeuge"]}),
        _ => json!({"command": exe, "args": ["werkzeuge"]}),
    }
}

/// Where the servers stand in a JSON file, as the keys from the top. OpenCode moved them from
/// "mcp" to "mcp.servers"; a file that still names servers directly under "mcp" stays that way.
fn ort(form: Form, v: &Value) -> Vec<&'static str> {
    match form {
        Form::Json(k) => vec![k],
        Form::Copilot => vec!["mcpServers"],
        Form::Vscode => vec!["servers"],
        Form::Opencode => {
            let alt = v["mcp"].as_object().is_some_and(|m| !m.contains_key("servers") && m.iter().any(|(k, x)| k != NAME && x.get("type").is_some()));
            if alt { vec!["mcp"] } else { vec!["mcp", "servers"] }
        }
        Form::Toml => vec![],
    }
}

/// Every place our entry may stand in (OpenCode: both formats).
fn orte_alle(form: Form, v: &Value) -> Vec<Vec<&'static str>> {
    if form == Form::Opencode { vec![vec!["mcp"], vec!["mcp", "servers"]] } else { vec![ort(form, v)] }
}

fn unter<'a>(v: &'a Value, weg: &[&str]) -> &'a Value {
    weg.iter().fold(v, |x, k| &x[*k])
}

fn unser_kopf(zeile: &str) -> bool {
    // the name may be quoted and the parts spaced: [ mcp_servers . "neurogram" ]
    let t: String = zeile.chars().filter(|c| !matches!(c, '"' | '\'' | ' ' | '\t')).collect();
    t.starts_with("[mcp_servers.neurogram]") || t.starts_with("[mcp_servers.neurogram.")
}

/// The TOML text without our table (and its sub-tables); everything else stays as it is.
fn toml_ohne(text: &str) -> String {
    toml_ohne_tabellen(text, unser_kopf)
}

fn toml_ohne_tabellen(text: &str, weg: impl Fn(&str) -> bool) -> String {
    let ende = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let (mut aus, mut drin) = (Vec::new(), false);
    for z in text.lines() {
        if z.trim().starts_with('[') {
            drin = weg(z);
        }
        if !drin {
            aus.push(z);
        }
    }
    while aus.last().is_some_and(|z| z.trim().is_empty()) {
        aus.pop();
    }
    let mut s = aus.join(ende);
    if !s.is_empty() {
        s.push_str(ende);
    }
    s
}

fn toml_mit(text: &str) -> String {
    let ende = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut s = toml_ohne(text);
    if !s.is_empty() {
        s.push_str(ende);
    }
    let exe = crate::claude::exe().replace('\\', "\\\\").replace('"', "\\\"");
    s + &format!("[mcp_servers.{NAME}]{ende}command = \"{exe}\"{ende}args = [\"werkzeuge\"]{ende}")
}

fn mcp_hat(o: &Orte, w: &Werkzeug) -> bool {
    let p = o.datei(w);
    if w.form == Form::Toml {
        return lesen(&p).is_ok_and(|t| t.lines().any(unser_kopf));
    }
    json_lesen(&p).is_ok_and(|v| orte_alle(w.form, &v).iter().any(|weg| unter(&v, weg)[NAME].get("command").is_some()))
}

fn mcp_setzen(o: &Orte, w: &Werkzeug, an: bool) -> Result<()> {
    let p = o.datei(w);
    if !an && !p.is_file() {
        return Ok(());
    }
    if w.form == Form::Toml {
        let alt = lesen(&p)?;
        // written as one value, a second table of the same name would break the file
        if an && alt.lines().any(|z| z.trim_start().strip_prefix("mcp_servers").is_some_and(|r| r.trim_start().starts_with('='))) {
            bail!("{}: „mcp_servers“ steht dort als ein einziger Wert. Neurogram ändert die Datei deshalb nicht; bitte den Eintrag von Hand ergänzen.", p.display());
        }
        let neu = if an { toml_mit(&alt) } else { toml_ohne(&alt) };
        return if neu == alt { Ok(()) } else { schreiben(&p, &neu) };
    }
    let alt = json_lesen(&p)?;
    let mut v = alt.clone();
    // gone from every place it may stand in, so a change of format leaves no second entry
    for weg in orte_alle(w.form, &alt) {
        let mut x = &mut v;
        for k in &weg {
            if !x[*k].is_object() {
                break;
            }
            x = &mut x[*k];
        }
        if unter(&alt, &weg)[NAME].get("command").is_some() {
            if let Some(m) = x.as_object_mut() {
                m.remove(NAME);
            }
        }
    }
    if an {
        let weg = ort(w.form, &alt);
        let mut x = &mut v;
        for k in &weg {
            if x.get(*k).is_some_and(|y| !y.is_object()) {
                bail!("{}: „{k}“ hat eine unerwartete Form. Neurogram ändert die Datei deshalb nicht.", p.display());
            }
            x = &mut x[*k];
        }
        x[NAME] = eintrag(w.form);
    }
    if v == alt { Ok(()) } else { json_schreiben(&p, &v) }
}

// --- hooks -----------------------------------------------------------------------------

/// One of our hook commands: `"…/ngr" <wort>`.
pub(crate) fn ist_unser(befehl: &str, wort: &str) -> bool {
    befehl.contains(&format!("ngr.exe\" {wort}")) || befehl.contains(&format!("ngr\" {wort}"))
}

/// Adds or refreshes our entries in a hooks map of the shape Claude Code, Codex and Gemini CLI
/// share: event → [{hooks: [{type, command, timeout}]}]. `liste`: (event, command word,
/// further arguments, timeout).
pub(crate) fn hooks_ein(d: &mut Value, liste: &[(&str, &str, &str, u32)], mit_name: bool) {
    if !d["hooks"].is_object() {
        d["hooks"] = json!({});
    }
    for &(ereignis, wort, mehr, zeit) in liste {
        let befehl = format!("\"{}\" {wort}{mehr}", crate::claude::exe());
        if !d["hooks"][ereignis].is_array() {
            d["hooks"][ereignis] = json!([]);
        }
        let gruppen = d["hooks"][ereignis].as_array_mut().unwrap();
        let mut gefunden = false;
        for g in gruppen.iter_mut() {
            for h in g["hooks"].as_array_mut().into_iter().flatten() {
                if ist_unser(h["command"].as_str().unwrap_or(""), wort) {
                    h["command"] = befehl.clone().into();
                    gefunden = true;
                }
            }
        }
        if !gefunden {
            let mut h = json!({"type": "command", "command": befehl, "timeout": zeit});
            if mit_name {
                h["name"] = NAME.into();
            }
            gruppen.push(json!({"hooks": [h]}));
        }
    }
}

/// Takes our entries out again and leaves no empty shells behind.
pub(crate) fn hooks_aus(d: &mut Value, liste: &[(&str, &str, &str, u32)]) {
    for &(ereignis, wort, ..) in liste {
        if let Some(gruppen) = d["hooks"][ereignis].as_array_mut() {
            for g in gruppen.iter_mut() {
                if let Some(hs) = g["hooks"].as_array_mut() {
                    hs.retain(|h| !ist_unser(h["command"].as_str().unwrap_or(""), wort));
                }
            }
            gruppen.retain(|g| g["hooks"].as_array().is_none_or(|h| !h.is_empty()));
            if gruppen.is_empty() {
                d["hooks"].as_object_mut().unwrap().remove(ereignis);
            }
        }
    }
    if d["hooks"].as_object().is_some_and(|h| h.is_empty()) {
        d.as_object_mut().unwrap().remove("hooks");
    }
}

fn hook_liste(h: Hooks) -> &'static [(&'static str, &'static str, &'static str, u32)] {
    match h {
        Hooks::Codex => &[("UserPromptSubmit", "einblenden", "", 10), ("SessionStart", "kern", "", 8)],
        Hooks::Gemini => &[("BeforeAgent", "einblenden", " gemini", 10_000), ("SessionStart", "kern", " gemini", 8_000)],
        Hooks::Keine => &[],
    }
}

fn hooks_hat(o: &Orte, w: &Werkzeug) -> bool {
    w.hooks != Hooks::Keine && lesen(&o.hook_datei(w)).is_ok_and(|t| ist_unser(&t.replace("\\\"", "\""), "einblenden"))
}

/// Is this line the head of the table in which Codex notes the approval of that hook?
fn freigabe_fuer(zeile: &str, hook: &str) -> bool {
    let gleich = |s: &str| {
        let s = s.replace("\\\\", "/").replace('\\', "/");
        if cfg!(windows) { s.to_lowercase() } else { s }
    };
    let z = zeile.trim();
    z.starts_with("[hooks.state.") && gleich(z).trim_end_matches(']').trim_end_matches(['"', '\'']).ends_with(&gleich(hook))
}

/// Codex runs a hook only once the user has approved it, and notes that in its config:
/// [hooks.state."<path of hooks.json>:<event>:<group>:<hook>"] with a trusted_hash.
fn codex_frei(o: &Orte, w: &Werkzeug, ereignis: &str, wort: &str, name: &str) -> bool {
    let p = o.hook_datei(w);
    let Ok(v) = json_lesen(&p) else { return false };
    let stelle = v["hooks"][ereignis].as_array().into_iter().flatten().enumerate().find_map(|(g, x)| {
        x["hooks"].as_array()?.iter().position(|h| ist_unser(h["command"].as_str().unwrap_or(""), wort)).map(|i| (g, i))
    });
    let Some((g, i)) = stelle else { return false };
    let gesucht = format!("{}:{name}:{g}:{i}", p.display());
    let (mut drin, mut frei, mut aus) = (false, false, false);
    for z in lesen(&o.datei(w)).unwrap_or_default().lines().map(str::trim) {
        if z.starts_with('[') {
            drin = freigabe_fuer(z, &gesucht);
        } else if drin {
            frei |= z.starts_with("trusted_hash");
            aus |= z.replace(' ', "").starts_with("enabled=false");
        }
    }
    frei && !aus
}

/// Our hooks are entered, but the assistant waits for the user's approval before it runs them.
pub fn hooks_warten(o: &Orte, id: &str) -> bool {
    LISTE.iter().find(|w| w.id == id && w.hooks == Hooks::Codex).is_some_and(|w| {
        hooks_hat(o, w) && !(codex_frei(o, w, "UserPromptSubmit", "einblenden", "user_prompt_submit") && codex_frei(o, w, "SessionStart", "kern", "session_start"))
    })
}

fn hooks_setzen(o: &Orte, w: &Werkzeug, an: bool) -> Result<()> {
    let p = o.hook_datei(w);
    if w.hooks == Hooks::Keine || (!an && !p.is_file()) {
        return Ok(());
    }
    let alt = json_lesen(&p)?;
    let mut v = alt.clone();
    if an {
        hooks_ein(&mut v, hook_liste(w.hooks), w.hooks == Hooks::Gemini);
    } else {
        hooks_aus(&mut v, hook_liste(w.hooks));
    }
    if v == alt {
        Ok(())
    } else if v.as_object().is_some_and(|m| m.is_empty()) && w.hooks == Hooks::Codex {
        Ok(std::fs::remove_file(&p)?) // the file only held our hooks
    } else {
        json_schreiben(&p, &v)
    }
}

// --- a note in the assistant's own instruction file -------------------------------------

pub(crate) const R_ANFANG: &str = "<!-- neurogram:anfang -->";
const R_ENDE: &str = "<!-- neurogram:ende -->";
/// What an assistant without hooks needs to be told once.
pub(crate) const REGELN: &str = "<!-- neurogram:anfang -->
## Memory: Neurogram

The user's long-term memory is the local Neurogram database, reached through the tools of the MCP server `neurogram`.

- Before a task that may depend on earlier decisions, the user's preferences or their setup, look it up with `recall` (a plain question). Fetch more text with `read` and the #number of a hit.
- Save new lasting knowledge (decisions, settings, paths, versions, preferences, corrections by the user) with `remember`: one or two self-contained sentences with absolute dates.
- Correct an existing note with `change` instead of saving a second one.
<!-- neurogram:ende -->";

pub(crate) fn regeln_ohne(text: &str) -> String {
    match (text.find(R_ANFANG), text.find(R_ENDE)) {
        (Some(a), Some(e)) if a < e => {
            let (davor, danach) = (text[..a].trim_end(), text[e + R_ENDE.len()..].trim_start());
            match (davor.is_empty(), danach.is_empty()) {
                (true, true) => String::new(),
                (false, true) => format!("{davor}\n"),
                (true, false) => danach.to_string(),
                (false, false) => format!("{davor}\n\n{danach}"),
            }
        }
        _ => text.to_string(),
    }
}

pub(crate) fn regeln_setzen(p: &Path, an: bool) -> Result<()> {
    if !an && !p.is_file() {
        return Ok(());
    }
    let alt = lesen(p)?;
    let ohne = regeln_ohne(&alt);
    let neu = if !an {
        ohne
    } else if ohne.trim().is_empty() {
        format!("{REGELN}\n")
    } else {
        format!("{}\n\n{REGELN}\n", ohne.trim_end())
    };
    if neu == alt {
        Ok(())
    } else if neu.trim().is_empty() {
        Ok(std::fs::remove_file(p)?) // the file only held our note
    } else {
        schreiben(p, &neu)
    }
}

// --- what the window and the command line use -------------------------------------------

/// The tools got English names: permissions, tool lists and our note in the instruction files
/// are carried over, so that nothing the user allowed or forbade is lost. Returns what failed.
pub fn namen_nachziehen(o: &Orte) -> Vec<String> {
    let mut fehler = Vec::new();
    let mut tun = |r: Result<()>| {
        if let Err(f) = r {
            fehler.push(f.to_string());
        }
    };
    for w in LISTE {
        let p = o.datei(w);
        if p.is_file() && mcp_hat(o, w) {
            tun(if w.form == Form::Toml { toml_namen(&p) } else { json_namen(&p, &orte_alle(w.form, &json_lesen(&p).unwrap_or_default())) });
        }
        if let Some(p) = w.regeln.map(|r| o.im_heim(r)).filter(|p| p.is_file()) {
            tun(regeln_namen(&p));
        }
    }
    // Cursor keeps what may run without asking in files of its own
    for d in [".cursor/cli-config.json", ".cursor/permissions.json"] {
        tun(json_namen(&o.im_heim(d), &[]));
    }
    fehler
}

fn toml_namen(p: &Path) -> Result<()> {
    let alt = lesen(p)?;
    let neu = crate::namen::toml_ergaenzen(&alt, unser_kopf);
    if neu == alt { Ok(()) } else { schreiben(p, &neu) }
}

/// Permission rules anywhere in the file, and the lists inside our entry (`wege`: where it may stand).
pub(crate) fn json_namen(p: &Path, wege: &[Vec<&'static str>]) -> Result<()> {
    // most files never mention us: not even parsed
    if !lesen(p)?.contains(NAME) {
        return Ok(());
    }
    let alt = json_lesen(p)?;
    let mut v = alt.clone();
    for weg in wege {
        let zeiger = format!("/{}/{NAME}", weg.join("/"));
        if let Some(e) = v.pointer_mut(&zeiger) {
            crate::namen::listen_ergaenzen(e);
        }
    }
    crate::namen::regeln_ergaenzen(&mut v);
    if v == alt { Ok(()) } else { json_schreiben(p, &v) }
}

/// Only our own marked block; the user's text around it stays as it is.
fn regeln_namen(p: &Path) -> Result<()> {
    let alt = lesen(p)?;
    let (Some(a), Some(e)) = (alt.find(R_ANFANG), alt.find(R_ENDE)) else { return Ok(()) };
    if a > e {
        return Ok(());
    }
    let neu = format!("{}{}{}", &alt[..a], crate::namen::im_text(&alt[a..e]), &alt[e..]);
    if neu == alt { Ok(()) } else { schreiben(p, &neu) }
}

/// Every known assistant: is it installed, are we connected, and what else it can take.
pub fn stand(o: &Orte) -> Value {
    Value::Array(
        LISTE
            .iter()
            .map(|w| {
                let regeln = w.regeln.map(|r| o.im_heim(r));
                json!({
                    "id": w.id,
                    "name": w.name,
                    "da": o.da(w),
                    "verbunden": mcp_hat(o, w),
                    // shown to the user: one kind of slash, the system's own
                    "datei": o.datei(w).components().collect::<PathBuf>(),
                    "hooks": w.hooks != Hooks::Keine,
                    "hooks_an": hooks_hat(o, w),
                    "hooks_warten": hooks_warten(o, w.id),
                    "regeln": w.regeln.map(|r| r.rsplit('/').next().unwrap_or(r)),
                    "regeln_an": regeln.is_some_and(|p| lesen(&p).is_ok_and(|t| t.contains(R_ANFANG))),
                })
            })
            .collect(),
    )
}

/// Are our hooks in this assistant's files?
pub fn hooks_an(o: &Orte, id: &str) -> bool {
    LISTE.iter().find(|w| w.id == id).is_some_and(|w| hooks_hat(o, w))
}

/// Connects one assistant (tools, and on request hooks and the note in its instruction file)
/// or takes everything of ours out of its files again.
pub fn setzen(o: &Orte, id: &str, an: bool, hooks: bool, regeln: bool) -> Result<()> {
    let w = LISTE.iter().find(|w| w.id == id).ok_or_else(|| anyhow!("Dieses Werkzeug kennt Neurogram nicht: {id}"))?;
    mcp_setzen(o, w, an)?;
    hooks_setzen(o, w, an && hooks)?;
    if let Some(r) = w.regeln {
        regeln_setzen(&o.im_heim(r), an && regeln)?;
    }
    Ok(())
}

/// Before uninstalling: nothing of ours stays in any assistant's files, whichever of its
/// possible files it stands in. What belongs to others stays as it is. Returns what failed.
pub fn entfernen(o: &Orte) -> Vec<String> {
    let mut fehler = Vec::new();
    let mut tun = |r: Result<()>| {
        if let Err(f) = r {
            fehler.push(f.to_string());
        }
    };
    for w in LISTE {
        let hooks = o.hook_datei(w);
        let freigaben = if w.hooks == Hooks::Codex { hook_stellen(&hooks) } else { Vec::new() };
        if w.hooks != Hooks::Keine && lesen(&hooks).is_ok_and(|t| t.contains("ngr")) {
            tun(hooks_setzen(o, w, false));
        }
        for p in o.alle_dateien(w) {
            tun(datei_saeubern(&p, w.form, &freigaben));
        }
        if let Some(r) = w.regeln {
            tun(regeln_setzen(&o.im_heim(r), false));
        }
    }
    for d in [".cursor/cli-config.json", ".cursor/permissions.json"] {
        tun(rechte_weg(&o.im_heim(d)));
    }
    fehler
}

/// Our hooks as Codex names them in its approvals: "<path>:<event>:<group>:<hook>".
fn hook_stellen(p: &Path) -> Vec<String> {
    let v = json_lesen(p).unwrap_or_default();
    let mut aus = Vec::new();
    for (ereignis, wort, name) in [("UserPromptSubmit", "einblenden", "user_prompt_submit"), ("SessionStart", "kern", "session_start")] {
        for (g, x) in v["hooks"][ereignis].as_array().into_iter().flatten().enumerate() {
            for (i, h) in x["hooks"].as_array().into_iter().flatten().enumerate() {
                if ist_unser(h["command"].as_str().unwrap_or(""), wort) {
                    aus.push(format!("{}:{name}:{g}:{i}", p.display()));
                }
            }
        }
    }
    aus
}

fn datei_saeubern(p: &Path, form: Form, freigaben: &[String]) -> Result<()> {
    let text = lesen(p)?;
    if form == Form::Toml {
        let neu = toml_ohne_tabellen(&text, |z| unser_kopf(z) || freigaben.iter().any(|f| freigabe_fuer(z, f)));
        return if neu.trim_end() == text.trim_end() {
            Ok(())
        } else if neu.trim().is_empty() && !p.is_symlink() {
            Ok(std::fs::remove_file(p)?) // the file only held what was ours
        } else {
            schreiben(p, &neu)
        };
    }
    if !text.contains(NAME) {
        return leer_weg(p, &text);
    }
    let alt = json_lesen(p)?;
    let mut v = alt.clone();
    for weg in orte_alle(form, &alt) {
        eintrag_weg(&mut v, &weg);
    }
    crate::namen::rechte_entfernen(&mut v);
    zurueckschreiben(p, &alt, &v)
}

/// Takes our server out, and the shells around it that are empty without it.
pub(crate) fn eintrag_weg(v: &mut Value, weg: &[&str]) {
    let Some(m) = v.as_object_mut() else { return };
    match weg.split_first() {
        None => {
            if m.get(NAME).is_some_and(|e| e.get("command").is_some()) {
                m.remove(NAME);
            }
        }
        Some((k, rest)) => {
            let Some(x) = m.get_mut(*k) else { return };
            let vorher = x.as_object().is_some_and(|x| !x.is_empty());
            eintrag_weg(x, rest);
            if vorher && x.as_object().is_some_and(|x| x.is_empty()) {
                m.remove(*k);
            }
        }
    }
}

/// Permission rules for our tools in a file that holds nothing else of ours.
pub(crate) fn rechte_weg(p: &Path) -> Result<()> {
    if !lesen(p)?.contains(NAME) {
        return Ok(());
    }
    let alt = json_lesen(p)?;
    let mut v = alt.clone();
    crate::namen::rechte_entfernen(&mut v);
    zurueckschreiben(p, &alt, &v)
}

/// Writes a file that something was taken out of; one that is empty now goes.
pub(crate) fn zurueckschreiben(p: &Path, alt: &Value, neu: &Value) -> Result<()> {
    if neu == alt {
        Ok(())
    } else if neu.as_object().is_some_and(|m| m.is_empty()) && !p.is_symlink() {
        Ok(std::fs::remove_file(p)?)
    } else {
        json_schreiben(p, neu)
    }
}

/// An empty list of servers is what disconnecting by hand leaves behind.
fn leer_weg(p: &Path, text: &str) -> Result<()> {
    let glatt: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let leer = ["{\"mcpServers\":{}}", "{\"servers\":{}}", "{\"mcp\":{\"servers\":{}}}", "{\"mcp\":{}}"].contains(&glatt.as_str());
    if leer && !p.is_symlink() { Ok(std::fs::remove_file(p)?) } else { Ok(()) }
}

/// For an assistant that is not in the list: what to paste into its MCP settings.
pub fn schnipsel() -> String {
    serde_json::to_string_pretty(&json!({"mcpServers": {NAME: eintrag(Form::Json("mcpServers"))}})).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn orte(name: &str) -> Orte {
        let o = std::env::temp_dir().join(format!("ng-anbinden-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&o);
        std::fs::create_dir_all(o.join("heim")).unwrap();
        std::fs::create_dir_all(o.join("konfig")).unwrap();
        Orte { heim: o.join("heim"), konfig: o.join("konfig"), paket: None, codex: None }
    }
    fn von<'a>(s: &'a Value, id: &str) -> &'a Value {
        s.as_array().unwrap().iter().find(|x| x["id"] == id).unwrap()
    }

    #[test]
    fn json_werkzeuge_behalten_fremde_eintraege() {
        let o = orte("json");
        let p = o.heim.join(".cursor/mcp.json");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "\u{feff}{\"mcpServers\": {\"anderer\": {\"command\": \"x\"}}, \"sonst\": 1}").unwrap();
        assert_eq!(von(&stand(&o), "cursor")["da"], true);
        assert_eq!(von(&stand(&o), "cursor")["verbunden"], false);
        assert_eq!(von(&stand(&o), "kiro")["da"], false);

        setzen(&o, "cursor", true, false, false).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v["mcpServers"]["anderer"]["command"], "x");
        assert_eq!(v["sonst"], 1);
        assert_eq!(v["mcpServers"]["neurogram"]["args"], json!(["werkzeuge"]));
        assert_eq!(von(&stand(&o), "cursor")["verbunden"], true);

        setzen(&o, "cursor", false, false, false).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v, json!({"mcpServers": {"anderer": {"command": "x"}}, "sonst": 1}));

        // each assistant gets its own shape
        setzen(&o, "vscode", true, false, false).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(o.konfig.join("Code/User/mcp.json")).unwrap()).unwrap();
        assert_eq!(v["servers"]["neurogram"]["type"], "stdio");
        setzen(&o, "opencode", true, false, false).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(o.heim.join(".config/opencode/opencode.json")).unwrap()).unwrap();
        assert_eq!(v["mcp"]["servers"]["neurogram"]["command"][1], "werkzeuge");
        assert!(v["mcp"]["servers"]["neurogram"].get("enabled").is_none());
        assert!(!o.heim.join(".config/opencode/opencode.neurogram-neu").exists());
        assert_eq!(von(&stand(&o), "opencode")["verbunden"], true);
        setzen(&o, "opencode", false, false, false).unwrap();
        assert_eq!(von(&stand(&o), "opencode")["verbunden"], false);

        // a file in OpenCode's older format keeps the names directly under "mcp"
        let p = o.heim.join(".config/opencode/opencode.json");
        std::fs::write(&p, r#"{"mcp": {"anderer": {"type": "local", "command": ["x"]}}}"#).unwrap();
        setzen(&o, "opencode", true, false, false).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v["mcp"]["neurogram"]["type"], "local");
        assert!(v["mcp"].get("servers").is_none());
        assert_eq!(von(&stand(&o), "opencode")["verbunden"], true);
        setzen(&o, "opencode", false, false, false).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v, json!({"mcp": {"anderer": {"type": "local", "command": ["x"]}}}));

        // Claude Desktop from the Microsoft Store: its own folder wins over the usual one
        let mut o = o;
        o.paket = Some(o.heim.join("paket"));
        std::fs::create_dir_all(o.heim.join("paket/Claude")).unwrap();
        setzen(&o, "claude-desktop", true, false, false).unwrap();
        assert!(o.heim.join("paket/Claude/claude_desktop_config.json").is_file());
        assert!(!o.konfig.join("Claude/claude_desktop_config.json").exists());

        std::fs::create_dir_all(o.heim.join(".copilot")).unwrap();
        setzen(&o, "copilot", true, false, false).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(o.heim.join(".copilot/mcp-config.json")).unwrap()).unwrap();
        assert_eq!(v["mcpServers"]["neurogram"]["tools"], json!(["*"]));
        assert_eq!(v["mcpServers"]["neurogram"]["type"], "stdio");
    }

    #[test]
    fn neue_namen_behalten_erlaubnisse() {
        let o = orte("namen");
        let lege = |d: &str, t: &str| {
            let p = o.heim.join(d);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, t).unwrap();
            p
        };
        let kiro = lege(".kiro/settings/mcp.json", r#"{"mcpServers": {"anderer": {"command": "x", "autoApprove": ["lesen"]}, "neurogram": {"command": "ngr", "args": ["werkzeuge"], "autoApprove": ["erinnern"], "disabledTools": ["loeschen"]}}}"#);
        let cursor = lege(".cursor/cli-config.json", r#"{"permissions": {"allow": ["Mcp(neurogram:erinnern)"], "deny": []}}"#);
        let codex = lege(".codex/config.toml", "[mcp_servers.neurogram]\ncommand = \"ngr\"\nenabled_tools = [\"erinnern\"]\n");
        let block = REGELN.replace("`recall`", "`erinnern`").replace("`read`", "`lesen`").replace("`remember`", "`merken`").replace("`change`", "`aendern`");
        let regeln = lege(".codex/AGENTS.md", &format!("Mein `lesen` bleibt.\n\n{block}\n"));
        let fremd = "{ // nothing of ours\n}";
        let gemini = lege(".gemini/settings.json", fremd);

        assert_eq!(namen_nachziehen(&o), Vec::<String>::new());
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&kiro).unwrap()).unwrap();
        assert_eq!(v["mcpServers"]["neurogram"], json!({"command": "ngr", "args": ["werkzeuge"], "autoApprove": ["erinnern", "recall"], "disabledTools": ["loeschen", "delete"]}));
        assert_eq!(v["mcpServers"]["anderer"]["autoApprove"], json!(["lesen"]));
        assert!(std::fs::read_to_string(&cursor).unwrap().contains("Mcp(neurogram:recall)"));
        assert!(std::fs::read_to_string(&codex).unwrap().contains("[\"erinnern\", \"recall\"]"));
        assert_eq!(std::fs::read_to_string(&regeln).unwrap(), format!("Mein `lesen` bleibt.\n\n{REGELN}\n"));
        assert_eq!(std::fs::read_to_string(&gemini).unwrap(), fremd);
    }

    #[test]
    fn unlesbare_datei_bleibt_unberuehrt() {
        let o = orte("kaputt");
        let p = o.heim.join(".cursor/mcp.json");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let eigen = "{\n  // my servers\n  \"mcpServers\": {}\n}";
        std::fs::write(&p, eigen).unwrap();
        assert!(setzen(&o, "cursor", true, false, false).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), eigen);
        assert!(setzen(&o, "gibtesnicht", true, false, false).is_err());
    }

    #[test]
    fn toml_tabelle_kommt_und_geht() {
        let o = orte("toml");
        let p = o.heim.join(".codex/config.toml");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let eigen = "model = \"x\"\r\n\r\n[mcp_servers.anderer]\r\ncommand = \"npx\"\r\nargs = [\"-y\", \"etwas\"]\r\n\r\n[profile.a]\r\nb = 1\r\n";
        std::fs::write(&p, eigen).unwrap();

        setzen(&o, "codex", true, false, false).unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(t.starts_with(eigen), "{t}");
        assert!(t.contains("[mcp_servers.neurogram]\r\ncommand = \""));
        assert!(!t.replace("\r\n", "").contains('\n'), "line endings stay as they were");
        setzen(&o, "codex", true, false, false).unwrap(); // a second time adds nothing
        assert_eq!(std::fs::read_to_string(&p).unwrap(), t);
        assert_eq!(von(&stand(&o), "codex")["verbunden"], true);

        setzen(&o, "codex", false, false, false).unwrap();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), eigen);

        // our table in the middle, with a sub-table
        let mitte = "[mcp_servers.neurogram]\ncommand = \"alt\"\n\n[mcp_servers.neurogram.env]\nA = \"1\"\n\n[profile.a]\nb = 1\n";
        assert_eq!(toml_ohne(mitte), "[profile.a]\nb = 1\n");
        // one inline value instead of tables: a second definition would break the file
        let einzeilig = "mcp_servers = { anderer = { command = \"npx\" } }\n";
        std::fs::write(&p, einzeilig).unwrap();
        assert!(setzen(&o, "codex", true, false, false).is_err());
        assert_eq!(std::fs::read_to_string(&p).unwrap(), einzeilig);
        // Grok Build keeps the same kind of file
        setzen(&o, "grok", true, false, false).unwrap();
        assert!(std::fs::read_to_string(o.heim.join(".grok/config.toml")).unwrap().starts_with("[mcp_servers.neurogram]\n"));
    }

    #[test]
    fn hooks_und_hinweis() {
        let o = orte("hooks");
        std::fs::create_dir_all(o.heim.join(".codex")).unwrap();
        std::fs::write(o.heim.join(".codex/AGENTS.md"), "# Meine Regeln\n\n- kurz antworten\n").unwrap();
        setzen(&o, "codex", true, true, true).unwrap();
        let h: Value = serde_json::from_str(&std::fs::read_to_string(o.heim.join(".codex/hooks.json")).unwrap()).unwrap();
        assert!(h["hooks"]["UserPromptSubmit"][0]["hooks"][0]["command"].as_str().unwrap().ends_with("\" einblenden"));
        assert_eq!(h["hooks"]["SessionStart"][0]["hooks"][0]["timeout"], 8);
        let s = stand(&o);
        assert_eq!(von(&s, "codex")["hooks_an"], true);
        assert_eq!(von(&s, "codex")["regeln_an"], true);
        assert_eq!(von(&s, "codex")["regeln"], "AGENTS.md");
        let r = std::fs::read_to_string(o.heim.join(".codex/AGENTS.md")).unwrap();
        assert!(r.starts_with("# Meine Regeln\n\n- kurz antworten\n\n<!-- neurogram:anfang -->"));
        setzen(&o, "codex", true, true, true).unwrap(); // twice: still one block
        assert_eq!(std::fs::read_to_string(o.heim.join(".codex/AGENTS.md")).unwrap(), r);

        // hooks off, tools stay
        setzen(&o, "codex", true, false, true).unwrap();
        assert!(!o.heim.join(".codex/hooks.json").exists());
        assert_eq!(von(&stand(&o), "codex")["verbunden"], true);

        assert_eq!(entfernen(&o), Vec::<String>::new());
        assert_eq!(std::fs::read_to_string(o.heim.join(".codex/AGENTS.md")).unwrap(), "# Meine Regeln\n\n- kurz antworten\n");
        assert_eq!(von(&stand(&o), "codex")["verbunden"], false);

        // Gemini CLI: hooks live in the settings, next to the user's own
        let p = o.heim.join(".gemini/settings.json");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, r#"{"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "eigenes.sh"}]}]}, "theme": "dunkel"}"#).unwrap();
        setzen(&o, "gemini", true, true, false).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v["hooks"]["SessionStart"].as_array().unwrap().len(), 2);
        assert!(v["hooks"]["BeforeAgent"][0]["hooks"][0]["command"].as_str().unwrap().ends_with("\" einblenden gemini"));
        assert_eq!(v["hooks"]["BeforeAgent"][0]["hooks"][0]["timeout"], 10_000);
        assert_eq!(v["mcpServers"]["neurogram"]["args"][0], "werkzeuge");
        assert!(!o.heim.join(".gemini/GEMINI.md").exists());
        setzen(&o, "gemini", false, false, false).unwrap();
        let v: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(v["hooks"], json!({"SessionStart": [{"hooks": [{"type": "command", "command": "eigenes.sh"}]}]}));
        assert_eq!(v["theme"], "dunkel");
    }

    /// Every file below a folder with its content.
    fn inhalt(o: &Path) -> std::collections::BTreeMap<PathBuf, String> {
        let mut m = std::collections::BTreeMap::new();
        for e in std::fs::read_dir(o).into_iter().flatten().flatten() {
            if e.path().is_dir() { m.extend(inhalt(&e.path())) } else { m.insert(e.path(), std::fs::read_to_string(e.path()).unwrap()); }
        }
        m
    }

    #[test]
    fn entfernen_stellt_den_zustand_von_vorher_her() {
        // nothing was there: nothing is left
        let o = orte("urzustand-leer");
        for w in LISTE {
            setzen(&o, w.id, true, w.hooks != Hooks::Keine, w.regeln.is_some()).unwrap();
        }
        assert!(inhalt(&o.heim).len() + inhalt(&o.konfig).len() >= LISTE.len());
        assert_eq!(entfernen(&o), Vec::<String>::new());
        let rest: Vec<_> = inhalt(&o.heim).into_iter().chain(inhalt(&o.konfig)).collect();
        assert!(rest.is_empty(), "{rest:?}");

        // the user's own things were there: they are as before, also what was approved for us is gone
        let o = orte("urzustand-voll");
        let mut vorher = Vec::new();
        for w in LISTE {
            let p = o.datei(w);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            let text = match w.form {
                Form::Toml => "# mine\nmodel = \"x\"\n\n[mcp_servers.anderer]\ncommand = \"npx\"\n".to_string(),
                _ => {
                    let mut v = json!({"eigenes": [1, 2]});
                    let weg = orte_alle(w.form, &v).remove(0);
                    let mut x = &mut v;
                    for k in &weg {
                        x = &mut x[*k];
                    }
                    *x = json!({"anderer": {"command": "npx", "autoApprove": ["lesen"]}});
                    v.to_string()
                }
            };
            std::fs::write(&p, &text).unwrap();
            vorher.push((p, text, w.form == Form::Toml));
            if let Some(r) = w.regeln {
                let p = o.im_heim(r);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::write(&p, "# Meine Regeln\n\n- kurz\n").unwrap();
                vorher.push((p, "# Meine Regeln\n\n- kurz\n".into(), true));
            }
        }
        for w in LISTE {
            setzen(&o, w.id, true, w.hooks != Hooks::Keine, w.regeln.is_some()).unwrap();
        }
        assert_eq!(entfernen(&o), Vec::<String>::new());
        for (p, text, genau) in &vorher {
            let da = std::fs::read_to_string(p).unwrap();
            if *genau {
                assert_eq!(&da, text, "{}", p.display());
            } else {
                let lies = |t: &str| serde_json::from_str::<Value>(t).unwrap();
                assert_eq!(lies(&da), lies(text), "{}", p.display());
            }
        }
        let mehr: Vec<_> = inhalt(&o.heim).into_keys().chain(inhalt(&o.konfig).into_keys()).filter(|p| !vorher.iter().any(|v| v.0 == *p)).collect();
        assert!(mehr.is_empty(), "{mehr:?}");
        // a second time finds nothing to do
        assert_eq!(entfernen(&o), Vec::<String>::new());
    }

    #[test]
    fn devin_hat_seinen_eigenen_ort() {
        let o = orte("devin");
        let ordner = if cfg!(windows) { o.konfig.join("devin") } else { o.heim.join(".config/devin") };
        std::fs::create_dir_all(&ordner).unwrap();
        // left over from the time the editor was called Windsurf
        std::fs::create_dir_all(o.heim.join(".codeium/windsurf")).unwrap();
        assert_eq!(von(&stand(&o), "devin")["da"], true);
        setzen(&o, "devin", true, false, false).unwrap();
        assert!(ordner.join("mcp_config.json").is_file());
        assert!(!o.heim.join(".codeium/windsurf/mcp_config.json").exists());
        assert_eq!(von(&stand(&o), "windsurf")["verbunden"], false);
    }

    #[test]
    fn codex_an_anderem_ort() {
        let mut o = orte("codexhome");
        let c = o.heim.join("eigen");
        std::fs::create_dir_all(&c).unwrap();
        o.codex = Some(c.clone());
        assert_eq!(von(&stand(&o), "codex")["da"], true);
        setzen(&o, "codex", true, true, true).unwrap();
        for d in ["config.toml", "hooks.json", "AGENTS.md"] {
            assert!(c.join(d).is_file(), "{d}");
        }
        assert!(!o.heim.join(".codex").exists());
        assert_eq!(o.im_heim(".codexalt"), o.heim.join(".codexalt"));
    }

    #[test]
    fn toml_kopf_in_anfuehrungszeichen() {
        let o = orte("kopf");
        let p = o.heim.join(".codex/config.toml");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, "[mcp_servers.\"neurogram\"]\ncommand = \"alt\"\n\n[ mcp_servers . 'neurogram' . env ]\nA = \"1\"\n\n[mcp_servers.neurogram2]\ncommand = \"x\"\n").unwrap();
        assert_eq!(von(&stand(&o), "codex")["verbunden"], true);
        setzen(&o, "codex", true, false, false).unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(!t.contains("alt") && !t.contains("env"), "{t}");
        assert_eq!(t.lines().filter(|z| unser_kopf(z)).count(), 1);
        assert!(t.contains("[mcp_servers.neurogram2]"));
    }

    #[test]
    fn codex_hooks_warten_auf_die_freigabe() {
        let o = orte("frei");
        let hooks = o.heim.join(".codex/hooks.json");
        std::fs::create_dir_all(hooks.parent().unwrap()).unwrap();
        std::fs::write(&hooks, r#"{"hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "eigenes.sh"}]}]}}"#).unwrap();
        assert!(!hooks_warten(&o, "codex"));
        setzen(&o, "codex", true, true, false).unwrap();
        assert!(hooks_warten(&o, "codex"));
        let p = o.heim.join(".codex/config.toml");
        let ohne = std::fs::read_to_string(&p).unwrap();
        // the way Codex writes it; a Windows path has its backslashes doubled
        let pfad = hooks.display().to_string().replace('\\', "\\\\");
        let frei = |stelle: &str, mehr: &str| format!("\n[hooks.state.\"{pfad}:{stelle}\"]\n{mehr}trusted_hash = \"sha256:00\"\n");
        // the user's own hook comes first: only its approval is not ours
        std::fs::write(&p, format!("{ohne}{}{}", frei("session_start:0:0", ""), frei("user_prompt_submit:0:0", ""))).unwrap();
        assert!(hooks_warten(&o, "codex"));
        std::fs::write(&p, format!("{ohne}{}{}", frei("session_start:1:0", ""), frei("user_prompt_submit:0:0", ""))).unwrap();
        assert!(!hooks_warten(&o, "codex"));
        std::fs::write(&p, format!("{ohne}{}{}", frei("session_start:1:0", "enabled = false\n"), frei("user_prompt_submit:0:0", ""))).unwrap();
        assert!(hooks_warten(&o, "codex"));
        assert!(!hooks_warten(&o, "gemini"));
    }
}
