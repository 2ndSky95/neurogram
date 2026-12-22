//! The assistants on this machine that can write for Neurogram (learning, overview cards):
//! Claude Code and Codex. Where their program is, whether the user is signed in, and the sign-in
//! itself, which the window shows step by step instead of leaving the user with a bare terminal.
//!
//! Only programs whose maker offers a call without a window for this, and which report the
//! tokens they used, belong here.
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};

use crate::umgebung::ohne_sitzung;

pub const CLAUDE: &str = "claude";
pub const CODEX: &str = "codex";

pub struct Ki {
    pub id: &'static str,
    /// The program, as the user knows it.
    pub programm: &'static str,
    /// Short name: whose quota it is.
    pub name: &'static str,
    pub firma: &'static str,
    anmelden: &'static [&'static str],
    stand: &'static [&'static str],
    /// Hosts its sign-in page may be on: only such an address is ever shown or opened.
    seiten: &'static [&'static str],
}

pub const LISTE: [Ki; 2] = [
    Ki {
        id: CLAUDE,
        programm: "Claude Code",
        name: "Claude",
        firma: "Anthropic",
        anmelden: &["auth", "login"],
        stand: &["auth", "status"],
        seiten: &["claude.ai", "claude.com", "anthropic.com"],
    },
    Ki { id: CODEX, programm: "Codex", name: "Codex", firma: "OpenAI", anmelden: &["login"], stand: &["login", "status"], seiten: &["openai.com", "chatgpt.com"] },
];

pub fn ki(id: &str) -> Option<&'static Ki> {
    LISTE.iter().find(|k| k.id == id)
}

/// The first file with one of these names on the PATH or in the usual places of installers.
pub(crate) fn programm(name: &str) -> Option<PathBuf> {
    let namen: Vec<String> = if cfg!(windows) { vec![format!("{name}.exe"), format!("{name}.cmd")] } else { vec![name.to_string()] };
    let mut orte: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(h) = dirs::home_dir() {
        orte.push(h.join(".local").join("bin"));
    }
    // a program started from the desktop does not always get the terminal's PATH
    if cfg!(target_os = "macos") {
        orte.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    if cfg!(windows) {
        orte.extend(dirs::config_dir().map(|d| d.join("npm")));
    }
    orte.iter().flat_map(|o| namen.iter().map(move |n| o.join(n))).find(|p| p.is_file())
}

pub fn cli(id: &str) -> Option<PathBuf> {
    ki(id).and_then(|k| programm(k.id))
}

/// What the window needs to know about each of them.
pub fn liste() -> Value {
    LISTE.iter().map(|k| json!({"id": k.id, "programm": k.programm, "name": k.name, "firma": k.firma, "da": cli(k.id).is_some()})).collect()
}

/// Codex's own folder: ~/.codex, or where CODEX_HOME points.
pub fn codex_ordner() -> PathBuf {
    crate::anbinden::Orte::echt().im_heim(".codex")
}

/// When the user last signed in, where the program keeps that in a file (unknown in a keychain).
pub fn anmeldung_zeit(id: &str) -> Option<SystemTime> {
    let datei = match id {
        CLAUDE => std::env::var_os("CLAUDE_CONFIG_DIR").filter(|o| !o.is_empty()).map(PathBuf::from).unwrap_or_else(crate::claude::claude_ordner).join(".credentials.json"),
        CODEX => codex_ordner().join("auth.json"),
        _ => return None,
    };
    std::fs::metadata(datei).and_then(|m| m.modified()).ok()
}

// --- the conversations they keep -------------------------------------------------------

pub fn verlauf_ordner() -> PathBuf {
    std::env::var_os("NEUROGRAM_VERLAEUFE")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".claude").join("projects"))
}

