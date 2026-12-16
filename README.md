# Neurogram

Lokales Langzeitgedächtnis für [Claude Code](https://claude.com/claude-code).
Neurogram liest deine Notizen und deine alten Claude-Code-Gespräche, baut daraus eine Suchdatenbank und blendet zu jeder Frage automatisch die passenden Stellen ein. Claude muss nicht mehr ganze Notizen lesen. Das spart Zeit und Token.

Alles läuft auf deinem PC. Es wird nichts hochgeladen, und es gibt kein Konto und keine Cloud.

> **Frühe Version.** In etwa 8 Stunden schnell gebaut, wird weiter verbessert. Die Idee anschauen und ausprobieren ist ausdrücklich erwünscht.

## Was es macht

1. **Einlesen:** Es liest Markdown-Dateien aus einem Ordner deiner Wahl (z. B. ein Obsidian-Tresor) und die Verläufe aus `~/.claude/projects`. Die Texte werden in Abschnitte zerlegt. Passwörter, Schlüssel und Token werden dabei herausgefiltert.
2. **Verstehen:** Ein Suchmodell (bge-m3) rechnet jeden Abschnitt in einen Vektor um. Dazu kommt eine Volltextsuche (SQLite FTS5).
3. **Finden:** Zu jeder Frage werden beide Suchen kombiniert. Ein zweites Modell (bge-reranker-v2-m3) sortiert die besten Treffer nach.
4. **Einblenden:** Ein Hook schickt Claude zu jeder Nachricht die besten 3 Ausschnitte mit, etwa 400 Token statt ganzer Notizen.

Ein Hintergrund-Dienst hält Modelle und Datenbank im Speicher. Eine Antwort dauert deshalb etwa 1 Sekunde. Änderungen an Notizen werden jede Minute nachgeladen.

## Installation (Windows)

1. `Neurogram_x.y.z_x64-setup.exe` aus den [Releases](../../releases) laden und starten.
2. Wählen: **Nur für mich** (ohne Admin) oder **Für alle Benutzer**.
3. Beim ersten Start zeigt Neurogram eine Liste mit allem, was eingerichtet wird, mit Ort und Größe. Jeden Punkt kannst du einzeln an- oder abwählen:

| Teil | Ort |
|---|---|
| Programm | `%LOCALAPPDATA%\Programs\Neurogram` oder `Program Files` |
| Suchmodelle (ca. 2,3 GB, für alle Benutzer gemeinsam) | `%PROGRAMDATA%\Neurogram\modelle` |
| Notizen-Ordner (wird nur gelesen) | frei wählbar oder keiner |
| Datenbank (pro Benutzer) | `%LOCALAPPDATA%\Neurogram\neurogram.db` |
| Anbindung an Claude Code (Hook + MCP-Werkzeuge) | `~/.claude/settings.json`, `claude mcp` |
| Autostart im Infobereich | Windows-Anmeldung |

Die Suchmodelle werden beim Einrichten aus den Releases geladen.

**Deinstallieren** entfernt den Hook, die Werkzeuge und den Autostart wieder. Deine Datenbank bleibt erhalten.

## Grafikkarte oder Prozessor

| | Antwortzeit | Prüffragen richtig |
|---|---|---|
| Grafikkarte (DirectML: NVIDIA, AMD, Intel) | ca. 1 s | 20 / 20 |
| nur Prozessor (int8-Modelle) | ca. 5 s | 19 / 20 |

Mit Grafikkarte belegt Neurogram etwa 2,2 GB Grafikspeicher.

## Werkzeuge in Claude Code

| Werkzeug | Zweck |
|---|---|
| `erinnern` | Suche über Notizen und Gespräche |
| `bauteil` | Feste Angaben zu einem Ding (IP, Container-Nummer, Stichwörter) |
| `verbindungen` | Was mit einem Ding verbunden ist |
| `neu_einlesen` | Sofort neu einlesen |

## Befehlszeile

```
ngr status                 Zustand des Dienstes
ngr suche "frage"          Suche testen
ngr einlesen [--neu]       Einlesen anstoßen
ngr einstellen notizen=D:\Notizen
ngr claude ein|aus         Hook und Werkzeuge an- oder abmelden
```

## Sicherheit

- Der Dienst lauscht nur auf `127.0.0.1`. Jede Anfrage braucht einen Zufallsschlüssel, der nur in deinem Benutzerordner liegt. Andere Benutzer am selben PC kommen nicht an dein Wissen.
- Notizen werden nur gelesen, nie verändert.

## Selbst bauen

Voraussetzungen: Rust, Visual Studio Build Tools (C++) und `cargo install tauri-cli`.

```
cargo build --release              # ngr.exe
cd app && cargo tauri build        # Installer
```

Die Modelle erzeugt `werkzeug/onnx_export.py` (Python mit torch und sentence-transformers) aus den Originalen von Hugging Face.

Aufbau:
- `kern/`: Einlesen, Suche, Dienst, Hook, MCP (`ngr.exe`)
- `app/`: Fenster und Installer (Tauri)

## Lizenz

MIT. Die Suchmodelle stammen von BAAI: [bge-m3](https://huggingface.co/BAAI/bge-m3) (MIT) und [bge-reranker-v2-m3](https://huggingface.co/BAAI/bge-reranker-v2-m3) (Apache 2.0).
