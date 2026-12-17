<p align="center">
  <img src="app/icons/quelle/icon-1024.png" width="120" alt="Neurogram Logo">
</p>

<h1 align="center">Neurogram</h1>

<p align="center">
  <b>Lokales Langzeitgedächtnis für Claude Code</b><br>
  Durchsucht Notizen und alte Gespräche nach Bedeutung und gibt Claude genau die passenden Stellen mit.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.2.0-6f42c1" alt="Version 0.2.0">
  <img src="https://img.shields.io/badge/plattform-Windows%2010%20%7C%2011-0078d4" alt="Windows">
  <img src="https://img.shields.io/badge/lizenz-MIT-2ea44f" alt="MIT">
  <img src="https://img.shields.io/badge/läuft-100%25%20lokal-1f883d" alt="Lokal">
</p>

---

## Überblick

Neurogram verbindet [Claude Code](https://claude.com/claude-code) mit dem vorhandenen Wissen auf dem eigenen Rechner: Markdown-Notizen (z. B. ein Obsidian-Tresor), Claude-Code-Verläufe und claude.ai-Exporte. Zu jeder Nachricht werden automatisch die passenden Abschnitte eingeblendet, statt ganze Dateien zu lesen. Das spart Token und Zeit und macht auch ältere Gespräche wieder auffindbar.

Alle Daten bleiben auf dem Rechner. Es gibt kein Konto, keinen Server und keine zusätzlichen API-Kosten.

## Funktionen

- **Automatisches Einblenden:** Ein Claude-Code-Hook ergänzt jede Nachricht um die relevanten Stellen (typisch 400–750 Token).
- **Hybride Suche:** Bedeutungssuche (bge-m3), Wortsuche (SQLite FTS5) und Nachsortieren (bge-reranker) kombiniert.
- **MCP-Werkzeuge:** `erinnern`, `bauteil`, `verbindungen` und `neu_einlesen` für gezielte Abfragen durch Claude.
- **Vorhandenes Wissen nutzen:** Markdown-Ordner, `[[Wikilinks]]`, Claude-Code-Verläufe und claude.ai-Exporte werden direkt eingelesen. Die Quelldateien werden nie verändert.
- **Laufender Abgleich:** Neue und geänderte Dateien werden innerhalb einer Minute übernommen.
- **Schutz sensibler Daten:** Passwörter, Schlüssel und Token werden beim Einlesen entfernt.
- **Kern und Lernen:** Ein kleiner, fester Kern wird bei jedem Chat-Start mitgegeben. Optional werden Fakten aus Gesprächen gesammelt und zu Übersichtskarten verdichtet (mit Claude Haiku oder einem lokalen Modell über Ollama/LM Studio).
- **Grafik und Live-Hintergrund:** Das Gedächtnis als Netz aus Neuronen, im eigenen Fenster oder als Desktop-Hintergrund über mehrere Monitore.
- **Mehrbenutzerfähig:** Jeder Windows-Benutzer hat ein eigenes Gedächtnis.

## Oberfläche

| Fenster | Beschreibung |
|---|---|
| **Einstellungen** | Einrichtungs-Assistent und alle Optionen: Notiz-Ordner, Suchmodell, Umfang des Einblendens, Kern, Lernen, Übersichtskarten. |
| **Reader** | Notizen und Gespräche lesen, durchsuchen und Links folgen. |
| **Grafik** | Netzansicht aller Dateien und Verbindungen. Bereiche bilden eigene Gruppen, lose Dateien werden über inhaltliche Ähnlichkeit verbunden. Lesen, Hinzufügen und Löschen werden als Aktivität sichtbar. |
| **Live-Hintergrund** | Die Netzansicht als Desktop-Hintergrund, transparent oder mit eigenem Bild, auf einem oder allen Monitoren. Zeigt aus Datenschutzgründen keine Namen. |

## Systemvoraussetzungen

| | Minimum | Empfohlen |
|---|---|---|
| Betriebssystem | Windows 10 (64 Bit) | Windows 11 |
| Arbeitsspeicher | 8 GB | 16 GB |
| Grafikkarte | nicht erforderlich | DirectML-fähig (NVIDIA, AMD, Intel), 4 GB |
| Speicherplatz | ca. 3 GB (inkl. Suchmodelle) + Datenbank | SSD |
| Software | Claude Code | – |

Ohne Grafikkarte läuft die Suche auf dem Prozessor (ca. 5 s statt unter 1 s pro Anfrage).

## Installation

1. Den aktuellen Installer `Neurogram-Installer-x.y.z.exe` unter [Releases](../../releases) herunterladen.
2. Installer ausführen. Neurogram wird nach `C:\Program Files\Neurogram` installiert.
3. Beim ersten Start führt der Assistent durch die Einrichtung und zeigt vorab alle Bestandteile mit Ort und Größe an:

| Bestandteil | Speicherort |
|---|---|
| Programm | `C:\Program Files\Neurogram` |
| Suchmodelle (ca. 2,3 GB, gemeinsam für alle Benutzer) | `%PROGRAMDATA%\Neurogram\modelle` |
| Datenbank (pro Benutzer) | `%LOCALAPPDATA%\Neurogram\neurogram.db` |
| Claude-Code-Anbindung (Hook, MCP) | `~/.claude/settings.json`, `claude mcp` |
| Autostart | Windows-Anmeldung, Symbol im Infobereich |

**Deinstallation:** über *Windows-Einstellungen → Apps*. Hook, MCP-Werkzeuge und Autostart werden entfernt, die Datenbank bleibt erhalten.

## Verwendung

Nach der Einrichtung arbeitet Neurogram im Hintergrund. In Claude Code ist nichts weiter zu tun.

**Befehlszeile:**

```
ngr status                         Zustand des Dienstes anzeigen
ngr suche "frage"                  Suche testen
ngr einlesen [--neu]               Einlesen anstoßen (--neu: komplett neu)
ngr einstellen notizen=D:\Notizen  Einstellung ändern
ngr claude ein|aus                 Claude-Code-Anbindung an- oder abmelden
ngr beenden                        Dienst und Fenster beenden
```

## Leistung

Gemessen auf Windows 11 mit RTX 2080 Ti, Datenbestand: 156 Notizen und 1.833 Gespräche (ca. 95.600 Abschnitte, Datenbank ca. 720 MB).

| Kennzahl | Wert |
|---|---|
| Antwortzeit pro Anfrage (Grafikkarte) | 0,74–1,19 s, meist 0,85 s |
| Antwortzeit pro Anfrage (nur Prozessor) | ca. 5,3 s |
| Treffergenauigkeit, 20 Praxisfragen mit exakter Antwort | 20 / 20 |
| Treffergenauigkeit ohne Suchmodell (nur Wortsuche) | 11 / 20 |
| Einblenden nur bei Bedarf: passende / unpassende Nachrichten | 14 / 15 eingeblendet, 0 / 6 eingeblendet |
| Erstes Einlesen inkl. aller Vektoren | ca. 19 min, einmalig |
| Abgleich ohne Änderungen | unter 1 s |
| Grafikspeicher | ca. 2,2 GB |

**Vergleich mit dem Lesen ganzer Notizen:**

| | Notizen lesen lassen | Neurogram |
|---|---|---|
| Token pro Anfrage | ca. 7.000–45.000 | ca. 400–750 |
| Wartezeit | ca. 17–19 s | unter 1 s |
| Ältere Gespräche | praktisch nicht erreichbar | vollständig durchsuchbar |

## Einordnung

Neurogram greift bewährte Ansätze bekannter KI-Gedächtnis-Projekte auf und setzt sie vollständig lokal um.

| Ansatz | Bekannt aus | Status |
|---|---|---|
| Markdown als Quelle, Wikilinks als Verbindungen | Basic Memory | ✅ |
| Gedächtnis als MCP-Werkzeuge | Basic Memory | ✅ |
| Automatische Suche vor jeder Antwort | mem0 | ✅ |
| Hybride Suche mit Nachsortieren | Zep | ✅ |
| Wissensnetz aus Dingen und Verbindungen | Zep | ✅ Grundgerüst |
| Zeitbezogene Fakten (gültig ab / bis) | Zep | 🔧 teilweise |
| Archiv aus früheren Gesprächen, fester Kern | Letta | ✅ |
| Fakten sammeln und verdichten | mem0, Letta | ✅ optional |
| Nutzungsbasiertes Ranking | mem0, Zep | ✅ abschaltbar |
| Datenbank als alleiniger Speicher (ohne Markdown) | – | 🔜 geplant |

## Aus dem Quellcode bauen

Voraussetzungen: Rust (stable), Visual Studio Build Tools mit C++, Node.js und `cargo install tauri-cli`.

```
cargo build --release              # ngr.exe: Dienst, Hook, MCP-Server
cd app && cargo tauri build        # Fenster und NSIS-Installer
node setup-huelle/bauen.js         # Installer-Oberfläche
```

Die Suchmodelle werden mit `werkzeug/onnx_export.py` aus den Originalen auf Hugging Face erzeugt.

## Datenschutz

- Sämtliche Verarbeitung erfolgt lokal. Es werden keine Inhalte an Dritte übertragen.
- Ausnahme: Die optionale Funktion *Lernen mit Claude* nutzt das Claude-Konto des Benutzers. Alternativ kann ein lokales Modell verwendet werden.
- Der Desktop-Hintergrund zeigt keine Notiznamen oder Inhalte.

## Lizenz

Veröffentlicht unter der [MIT-Lizenz](LICENSE).

Verwendete Suchmodelle von BAAI: [bge-m3](https://huggingface.co/BAAI/bge-m3) (MIT) und [bge-reranker-v2-m3](https://huggingface.co/BAAI/bge-reranker-v2-m3) (Apache 2.0).
