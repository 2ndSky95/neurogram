//! The names of the MCP tools. Up to 0.6.6 they were German; now they are English, and
//! everything that still says the old names keeps working: a call is accepted under both,
//! and permissions, tool lists and our own instruction texts are carried over once.
use serde_json::{Map, Value};

pub struct Name {
    pub neu: &'static str,
    /// The earlier name; inside the program the tools are still called this.
    pub alt: &'static str,
    /// Arguments as (new, earlier).
    felder: &'static [(&'static str, &'static str)],
}

pub const NAMEN: [Name; 8] = [
    Name { neu: "recall", alt: "erinnern", felder: &[("query", "frage"), ("limit", "anzahl"), ("max_chars", "zeichen"), ("offset", "ab"), ("include_chats", "mit_chats")] },
    Name { neu: "read", alt: "lesen", felder: &[("number", "nr"), ("path", "pfad"), ("scope", "umfang")] },
    Name { neu: "remember", alt: "merken", felder: &[("title", "titel"), ("area", "bereich"), ("kind", "art"), ("importance", "wichtig"), ("core", "kern"), ("shared", "geteilt")] },
    Name { neu: "change", alt: "aendern", felder: &[("number", "nr"), ("title", "titel"), ("old_text", "alt"), ("new_text", "neu")] },
    Name { neu: "delete", alt: "loeschen", felder: &[("number", "nr"), ("title", "titel")] },
    Name { neu: "facts", alt: "bauteil", felder: &[] },
    Name { neu: "connections", alt: "verbindungen", felder: &[] },
    Name { neu: "reindex", alt: "neu_einlesen", felder: &[("full", "alles_neu")] },
];

/// Fixed values of `scope` and `kind`.
const WERTE: [(&str, &str, &str); 11] = [
    ("umfang", "section", "abschnitt"),
    ("umfang", "context", "umfeld"),
    ("umfang", "note", "notiz"),
    ("umfang", "outline", "gliederung"),
    ("art", "fact", "fakt"),
    ("art", "preference", "vorliebe"),
    ("art", "decision", "entscheidung"),
    ("art", "correction", "korrektur"),
    ("art", "procedure", "ablauf"),
    ("art", "experience", "erlebnis"),
    ("art", "task", "aufgabe"),
];

/// A call as the program knows it inside: tool, arguments and fixed values under their
/// earlier names, whichever of the two the assistant used.
pub fn nach_innen(name: &str, argumente: &Value) -> Option<(&'static str, Value)> {
    let n = NAMEN.iter().find(|n| n.neu == name || n.alt == name)?;
    let mut a = argumente.as_object().cloned().unwrap_or_default();
    for (neu, alt) in n.felder {
        if let Some(w) = a.remove(*neu) {
            a.insert((*alt).into(), w);
        }
    }
    for (feld, neu, alt) in WERTE {
        if a.get(feld).and_then(Value::as_str) == Some(neu) {
            a.insert(feld.into(), alt.into());
        }
    }
    Some((n.alt, Value::Object(a)))
}

/// Our own instruction text with the tools under their new names (they stand in backticks).
pub fn im_text(text: &str) -> String {
    NAMEN.iter().fold(text.to_string(), |t, n| t.replace(&format!("`{}`", n.alt), &format!("`{}`", n.neu)))
}

fn neuer_name(alt: &str) -> Option<&'static str> {
    NAMEN.iter().find(|n| n.alt == alt).map(|n| n.neu)
}

/// How assistants write "this tool of the server neurogram" in their permissions.
const FORMEN: [(&str, &str); 5] = [("mcp__neurogram__", ""), ("Mcp(neurogram:", ")"), ("mcp_neurogram_", ""), ("neurogram:", ""), ("neurogram_", "")];

/// The same rule for the new name, if this is a rule for one of our tools.
fn regel(s: &str) -> Option<String> {
    FORMEN.iter().find_map(|(vorn, hinten)| {
        let alt = s.strip_prefix(vorn)?.strip_suffix(hinten)?;
        Some(format!("{vorn}{}{hinten}", neuer_name(alt)?))
    })
}

