//! SQLite schema: one file holds the whole memory (same layout as the earlier Python program,
//! so its vectors can be taken over).
use std::path::Path;

use anyhow::Result;
use rusqlite::Connection;

const SCHEMA: &str = "
PRAGMA journal_mode=WAL;
PRAGMA foreign_keys=ON;
CREATE TABLE IF NOT EXISTS meta (schluessel TEXT PRIMARY KEY, wert TEXT);
CREATE TABLE IF NOT EXISTS quellen (
  id INTEGER PRIMARY KEY,
  pfad TEXT UNIQUE NOT NULL,
  art TEXT NOT NULL,
  titel TEXT NOT NULL,
  hash TEXT NOT NULL,
  geaendert TEXT,
  importiert TEXT,
  mtime REAL
);
CREATE TABLE IF NOT EXISTS abschnitte (
  id INTEGER PRIMARY KEY,
  quelle_id INTEGER NOT NULL REFERENCES quellen(id) ON DELETE CASCADE,
  nr INTEGER NOT NULL,
  ueberschrift TEXT,
  text TEXT NOT NULL,
  hash TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS ix_abschnitte_quelle ON abschnitte(quelle_id);
CREATE INDEX IF NOT EXISTS ix_abschnitte_hash ON abschnitte(hash);
CREATE VIRTUAL TABLE IF NOT EXISTS abschnitte_fts USING fts5(
  titel, ueberschrift, text, tokenize='unicode61 remove_diacritics 2'
);
CREATE TABLE IF NOT EXISTS vektoren (hash TEXT NOT NULL, modell TEXT NOT NULL, vek BLOB NOT NULL, PRIMARY KEY (hash, modell));
CREATE TABLE IF NOT EXISTS dinge (
  id INTEGER PRIMARY KEY,
  name TEXT UNIQUE NOT NULL COLLATE NOCASE,
  typ TEXT NOT NULL,
  quelle_id INTEGER REFERENCES quellen(id) ON DELETE SET NULL
);
CREATE TABLE IF NOT EXISTS aliase (
  alias TEXT NOT NULL COLLATE NOCASE,
  ding_id INTEGER NOT NULL REFERENCES dinge(id) ON DELETE CASCADE,
  PRIMARY KEY (alias, ding_id)
);
CREATE TABLE IF NOT EXISTS verbindungen (
  id INTEGER PRIMARY KEY,
  von INTEGER NOT NULL REFERENCES dinge(id) ON DELETE CASCADE,
  nach INTEGER NOT NULL REFERENCES dinge(id) ON DELETE CASCADE,
  art TEXT NOT NULL,
  gueltig_ab TEXT,
  gueltig_bis TEXT,
  quelle_id INTEGER REFERENCES quellen(id) ON DELETE CASCADE
);
CREATE INDEX IF NOT EXISTS ix_verb_von ON verbindungen(von);
CREATE INDEX IF NOT EXISTS ix_verb_nach ON verbindungen(nach);
CREATE TABLE IF NOT EXISTS bauteile (
  id INTEGER PRIMARY KEY,
  ding_id INTEGER NOT NULL REFERENCES dinge(id) ON DELETE CASCADE,
  eigenschaft TEXT NOT NULL,
  wert TEXT NOT NULL,
  abschnitt_id INTEGER REFERENCES abschnitte(id) ON DELETE CASCADE,
  gueltig_ab TEXT,
  gueltig_bis TEXT
);
CREATE INDEX IF NOT EXISTS ix_bauteile_ding ON bauteile(ding_id);
CREATE INDEX IF NOT EXISTS ix_bauteile_wert ON bauteile(wert);
CREATE INDEX IF NOT EXISTS ix_bauteile_abschnitt ON bauteile(abschnitt_id);
CREATE INDEX IF NOT EXISTS ix_verb_quelle ON verbindungen(quelle_id);
CREATE INDEX IF NOT EXISTS ix_dinge_quelle ON dinge(quelle_id);
-- How often a document was handed to Claude (keyed by path: ids change on re-import).
CREATE TABLE IF NOT EXISTS nutzung (pfad TEXT PRIMARY KEY, zaehler INTEGER NOT NULL DEFAULT 0, zuletzt TEXT);
-- Every change Neurogram made by itself (merken, learning, cards), so it can be taken back.
CREATE TABLE IF NOT EXISTS gelernt (
  id INTEGER PRIMARY KEY, zeit TEXT NOT NULL, art TEXT NOT NULL, pfad TEXT NOT NULL, titel TEXT NOT NULL,
  vorher TEXT, nachher TEXT, herkunft TEXT, zurueck INTEGER NOT NULL DEFAULT 0
);
-- Core: short facts given to Claude at the start of every session.
CREATE TABLE IF NOT EXISTS kern (id INTEGER PRIMARY KEY, text TEXT NOT NULL, nr INTEGER NOT NULL DEFAULT 0, angelegt TEXT);
-- Overview cards per area; fingerprint tells whether the area changed since.
CREATE TABLE IF NOT EXISTS karten (bereich TEXT PRIMARY KEY, fingerabdruck TEXT, stand TEXT);
-- Conversations already handed to the learning helper.
CREATE TABLE IF NOT EXISTS ausgewertet (pfad TEXT PRIMARY KEY, zeit TEXT);
-- Every run of the writer (learning from a conversation, overview card) with what it used, also
-- the ones that failed. ein = all input tokens, cache = the part of them read from the cache.
-- gemessen: 1 = reported by the writer, 0 = estimated from the length of the text.
CREATE TABLE IF NOT EXISTS schreiber_laeufe (
  id INTEGER PRIMARY KEY, zeit TEXT NOT NULL, art TEXT NOT NULL, titel TEXT NOT NULL, wer TEXT NOT NULL, modell TEXT NOT NULL,
  ein INTEGER NOT NULL, cache INTEGER NOT NULL DEFAULT 0, aus INTEGER NOT NULL, gemessen INTEGER NOT NULL,
  eintraege INTEGER NOT NULL DEFAULT 0, fehler TEXT
);
-- What went to the assistant, per day and way (einblenden, werkzeug, lesen, kern): requests,
-- hits, characters handed over, and the characters of the whole notes those hits come from.
CREATE TABLE IF NOT EXISTS verbrauch (
  tag TEXT NOT NULL, art TEXT NOT NULL, anfragen INTEGER NOT NULL DEFAULT 0, treffer INTEGER NOT NULL DEFAULT 0,
  zeichen INTEGER NOT NULL DEFAULT 0, ganz INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (tag, art)
);
-- Conversations already looked through for remembered sentences (again when they grew).
CREATE TABLE IF NOT EXISTS gesichtet (pfad TEXT PRIMARY KEY, hash TEXT, zeit TEXT);
-- What kind of memory an own note is, how important, and how it came about:
-- wie = 'woertlich' (read from the source word for word) or 'gefolgert' (written by a model).
-- kern: 1 = pinned into the core by the user, -1 = kept out of it, 0 = decided by kind and weight.
CREATE TABLE IF NOT EXISTS merksaetze (
  id INTEGER PRIMARY KEY, pfad TEXT NOT NULL UNIQUE, sorte TEXT NOT NULL, gewicht INTEGER NOT NULL DEFAULT 2,
  wie TEXT NOT NULL, quelle TEXT, text TEXT NOT NULL, norm TEXT NOT NULL, zeit TEXT NOT NULL, kern INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS ix_merksaetze_norm ON merksaetze(norm);
";

/// Paths of documents Neurogram keeps itself (not backed by a file).
pub const EIGEN: &str = "neurogram/";

pub fn oeffnen(pfad: &Path) -> Result<Connection> {
    if let Some(o) = pfad.parent() {
        std::fs::create_dir_all(o)?;
    }
    let con = Connection::open(pfad)?;
    con.busy_timeout(std::time::Duration::from_secs(30))?;
    con.execute_batch(SCHEMA)?;
    umbauen(&con)?;
    Ok(con)
}

/// Upgrades databases written by 0.1: full document text, vectors of several models side by side.
fn umbauen(con: &Connection) -> Result<()> {
    let spalten = |t: &str| -> Result<Vec<(String, i64)>> {
        let mut st = con.prepare(&format!("PRAGMA table_info({t})"))?;
        let v = st.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, i64>(5)?)))?.collect::<rusqlite::Result<_>>()?;
        Ok(v)
    };
    if !spalten("quellen")?.iter().any(|(n, _)| n == "inhalt") {
        con.execute_batch("ALTER TABLE quellen ADD COLUMN inhalt TEXT")?;
    }
    // 0.4: one index card per note (hash of its text, the vector sits with the others)
    if !spalten("quellen")?.iter().any(|(n, _)| n == "karte") {
        con.execute_batch("ALTER TABLE quellen ADD COLUMN karte TEXT")?;
    }
    if spalten("vektoren")?.iter().filter(|(_, pk)| *pk > 0).count() == 1 {
        con.execute_batch(
            "BEGIN;
             CREATE TABLE vektoren_neu (hash TEXT NOT NULL, modell TEXT NOT NULL, vek BLOB NOT NULL, PRIMARY KEY (hash, modell));
             INSERT OR IGNORE INTO vektoren_neu SELECT hash, modell, vek FROM vektoren;
             DROP TABLE vektoren;
             ALTER TABLE vektoren_neu RENAME TO vektoren;
             COMMIT;",
        )?;
    }
    // 0.2.1: paths in links were blacked out as if they were keys; read those files once more
    let schon: bool = con
        .query_row("SELECT 1 FROM meta WHERE schluessel='pfade_ungeschwaerzt'", [], |_| Ok(true))
        .unwrap_or(false);
    if !schon {
        con.execute_batch(
            "UPDATE quellen SET mtime=-1 WHERE inhalt LIKE '%[entfernt]%';
             INSERT OR REPLACE INTO meta(schluessel, wert) VALUES ('pfade_ungeschwaerzt', '1');",
        )?;
    }
    Ok(())
}

/// Takes over vectors from another database with the same layout (e.g. the earlier Python
/// program). Vectors are keyed by text hash, so matching chunks need no new computation.
pub fn vektoren_uebernehmen(con: &Connection, andere: &Path, modell: &str) -> Result<usize> {
    con.execute("ATTACH DATABASE ?1 AS alt", [andere.to_string_lossy()])?;
    let n = con.execute(
        "INSERT OR IGNORE INTO vektoren(hash, modell, vek) SELECT hash, modell, vek FROM alt.vektoren WHERE modell=?1",
        [modell],
    );
    con.execute("DETACH DATABASE alt", [])?;
    Ok(n?)
}