/// Main sessions only (`projects/<project>/<session>.jsonl`); subagent transcripts are internal.
pub(crate) fn verlauf_dateien() -> Vec<PathBuf> {
    let mut v = Vec::new();
    let Ok(projekte) = std::fs::read_dir(verlauf_ordner()) else { return v };
    // The helper's own runs (learning, cards) must never be read back in.
    let helfer: String = crate::pfade::helfer_ordner().to_string_lossy().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    for p in projekte.flatten() {
        if p.file_name().to_string_lossy().eq_ignore_ascii_case(&helfer) {
            continue;
        }
        let Ok(dateien) = std::fs::read_dir(p.path()) else { continue };
        for d in dateien.flatten() {
            let pfad = d.path();
            if pfad.is_file() && pfad.extension().is_some_and(|e| e == "jsonl") {
                v.push(pfad);
            }
        }
    }
    v
}

/// Every conversation Codex keeps: sessions/<year>/<month>/<day>/rollout-*.jsonl, and the ones the
/// user archived.
pub(crate) fn codex_dateien() -> Vec<PathBuf> {
    fn sammeln(o: &Path, tiefe: u32, v: &mut Vec<PathBuf>) {
        for d in std::fs::read_dir(o).into_iter().flatten().flatten() {
            let (p, Ok(t)) = (d.path(), d.file_type()) else { continue };
            if t.is_dir() && tiefe > 0 {
                sammeln(&p, tiefe - 1, v);
            } else if t.is_file() && p.extension().is_some_and(|e| e == "jsonl") && d.file_name().to_string_lossy().starts_with("rollout-") {
                v.push(p);
            }
        }
    }
    let mut v = Vec::new();
    for u in ["sessions", "archived_sessions"] {
        sammeln(&codex_ordner().join(u), 4, &mut v);
    }
    v
}

/// How many conversations there are and how large they are, for the window: (folder, number, bytes).
pub fn verlauf_zahl(codex: bool) -> (PathBuf, usize, u64) {
    let (ordner, dateien) = if codex { (codex_ordner().join("sessions"), codex_dateien()) } else { (verlauf_ordner(), verlauf_dateien()) };
    let bytes = dateien.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    (ordner, dateien.len(), bytes)
}

// --- Codex's own settings --------------------------------------------------------------

/// A value at the top of Codex's config.toml (before the first table), without its quotes.
pub(crate) fn codex_wert(text: &str, name: &str) -> Option<String> {
    text.trim_start_matches('\u{feff}').lines().map(str::trim).take_while(|z| !z.starts_with('[')).find_map(|z| {
        let w = z.strip_prefix(name)?.trim_start().strip_prefix('=')?.trim();
        let q = w.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        w[1..].split(q).next().map(str::to_string)
    })
}

fn codex_config() -> String {
    std::fs::read_to_string(codex_ordner().join("config.toml")).unwrap_or_default()
}

/// The user gave Codex a provider of their own: then neither OpenAI's sign-in nor its models apply.
pub fn codex_eigener_anbieter() -> bool {
    codex_wert(&codex_config(), "model_provider").is_some_and(|p| p != "openai")
}

/// Where Codex keeps the sign-in, when the user chose that (else it looks in its default place).
pub fn codex_ablage() -> Option<String> {
    codex_wert(&codex_config(), "cli_auth_credentials_store").filter(|w| w.chars().all(|c| c.is_ascii_alphanumeric()))
}

pub(crate) fn ohne_fenster(c: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    c
}