/// Puts next to every permission rule for an earlier name the same rule for the new one, at
/// the same place in the order. The earlier rule stays, and nothing gets a rule it had not.
pub fn regeln_ergaenzen(v: &mut Value) {
    ergaenzen(v, &regel);
}

/// The same inside our own server entry, where the lists hold the bare names.
pub fn listen_ergaenzen(eintrag: &mut Value) {
    for (k, x) in eintrag.as_object_mut().into_iter().flatten() {
        if !matches!(k.as_str(), "command" | "args" | "env" | "cwd") {
            ergaenzen(x, &|s| neuer_name(s).map(str::to_string));
        }
    }
}

fn ergaenzen(v: &mut Value, neu: &dyn Fn(&str) -> Option<String>) {
    match v {
        Value::Array(l) => {
            let alle = l.clone();
            let mut aus = Vec::with_capacity(l.len());
            for mut x in std::mem::take(l) {
                let zweite = match &x {
                    Value::String(s) => neu(s).map(Value::String),
                    // {"action": "neurogram_erinnern", "effect": "allow"}
                    Value::Object(m) => m.get("action").and_then(Value::as_str).and_then(neu).map(|n| {
                        let mut m = m.clone();
                        m.insert("action".into(), n.into());
                        Value::Object(m)
                    }),
                    _ => None,
                };
                ergaenzen(&mut x, neu);
                aus.push(x);
                aus.extend(zweite.filter(|z| !alle.contains(z)));
            }
            *l = aus;
        }
        Value::Object(m) => {
            // the order can matter (the last matching rule wins): rebuilt, not appended
            let alle = std::mem::take(m);
            let mut aus = Map::new();
            for (k, x) in &alle {
                let mut w = x.clone();
                ergaenzen(&mut w, neu);
                aus.insert(k.clone(), w.clone());
                if let Some(n) = neu(k).filter(|n| !alle.contains_key(n)) {
                    aus.insert(n, w);
                }
            }
            *m = aus;
        }
        _ => {}
    }
}

/// Is this a permission rule for one of our tools, or for all of them?
fn unsere_regel(s: &str) -> bool {
    s == "mcp__neurogram"
        || FORMEN.iter().any(|(vorn, hinten)| s.strip_prefix(vorn).and_then(|r| r.strip_suffix(hinten)).is_some_and(|w| w == "*" || NAMEN.iter().any(|n| n.neu == w || n.alt == w)))
}

/// Before uninstalling: takes the permission rules for our tools out, wherever they stand, and
/// the lists that are empty without them. Everything else keeps its place. True = it is empty now.
pub fn rechte_entfernen(v: &mut Value) -> bool {
    match v {
        Value::Array(l) => {
            let vorher = l.len();
            l.retain_mut(|x| {
                let unser = match &*x {
                    Value::String(s) => unsere_regel(s),
                    Value::Object(m) => m.get("action").and_then(Value::as_str).is_some_and(unsere_regel),
                    _ => false,
                };
                !unser && !rechte_entfernen(x)
            });
            vorher > 0 && l.is_empty()
        }
        Value::Object(m) => {
            let vorher = m.len();
            m.retain(|k, x| !unsere_regel(k) && !rechte_entfernen(x));
            vorher > 0 && m.is_empty()
        }
        _ => false,
    }
}

