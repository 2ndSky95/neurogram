//! What a program started by an assistant inherits from it, and must not hand on.
//!
//! Hooks and tools run inside the assistant's session and get its environment. The Claude desktop
//! app puts its own short-lived sign-in there. A service started from a hook would keep it for
//! days and give it to the `claude` it learns with: that one is refused ("401 Invalid
//! authentication credentials") although the user is signed in.
use std::process::Command;

/// What Codex sets for the programs it starts itself. Its sign-in is not among them.
const VON_CODEX: [&str; 6] = ["CODEX_THREAD_ID", "CODEX_CI", "CODEX_SANDBOX", "CODEX_SANDBOX_NETWORK_DISABLED", "CODEX_INTERNAL_ORIGINATOR_OVERRIDE", "CODEX_MANAGED_BY_NPM"];

/// Starts `c` as if from the user's own desktop: without what belongs to a running session.
pub fn ohne_sitzung(c: &mut Command) -> &mut Command {
    let alle: Vec<(String, String)> = std::env::vars_os().map(|(n, w)| (n.to_string_lossy().into_owned(), w.to_string_lossy().into_owned())).collect();
    for n in fremde(&alle) {
        c.env_remove(n);
    }
    for n in VON_CODEX {
        c.env_remove(n);
    }
    c
}

/// Set up by the user for every start of Claude Code, not by a session.
fn eigene(name: &str) -> bool {
    matches!(name, "CLAUDE_CONFIG_DIR" | "CLAUDE_CODE_GIT_BASH_PATH" | "CLAUDE_CODE_CERT_STORE")
        || ["CLAUDE_CODE_USE_", "CLAUDE_CODE_SKIP_", "CLAUDE_CODE_CLIENT_"].iter().any(|a| name.starts_with(a))
}

/// The names to leave out. Outside a session nothing is touched: what is set there is the user's.
fn fremde(alle: &[(String, String)]) -> Vec<&str> {
    // Windows does not tell upper and lower case apart in these names
    let wert = |n: &str| alle.iter().find(|(x, _)| x.eq_ignore_ascii_case(n)).map(|(_, w)| w.as_str());
    let app = wert("CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST").is_some() || wert("CLAUDE_CODE_ENTRYPOINT").is_some_and(|w| w.starts_with("claude-desktop"));
    if !app && wert("CLAUDECODE").is_none() && wert("CLAUDE_CODE_ENTRYPOINT").is_none() {
        return Vec::new();
    }
    alle.iter()
        .map(|(n, _)| n.as_str())
        .filter(|n| {
            let g = n.to_ascii_uppercase();
            match g.as_str() {
                // the user may have made a lasting one with `claude setup-token`; the app's own is not
                "CLAUDE_CODE_OAUTH_TOKEN" => app,
                "ANTHROPIC_API_KEY" | "ANTHROPIC_AUTH_TOKEN" | "ANTHROPIC_BASE_URL" | "ANTHROPIC_CUSTOM_HEADERS" | "ANTHROPIC_UNIX_SOCKET" => app,
                _ => g.starts_with("CLAUDE") && !eigene(&g),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn weg(namen: &[(&str, &str)]) -> Vec<String> {
        let alle: Vec<(String, String)> = namen.iter().map(|(n, w)| (n.to_string(), w.to_string())).collect();
        fremde(&alle).into_iter().map(str::to_string).collect()
    }

    #[test]
    fn anmeldung_der_app_wird_nicht_vererbt() {
        let app = [("Path", "x"), ("CLAUDECODE", "1"), ("CLAUDE_CODE_ENTRYPOINT", "claude-desktop"), ("CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST", "1"), ("CLAUDE_CODE_OAUTH_TOKEN", "t"),
            ("ANTHROPIC_BASE_URL", "https://api.anthropic.com"), ("Claude_Code_Session_Id", "s"), ("CLAUDE_CONFIG_DIR", "d"), ("CLAUDE_CODE_GIT_BASH_PATH", "b"), ("NEUROGRAM_HEIM", "h")];
        assert_eq!(weg(&app), ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "CLAUDE_CODE_PROVIDER_MANAGED_BY_HOST", "CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_BASE_URL", "Claude_Code_Session_Id"]);
    }

    #[test]
    fn eigene_einstellungen_bleiben() {
        // Claude Code in the terminal: the user's own token and address stay
        let terminal = [("CLAUDECODE", "1"), ("CLAUDE_CODE_ENTRYPOINT", "cli"), ("CLAUDE_CODE_OAUTH_TOKEN", "t"), ("ANTHROPIC_BASE_URL", "x"), ("ANTHROPIC_API_KEY", "k"), ("CLAUDE_CODE_USE_BEDROCK", "1")];
        assert_eq!(weg(&terminal), ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT"]);
        // no session at all: nothing is touched
        assert!(weg(&[("CLAUDE_CODE_OAUTH_TOKEN", "t"), ("CLAUDE_CODE_MAX_OUTPUT_TOKENS", "9"), ("ANTHROPIC_API_KEY", "k")]).is_empty());
    }
}