/// Ends a program together with what it started: from npm both are a small starter around the
/// real program, which would live on (and keep the port of the sign-in).
pub(crate) fn beenden(k: &mut Child) {
    #[cfg(windows)]
    let _ = ohne_fenster(Command::new("taskkill").args(["/T", "/F", "/PID", &k.id().to_string()])).output();
    #[cfg(not(windows))]
    {
        let _ = Command::new("kill").arg(k.id().to_string()).output();
        for _ in 0..20 {
            if matches!(k.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let _ = k.kill();
    let _ = k.wait();
}

/// The programs `laufen` waits for right now.
static LAEUFE: Mutex<Vec<Child>> = Mutex::new(Vec::new());

/// Neurogram ends: a run under way ends too, and none can start any more.
pub fn abbrechen() {
    let mut g = LAEUFE.lock().unwrap_or_else(|p| p.into_inner());
    for mut k in g.drain(..) {
        beenden(&mut k);
    }
    std::mem::forget(g);
}

/// Runs a program without a window. Question in and both outputs out go on their own threads: a
/// full pipe must not block. None = it did not finish in time and was ended.
pub(crate) fn laufen(c: &mut Command, frage: &str, hoechstens: Duration) -> Result<Option<(bool, Vec<u8>, Vec<u8>)>> {
    let mut laeufe = LAEUFE.lock().unwrap_or_else(|p| p.into_inner());
    let mut k = ohne_sitzung(ohne_fenster(c)).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    // Windows ends it, and what it started itself, together with this program, however that ends
    #[cfg(all(windows, feature = "rechnen"))]
    let _gruppe = crate::lernmodell::windows::Gruppe::mit(&k);
    let mut ein = k.stdin.take().unwrap();
    let frage = frage.to_string();
    std::thread::spawn(move || {
        let _ = ein.write_all(frage.as_bytes());
    });
    fn alles(mut r: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = r.read_to_end(&mut v);
            v
        })
    }
    let (aus, fehler) = (alles(k.stdout.take().unwrap()), alles(k.stderr.take().unwrap()));
    let nr = k.id();
    laeufe.push(k);
    drop(laeufe);
    let bis = Instant::now() + hoechstens;
    loop {
        let mut laeufe = LAEUFE.lock().unwrap_or_else(|p| p.into_inner());
        let Some(i) = laeufe.iter().position(|k| k.id() == nr) else { bail!("Neurogram wurde beendet.") };
        if let Some(s) = laeufe[i].try_wait()? {
            laeufe.remove(i);
            drop(laeufe);
            return Ok(Some((s.success(), aus.join().unwrap_or_default(), fehler.join().unwrap_or_default())));
        }
        if Instant::now() > bis {
            let mut k = laeufe.remove(i);
            drop(laeufe);
            beenden(&mut k);
            return Ok(None);
        }
        drop(laeufe);
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Is the user signed in there? None = could not be found out.
pub fn angemeldet(id: &str) -> Option<bool> {
    let k = ki(id)?;
    if id == CODEX && (codex_eigener_anbieter() || std::env::var_os("CODEX_API_KEY").is_some_and(|s| !s.is_empty())) {
        return Some(true);
    }
    let (gut, aus, fehler) = laufen(Command::new(cli(id)?).args(k.stand), "", Duration::from_secs(20)).ok()??;
    if gut {
        return Some(true);
    }
    // an older version without this command also fails: only a clear no counts
    let t = format!("{}{}", String::from_utf8_lossy(&aus), String::from_utf8_lossy(&fehler)).to_lowercase();
    (t.contains("not logged in") || t.replace(' ', "").contains("\"loggedin\":false")).then_some(false)
}

// --- the sign-in -----------------------------------------------------------------------

struct Anmeldung {
    ki: &'static Ki,
    kind: Child,
    /// for the code a browser page may show instead of coming back by itself
    ein: Option<ChildStdin>,
    text: Arc<Mutex<String>>,
    seit: Instant,
    /// how it ended
    ende: Option<bool>,
}
static ANMELDUNG: Mutex<Option<Anmeldung>> = Mutex::new(None);
const GEDULD: Duration = Duration::from_secs(600);

/// The address of the sign-in page in what the program printed.
fn adresse(text: &str, seiten: &[&str]) -> Option<String> {
    text.split("https://").skip(1).find_map(|r| {
        let ganz: String = r.chars().take_while(|c| !c.is_whitespace() && !c.is_control() && !matches!(c, '"' | '\'' | '<' | '>')).collect();
        let host = ganz.split(['/', '?', '#']).next()?;
        // more text may still be on its way: an address counts once something follows it
        let fertig = r.len() > ganz.len();
        (fertig && seiten.iter().any(|s| host == *s || host.ends_with(&format!(".{s}")))).then(|| format!("https://{ganz}"))
    })
}

fn mitlesen(mut r: impl Read + Send + 'static, ziel: Arc<Mutex<String>>) {
    std::thread::spawn(move || {
        let mut b = [0u8; 2048];
        while let Ok(n) = r.read(&mut b) {
            if n == 0 {
                break;
            }
            let mut t = ziel.lock().unwrap();
            if t.len() < 100_000 {
                t.push_str(&String::from_utf8_lossy(&b[..n]));
            }
        }
    });
}

/// Starts the sign-in: the program opens the browser by itself and waits there for the user.
pub fn anmelden_starten(id: &str) -> Result<()> {
    let k = ki(id).ok_or_else(|| anyhow!("unknown assistant: {id}"))?;
    let cli = cli(id).ok_or_else(|| anyhow!("{} nicht gefunden", k.programm))?;
    anmelden_starten_mit(k, &cli)
}

fn anmelden_starten_mit(k: &'static Ki, cli: &Path) -> Result<()> {
    let mut a = ANMELDUNG.lock().unwrap();
    if let Some(mut alt) = a.take().filter(|x| x.ende.is_none()) {
        beenden(&mut alt.kind);
    }
    let mut kind = ohne_sitzung(ohne_fenster(Command::new(cli).args(k.anmelden))).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let text = Arc::new(Mutex::new(String::new()));
    mitlesen(kind.stdout.take().unwrap(), text.clone());
    mitlesen(kind.stderr.take().unwrap(), text.clone());
    *a = Some(Anmeldung { ki: k, ein: kind.stdin.take(), kind, text, seit: Instant::now(), ende: None });
    Ok(())
}

/// How far the sign-in is: {ki, laeuft, fertig, browser (its page is known), code (it takes one)}.
pub fn anmelden_stand() -> Value {
    let mut g = ANMELDUNG.lock().unwrap();
    let Some(a) = g.as_mut() else { return json!({"laeuft": false, "fertig": false, "browser": false, "code": false}) };
    if a.ende.is_none() {
        if let Ok(Some(s)) = a.kind.try_wait() {
            a.ende = Some(s.success());
        } else if a.seit.elapsed() > GEDULD {
            beenden(&mut a.kind);
            a.ende = Some(false);
        }
    }
    let t = a.text.lock().unwrap();
    json!({"ki": a.ki.id, "laeuft": a.ende.is_none(), "fertig": a.ende == Some(true), "browser": adresse(&t, a.ki.seiten).is_some(),
        "code": t.to_lowercase().contains("paste code")})
}

/// The page to sign in on, for opening it once more.
pub fn anmelden_adresse() -> Option<String> {
    let g = ANMELDUNG.lock().unwrap();
    g.as_ref().filter(|a| a.ende.is_none()).and_then(|a| adresse(&a.text.lock().unwrap(), a.ki.seiten))
}

/// Hands over the code the browser page showed.
pub fn anmelden_code(code: &str) -> Result<()> {
    let code: String = code.trim().chars().filter(|c| !c.is_control()).collect();
    let mut g = ANMELDUNG.lock().unwrap();
    match g.as_mut().filter(|a| a.ende.is_none()).and_then(|a| a.ein.as_mut()) {
        Some(e) if !code.is_empty() => Ok(writeln!(e, "{code}").and_then(|_| e.flush())?),
        _ => bail!("Die Anmeldung wurde nicht abgeschlossen."),
    }
}

pub fn anmelden_abbrechen() {
    if let Some(mut a) = ANMELDUNG.lock().unwrap().take() {
        if a.ende.is_none() {
            beenden(&mut a.kind);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nur_die_eigene_anmeldeseite() {
        let c = ki(CODEX).unwrap().seiten;
        let t = "Starting local login server on http://localhost:1455.\nIf your browser did not open, navigate to this URL to authenticate:\n\nhttps://auth.openai.com/oauth/authorize?a=b&c=d\n\nOn a remote";
        assert_eq!(adresse(t, c).unwrap(), "https://auth.openai.com/oauth/authorize?a=b&c=d");
        // only half of it arrived so far
        assert!(adresse("https://auth.openai.com/oau", c).is_none());
        assert!(adresse("https://auth.openai.com.boese.example/x \n", c).is_none());
        assert!(adresse("https://boeseopenai.com/x \n", c).is_none());
        let t = "Opening browser to sign in…\nIf the browser didn't open, visit:\nhttps://claude.ai/oauth/authorize?z-1\nPaste code here if prompted > ";
        assert_eq!(adresse(t, ki(CLAUDE).unwrap().seiten).unwrap(), "https://claude.ai/oauth/authorize?z-1");
    }

    #[test]
    fn werte_aus_der_codex_datei() {
        let t = "# x\nmodel = \"gpt\"\nmodel_provider='azure' # mine\ncli_auth_credentials_store = \"keyring\"\n[model_providers.azure]\nname = \"n\"\nmodel_provider = \"z\"\n";
        assert_eq!(codex_wert(t, "model_provider").as_deref(), Some("azure"));
        assert_eq!(codex_wert(t, "cli_auth_credentials_store").as_deref(), Some("keyring"));
        assert_eq!(codex_wert(t, "name"), None);
        assert_eq!(codex_wert("", "model"), None);
    }

    /// With the real programs, see .github/workflows/ki.yml: without a console, without being
    /// signed in, the sign-in still names its page, and giving up ends it.
    #[test]
    #[ignore = "needs the real programs"]
    fn echte_programme() {
        for k in &LISTE {
            assert_eq!(angemeldet(k.id), Some(false), "{}", k.id);
            anmelden_starten(k.id).unwrap();
            let seite = (0..600).find_map(|_| anmelden_adresse().or_else(|| { std::thread::sleep(Duration::from_millis(100)); None }));
            let text = ANMELDUNG.lock().unwrap().as_ref().unwrap().text.lock().unwrap().clone();
            assert!(seite.is_some(), "{}: {text}", k.id);
            assert_eq!(anmelden_stand()["laeuft"], true);
            anmelden_abbrechen();
        }
    }

    #[cfg(unix)]
    #[test]
    fn anmeldung_von_anfang_bis_ende() {
        use std::os::unix::fs::PermissionsExt;
        let o = std::env::temp_dir().join(format!("ng-anmelden-{}", std::process::id()));
        std::fs::create_dir_all(&o).unwrap();
        let p = o.join("claude");
        std::fs::write(&p, "#!/bin/sh\necho 'visit:'\necho 'https://claude.ai/oauth/x'\nprintf 'Paste code here if prompted > '\nread c\n[ \"$c\" = gut ]\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        let k = ki(CLAUDE).unwrap();
        let warte = |f: &dyn Fn(&Value) -> bool| (0..100).any(|_| f(&anmelden_stand()) || { std::thread::sleep(Duration::from_millis(50)); false });
        anmelden_starten_mit(k, &p).unwrap();
        assert!(warte(&|s| s["browser"] == true && s["code"] == true && s["laeuft"] == true));
        assert_eq!(anmelden_adresse().as_deref(), Some("https://claude.ai/oauth/x"));
        anmelden_code(" gut\n").unwrap();
        assert!(warte(&|s| s["fertig"] == true && s["laeuft"] == false));
        assert!(anmelden_code("nochmal").is_err());
        // a wrong code ends it without success, giving up ends the program
        anmelden_starten_mit(k, &p).unwrap();
        anmelden_code("falsch").unwrap();
        assert!(warte(&|s| s["laeuft"] == false));
        assert_eq!(anmelden_stand()["fertig"], false);
        anmelden_starten_mit(k, &p).unwrap();
        anmelden_abbrechen();
        assert_eq!(anmelden_stand()["laeuft"], false);
        let _ = std::fs::remove_dir_all(o);
    }
}
