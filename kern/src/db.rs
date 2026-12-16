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
CREATE TABLE IF NOT EXISTS vektoren (hash TEXT PRIMARY KEY, modell TEXT NOT NULL, vek BLOB NOT NULL);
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
";

pub fn oeffnen(pfad: &Path) -> Result<Connection> {
    if let Some(o) = pfad.parent() {
        std::fs::create_dir_all(o)?;
    }
    let con = Connection::open(pfad)?;
    con.busy_timeout(std::time::Duration::from_secs(30))?;
    con.execute_batch(SCHEMA)?;
    Ok(con)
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