/// Codex and Grok Build: the lists and per-tool tables inside [mcp_servers.neurogram].
/// `unser` says whether a line is the head of one of our tables.
pub fn toml_ergaenzen(text: &str, unser: impl Fn(&str) -> bool) -> String {
    let ende = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let glatt = |z: &str| z.chars().filter(|c| !matches!(c, '"' | '\'' | ' ' | '\t')).collect::<String>();
    let zeilen: Vec<&str> = text.lines().collect();
    let koepfe: Vec<String> = zeilen.iter().filter(|z| unser(z)).map(|z| glatt(z)).collect();
    let mut aus: Vec<String> = Vec::new();
    let mut i = 0;
    let mut in_unserer = false;
    while i < zeilen.len() {
        let z = zeilen[i];
        if z.trim_start().starts_with('[') {
            in_unserer = unser(z) && glatt(z).starts_with("[mcp_servers.neurogram]");
            // a table of its own for one tool: a second one for the new name behind it
            let werkzeug = NAMEN.iter().find(|n| unser(z) && glatt(z).starts_with(&format!("[mcp_servers.neurogram.tools.{}]", n.alt)));
            if let Some(n) = werkzeug {
                let bis = zeilen[i + 1..].iter().position(|z| z.trim_start().starts_with('[')).map_or(zeilen.len(), |p| i + 1 + p);
                aus.extend(zeilen[i..bis].iter().map(|z| z.to_string()));
                let kopf = format!("[mcp_servers.neurogram.tools.{}]", n.neu);
                if !koepfe.iter().any(|k| k.starts_with(&kopf)) {
                    if aus.last().is_some_and(|z| !z.trim().is_empty()) {
                        aus.push(String::new());
                    }
                    aus.push(kopf);
                    aus.extend(zeilen[i + 1..bis].iter().map(|z| z.to_string()));
                }
                i = bis;
                continue;
            }
        }
        let feld = z.split('=').next().unwrap_or("").trim();
        if in_unserer && matches!(feld, "enabled_tools" | "disabled_tools") {
            // the list may run over several lines
            let bis = zeilen[i..].iter().position(|z| z.split('#').next().unwrap_or("").contains(']')).map_or(i, |p| i + p);
            let mut block = zeilen[i..=bis].join("\n");
            for n in &NAMEN {
                for a in ['"', '\''] {
                    let (alt, neu) = (format!("{a}{}{a}", n.alt), format!("{a}{}{a}", n.neu));
                    if block.contains(&alt) && !block.contains(&format!("\"{}\"", n.neu)) && !block.contains(&format!("'{}'", n.neu)) {
                        block = block.replacen(&alt, &format!("{alt}, {neu}"), 1);
                    }
                }
            }
            aus.extend(block.lines().map(str::to_string));
            i = bis + 1;
            continue;
        }
        aus.push(z.to_string());
        // tools.erinnern.approval_mode = "approve"
        if in_unserer {
            for n in &NAMEN {
                if let Some(rest) = z.trim_start().strip_prefix(&format!("tools.{}.", n.alt)) {
                    let neu = format!("tools.{}.{rest}", n.neu);
                    let feld = neu.split('=').next().unwrap_or("").trim();
                    if !zeilen.iter().any(|z| z.split('=').next().unwrap_or("").trim() == feld) {
                        aus.push(neu);
                    }
                }
            }
        }
        i += 1;
    }
    let mut s = aus.join(ende);
    if text.ends_with('\n') {
        s.push_str(ende);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn beide_namen_meinen_dasselbe() {
        let alt = nach_innen("aendern", &json!({"nr": 5, "alt": "a", "neu": "b"})).unwrap();
        assert_eq!(nach_innen("change", &json!({"number": 5, "old_text": "a", "new_text": "b"})).unwrap(), alt);
        assert_eq!(alt, ("aendern", json!({"nr": 5, "alt": "a", "neu": "b"})));
        assert_eq!(nach_innen("read", &json!({"number": 5, "scope": "outline"})).unwrap(), ("lesen", json!({"nr": 5, "umfang": "gliederung"})));
        // a new name with old arguments, as after an update in the middle of a conversation
        assert_eq!(nach_innen("recall", &json!({"frage": "x", "limit": 3})).unwrap(), ("erinnern", json!({"frage": "x", "anzahl": 3})));
        assert_eq!(nach_innen("remember", &json!({"text": "fact", "kind": "fact"})).unwrap().1, json!({"text": "fact", "art": "fakt"}));
        assert_eq!(nach_innen("reindex", &Value::Null).unwrap(), ("neu_einlesen", json!({})));
        assert!(nach_innen("search", &json!({})).is_none());
    }

    #[test]
    fn erlaubnisse_und_verbote_gehen_mit() {
        let mut v = json!({"permissions": {"allow": ["Bash(ls)", "mcp__neurogram__erinnern", "mcp__neurogram__lesen", "mcp__neurogram__read", "mcp__anderer__lesen"], "deny": ["mcp__neurogram__loeschen"]}, "x": "mcp__neurogram__merken"});
        regeln_ergaenzen(&mut v);
        let soll = json!({"permissions": {"allow": ["Bash(ls)", "mcp__neurogram__erinnern", "mcp__neurogram__recall", "mcp__neurogram__lesen", "mcp__neurogram__read", "mcp__anderer__lesen"], "deny": ["mcp__neurogram__loeschen", "mcp__neurogram__delete"]}, "x": "mcp__neurogram__merken"});
        assert_eq!(v, soll);
        regeln_ergaenzen(&mut v);
        assert_eq!(v, soll, "a second time adds nothing");

        let mut v = json!({"allow": ["Mcp(neurogram:aendern)", "neurogram:merken", "Mcp(neurogram:*)"]});
        regeln_ergaenzen(&mut v);
        assert_eq!(v, json!({"allow": ["Mcp(neurogram:aendern)", "Mcp(neurogram:change)", "neurogram:merken", "neurogram:remember", "Mcp(neurogram:*)"]}));

        // the last matching rule wins: what was forbidden afterwards stays forbidden
        let mut v = json!({"permission": {"neurogram_loeschen": "allow", "neurogram_*": "deny"}, "permissions": [{"action": "neurogram_lesen", "effect": "allow"}, {"action": "*", "effect": "ask"}]});
        regeln_ergaenzen(&mut v);
        assert_eq!(v["permission"].as_object().unwrap().keys().collect::<Vec<_>>(), ["neurogram_loeschen", "neurogram_delete", "neurogram_*"]);
        assert_eq!(v["permissions"][1], json!({"action": "neurogram_read", "effect": "allow"}));
        assert_eq!(v["permissions"][2]["action"], "*");
    }

    #[test]
    fn listen_im_eigenen_eintrag() {
        let mut v = json!({"command": "ngr", "args": ["lesen"], "includeTools": ["erinnern"], "tools": ["*"], "trust": true});
        listen_ergaenzen(&mut v);
        assert_eq!(v, json!({"command": "ngr", "args": ["lesen"], "includeTools": ["erinnern", "recall"], "tools": ["*"], "trust": true}));
    }

    #[test]
    fn codex_listen_und_tabellen() {
        let unser = |z: &str| z.replace(['"', ' '], "").starts_with("[mcp_servers.neurogram");
        let vorher = "[mcp_servers.neurogram]\ncommand = \"ngr\"\nenabled_tools = [\n  \"erinnern\", # suchen\n  \"lesen\",\n]\ndisabled_tools = [\"loeschen\"]\ntools.merken.approval_mode = \"approve\"\n\n[mcp_servers.neurogram.tools.erinnern]\napproval_mode = \"approve\"\n\n[mcp_servers.anderer]\nenabled_tools = [\"lesen\"]\n";
        let nachher = "[mcp_servers.neurogram]\ncommand = \"ngr\"\nenabled_tools = [\n  \"erinnern\", \"recall\", # suchen\n  \"lesen\", \"read\",\n]\ndisabled_tools = [\"loeschen\", \"delete\"]\ntools.merken.approval_mode = \"approve\"\ntools.remember.approval_mode = \"approve\"\n\n[mcp_servers.neurogram.tools.erinnern]\napproval_mode = \"approve\"\n\n[mcp_servers.neurogram.tools.recall]\napproval_mode = \"approve\"\n\n[mcp_servers.anderer]\nenabled_tools = [\"lesen\"]\n";
        assert_eq!(toml_ergaenzen(vorher, unser), nachher);
        assert_eq!(toml_ergaenzen(nachher, unser), nachher);
        assert_eq!(toml_ergaenzen(&vorher.replace('\n', "\r\n"), unser), nachher.replace('\n', "\r\n"));
        let fremd = "a = [\"lesen\"]\n\n\n[x]\nb = 1";
        assert_eq!(toml_ergaenzen(fremd, unser), fremd);
    }
}
