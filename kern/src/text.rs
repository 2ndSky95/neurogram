//! Text helpers for snippets. Lengths count characters (like Python), not bytes.
use std::sync::LazyLock;

use regex::Regex;

pub fn laenge(s: &str) -> usize {
    s.chars().count()
}

pub fn anfang(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Python `s.rsplit(" ", 1)[0]`.
fn bis_letztes_leer(s: &str) -> String {
    match s.rfind(' ') {
        Some(i) => s[..i].to_string(),
        None => s.to_string(),
    }
}

/// Split after one of `zeichen` followed by whitespace (Python `(?<=[...])\s+`).
pub fn saetze(text: &str, zeichen: &str) -> Vec<String> {
    let mut aus = Vec::new();
    let mut akt = String::new();
    let mut vorher: Option<char> = None;
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        if c.is_whitespace() && vorher.is_some_and(|v| zeichen.contains(v)) {
            while it.peek().is_some_and(|n| n.is_whitespace()) {
                it.next();
            }
            aus.push(std::mem::take(&mut akt));
            vorher = None;
            continue;
        }
        akt.push(c);
        vorher = Some(c);
    }
    aus.push(akt);
    aus
}

/// Split a chunk into small pieces (lines, then sentences) of at most ~groesse chars.
/// Table rows stay single pieces: one row = one fact.
pub fn stuecke(text: &str, groesse: usize) -> Vec<String> {
    let mut einheiten: Vec<String> = Vec::new();
    for zeile in text.split('\n') {
        if laenge(zeile) <= groesse {
            einheiten.push(zeile.to_string());
            continue;
        }
        for satz in saetze(zeile, ".!?;)") {
            let mut z: Vec<char> = satz.chars().collect();
            while z.len() > groesse {
                einheiten.push(z[..groesse].iter().collect());
                z = z[groesse..].to_vec();
            }
            einheiten.push(z.into_iter().collect());
        }
    }
    let mut st: Vec<String> = Vec::new();
    let mut akt = String::new();
    for e in einheiten {
        let tab = e.trim_start().starts_with('|');
        if !akt.is_empty() && (tab || akt.trim_start().starts_with('|') || laenge(&akt) + laenge(&e) + 1 > groesse) {
            st.push(std::mem::take(&mut akt));
        }
        akt = if akt.is_empty() { e } else { format!("{akt}\n{e}") };
    }
    if !akt.trim().is_empty() {
        st.push(akt);
    }
    let st: Vec<String> = st.into_iter().filter(|s| !s.trim().is_empty()).collect();
    if st.is_empty() { vec![anfang(text, groesse)] } else { st }
}

/// Snippet around the best piece: add neighbours (after first, then before) while they fit.
pub fn um_stueck(st: &[String], i: usize, max_z: usize) -> String {
    let (mut von, mut bis, mut l) = (i, i, laenge(&st[i]));
    loop {
        let mut gewachsen = false;
        if bis + 1 < st.len() && l + laenge(&st[bis + 1]) + 1 <= max_z {
            bis += 1;
            l += laenge(&st[bis]) + 1;
            gewachsen = true;
        }
        if von > 0 && l + laenge(&st[von - 1]) + 1 <= max_z {
            von -= 1;
            l += laenge(&st[von]) + 1;
            gewachsen = true;
        }
        if !gewachsen {
            break;
        }
    }
    let mut text = st[von..=bis].join("\n");
    if laenge(&text) > max_z {
        text = bis_letztes_leer(&anfang(&text, max_z));
    }
    format!("{}{}{}", if von > 0 { "… " } else { "" }, text, if bis < st.len() - 1 { " …" } else { "" })
}

static WORT3: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\wäöüÄÖÜß]{3,}").unwrap());

/// Cut the part of a long chunk that best matches the question words.
pub fn ausschnitt(text: &str, frage: &str, max_z: usize) -> String {
    if laenge(text) <= max_z {
        return text.to_string();
    }
    let staemme: Vec<String> = {
        let mut v: Vec<String> = WORT3
            .find_iter(frage)
            .map(|m| {
                let w = m.as_str().to_lowercase();
                let n = laenge(&w);
                anfang(&w, 4.max(n.saturating_sub(2)))
            })
            .collect();
        v.sort();
        v.dedup();
        v
    };
    let zeilen = text.matches('\n').count() >= 3;
    let teile: Vec<String> = if zeilen { text.split('\n').map(String::from).collect() } else { saetze(text, ".!?;") };
    let trenn = if zeilen { "\n" } else { " " };
    let (mut best, mut bi) = (-1i64, 0usize);
    for (i, t) in teile.iter().enumerate() {
        let tl = t.to_lowercase();
        let s = staemme.iter().filter(|w| tl.contains(w.as_str())).count() as i64;
        if s > best {
            best = s;
            bi = i;
        }
    }
    let start = bi.saturating_sub(1);
    let mut aus = teile[start..].join(trenn);
    if laenge(&aus) > max_z {
        aus = bis_letztes_leer(&anfang(&aus, max_z)) + " …";
    }
    format!("{}{}", if start > 0 { "… " } else { "" }, aus)
}

static BALLAST: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
    vec![
        (Regex::new(r"\[stated\]\s*").unwrap(), ""),
        (Regex::new(r"\*\*").unwrap(), ""),
        (Regex::new(r"[ \t]{2,}").unwrap(), " "),
        (Regex::new(r"\|\s*-{3,}[\s|:-]*\|").unwrap(), ""),
    ]
});

/// Drop markup that costs tokens but carries no meaning.
pub fn sauber(text: &str) -> String {
    let mut t = text.to_string();
    for (m, e) in BALLAST.iter() {
        t = m.replace_all(&t, *e).into_owned();
    }
    t.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saetze_wie_python() {
        assert_eq!(saetze("a. b  c! d", ".!?;)"), vec!["a.", "b  c!", "d"]);
    }
    #[test]
    fn tabellenzeilen_einzeln() {
        let s = stuecke("Kopf\n| a | b |\n| c | d |\nEnde", 350);
        assert_eq!(s, vec!["Kopf", "| a | b |", "| c | d |", "Ende"]);
    }
}
