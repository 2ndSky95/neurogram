//! The commands of `ngr`. Up to 0.6.6 they were German; now they are English, and the German
//! ones stay valid for good: scripts, services, Docker files and the hooks and tool entries in
//! the assistants' settings use them. Inside the program the commands keep their German names.

/// (new, earlier). Only the command itself, the first word.
const BEFEHLE: &[(&str, &str)] = &[
    ("service", "dienst"),
    ("inject", "einblenden"),
    ("core", "kern"),
    ("mcp", "werkzeuge"),
    ("index", "einlesen"),
    ("search", "suche"),
    ("stop", "beenden"),
    ("set", "einstellen"),
    ("import-vectors", "uebernehmen"),
    ("model", "modell"),
    ("learning-model", "lernmodell"),
    ("catalog", "katalog"),
    ("access", "zugang"),
    ("health", "gesund"),
    ("connect", "verbinden"),
    ("disconnect", "trennen"),
    ("cleanup", "aufraeumen"),
];

const SCHALTER: &[(&str, &str)] = &[
    ("--full", "--neu"),
    ("--cpu", "--prozessor"),
    ("--download", "--holen"),
    ("--address", "--adresse"),
    ("--data", "--daten"),
    ("--note", "--hinweis"),
    ("--knowledge", "--wissen"),
    ("--all-accounts", "--alle-konten"),
];

const EINSTELLUNGEN: &[(&str, &str)] = &[
    ("notes", "notizen"),
    ("models", "modelle"),
    ("database", "datenbank"),
    ("history", "verlaeufe"),
    ("codex_history", "verlaeufe_codex"),
    ("gpu", "grafikkarte"),
    ("inject_from", "einblenden_ab"),
    ("power", "leistung"),
];

/// What an access may do: (shown and typed, stored and sent). Existing access lists and older
/// programs know only the second form, so that one stays in the file and in the answers.
pub const ROLLEN: [(&str, &str); 3] = [("read", "lesen"), ("write", "schreiben"), ("manage", "verwalten")];

fn alt<'a>(liste: &[(&str, &'static str)], wort: &'a str) -> &'a str {
    liste.iter().find(|(neu, _)| *neu == wort).map_or(wort, |(_, alt)| alt)
}

/// The stored form of a role, given either way.
pub fn rolle_innen(rolle: &str) -> &str {
    alt(&ROLLEN, rolle)
}

/// The role as it is shown.
pub fn rolle_aussen(rolle: &str) -> &str {
    ROLLEN.iter().find(|(_, innen)| *innen == rolle).map_or(rolle, |(aussen, _)| aussen)
}

/// The command line as the program knows it inside, whichever names were typed.
pub fn nach_innen(a: Vec<String>) -> Vec<String> {
    let Some(befehl) = a.first().map(|b| alt(BEFEHLE, b).to_string()) else { return a };
    let mut aus = vec![befehl.clone()];
    for (i, wort) in a.iter().enumerate().skip(1) {
        // the value behind a switch (a name, a folder) is never translated
        let wert = a[i - 1].starts_with("--") && matches!(alt(SCHALTER, &a[i - 1]), "--adresse" | "--daten" | "--name" | "--port");
        aus.push(match (befehl.as_str(), i) {
            ("suche", _) => wort.clone(), // the question, word for word
            _ if wert => wort.clone(),
            ("zugang", 1) => alt(&[("add", "neu"), ("list", "liste"), ("remove", "weg")], wort).into(),
            ("zugang", 2) if !matches!(a[1].as_str(), "list" | "liste") => wort.clone(), // a name, even if it reads like a switch
            ("zugang", 3) => rolle_innen(wort).into(),
            ("claude", 1) => alt(&[("on", "ein"), ("off", "aus")], wort).into(),
            ("einstellen", _) => match wort.split_once('=') {
                Some((k, w)) => {
                    let k = alt(EINSTELLUNGEN, k);
                    let w = if k == "notizen" { alt(&[("off", "aus")], w) } else if k == "leistung" { alt(&[("quiet", "leise"), ("brief", "kurz"), ("full", "voll")], w) } else { alt(&[("yes", "ja"), ("on", "an"), ("no", "nein"), ("off", "nein")], w) };
                    format!("{k}={w}")
                }
                None => wort.clone(),
            },
            _ => alt(SCHALTER, wort).into(),
        });
    }
    aus
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(z: &str) -> String {
        nach_innen(z.split(' ').map(str::to_string).collect()).join(" ")
    }

    #[test]
    fn neue_und_alte_befehle() {
        for (neu, alt) in [
            ("access add laptop write", "zugang neu laptop schreiben"),
            ("access add read read", "zugang neu read lesen"),
            ("access add list manage", "zugang neu list verwalten"),
            ("access remove laptop", "zugang weg laptop"),
            ("access list", "zugang liste"),
            ("access list --data /srv/a", "zugang liste --daten /srv/a"),
            ("index --full", "einlesen --neu"),
            ("model bge-m3 --cpu --download", "modell bge-m3 --prozessor --holen"),
            ("learning-model qwen3.5-4b --download talk.txt", "lernmodell qwen3.5-4b --holen talk.txt"),
            ("server --address 0.0.0.0 --name Home --data /srv/a", "server --adresse 0.0.0.0 --name Home --daten /srv/a"),
            ("server --name --full", "server --name --full"),
            ("connect codex --hooks --note", "verbinden codex --hooks --hinweis"),
            ("connect claude", "verbinden claude"),
            ("claude off", "claude aus"),
            ("set notes=off gpu=yes history=off", "einstellen notizen=aus grafikkarte=ja verlaeufe=nein"),
            ("set power=quiet", "einstellen leistung=leise"),
            ("set power=full", "einstellen leistung=voll"),
            ("set notes=D:\\a=b", "einstellen notizen=D:\\a=b"),
            ("search full index --full", "suche full index --full"),
            ("status", "status"),
        ] {
            assert_eq!(n(neu), alt, "{neu}");
            assert_eq!(n(alt), alt, "the earlier command stays as it is");
        }
        for (neu, alt) in BEFEHLE {
            assert_eq!(n(neu), *alt);
            assert!(!BEFEHLE.iter().any(|(_, a)| a == neu), "{neu} already means something else");
        }
        assert!(nach_innen(vec![]).is_empty());
    }

    #[test]
    fn rollen_in_beiden_formen() {
        for (aussen, innen) in ROLLEN {
            assert_eq!((rolle_innen(aussen), rolle_innen(innen)), (innen, innen));
            assert_eq!((rolle_aussen(innen), rolle_aussen(aussen)), (aussen, aussen));
        }
        assert_eq!(rolle_innen("boss"), "boss");
    }
}
