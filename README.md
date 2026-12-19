<p align="center">
  <img src="app/icons/quelle/icon-1024.png" width="120" alt="Neurogram Logo">
</p>

<h1 align="center">Neurogram</h1>

<p align="center">
  <b>Langzeitgedächtnis für Claude Code</b><br>
  Findet in Notizen und alten Gesprächen die passenden Stellen und gibt Claude nur diese mit.<br>
  Lokal auf dem eigenen Rechner, auf Wunsch mit einem gemeinsamen Server fürs Team.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.3.0-6f42c1" alt="Version 0.3.0">
  <img src="https://img.shields.io/badge/programm-Windows%2010%20%7C%2011-0078d4" alt="Windows">
  <img src="https://img.shields.io/badge/server-Linux%20%7C%20Docker%20%7C%20ARM64-e95420" alt="Server">
  <img src="https://img.shields.io/badge/lizenz-MIT-2ea44f" alt="MIT">
  <a href="../../actions/workflows/bau.yml"><img src="../../actions/workflows/bau.yml/badge.svg" alt="Bau"></a>
</p>

---

## Inhalt

- [Überblick](#überblick)
- [Schnellstart mit Claude](#schnellstart-mit-claude)
- [Funktionen](#funktionen)
- [Suchmodelle](#suchmodelle)
- [Installation](#installation)
- [Team-Server](#team-server)
- [Wissen in der Datenbank statt in Markdown](#wissen-in-der-datenbank-statt-in-markdown)
- [Befehlszeile](#befehlszeile)
- [Leistung](#leistung)
- [Aus dem Quellcode bauen](#aus-dem-quellcode-bauen)
- [Datenschutz](#datenschutz)
- [Lizenz](#lizenz)

## Überblick

Neurogram verbindet [Claude Code](https://claude.com/claude-code) mit dem Wissen, das schon da ist: Markdown-Notizen (zum Beispiel ein Obsidian-Tresor), Claude-Code-Verläufe und claude.ai-Exporte. Zu jeder Nachricht blendet es die passenden Abschnitte ein, statt ganze Dateien lesen zu lassen. Das spart Token und Zeit und macht auch alte Gespräche wieder auffindbar.

Das Programm besteht aus zwei Teilen:

| Teil | Läuft auf | Aufgabe |
|---|---|---|
| **Neurogram** (Programm) | Windows 10 und 11 | Eigenes Gedächtnis, Einstellungen, Reader, Grafik, Anbindung an Claude Code |
| **Team-Server** (optional) | Linux, Docker, Raspberry Pi 5, Windows | Geteiltes Wissen für mehrere Leute, mit Zugangsschlüsseln und Rollen |

Ohne Team-Server und ohne Online-Suchmodell verlässt nichts den Rechner.

## Schnellstart mit Claude

Am einfachsten richtet Claude Code alles selbst ein. Den passenden Text kopieren und in Claude Code einfügen.

**Programm auf einem Windows-PC installieren**

```text
Installiere Neurogram, ein Langzeitgedächtnis für Claude Code, auf diesem Windows-PC.

1. Lade von https://github.com/2ndSky95/neurogram/releases/latest die Datei
   Neurogram-Installer-<Version>.exe in meinen Download-Ordner.
2. Starte den Installer und warte, bis ich die Windows-Abfrage bestätigt habe.
3. Prüfe mit "C:\Program Files\Neurogram\ngr.exe" status, ob der Dienst läuft,
   und mit "claude mcp list", ob neurogram eingetragen ist.
4. Sag mir, was ich im Einrichtungs-Assistenten wählen muss (Notiz-Ordner, Suchmodell).
   Empfiehl mir ein Suchmodell, das zu meiner Grafikkarte und meinem Arbeitsspeicher passt.
5. Ändere nichts an meinen Notizen und an meiner CLAUDE.md.
```

**Team-Server auf einem Linux-Rechner mit Docker einrichten**

```text
Richte auf diesem Rechner den Neurogram Team-Server ein (geteiltes Wissen für Claude Code).

1. Prüfe, ob Docker und Docker Compose vorhanden sind. Fehlt etwas, sag es mir und
   installiere nichts ungefragt.
2. Klone https://github.com/2ndSky95/neurogram nach /opt/neurogram und starte dort
   "docker compose up -d --build".
3. Warte, bis "docker compose ps" den Zustand "healthy" zeigt.
4. Lies mit "docker compose logs neurogram" den ersten Zugangsschlüssel (beginnt mit ng_)
   und zeig ihn mir genau einmal. Er gehört der Verwaltung.
5. Frag mich, wer Zugang bekommen soll, und lege je Person einen eigenen an:
   docker compose exec neurogram ngr zugang neu <name> lesen|schreiben
6. Nenne mir die Adresse für Einstellungen → Team-Server (http://<IP>:47800) und weise mich
   darauf hin, dass der Server ohne https nur im eigenen Netz erreichbar sein sollte.
```

## Funktionen

**Suchen und Einblenden**

- **Automatisches Einblenden:** Ein Claude-Code-Hook ergänzt jede Nachricht um die passenden Stellen (typisch 400–750 Token). Schwächere Treffer erscheinen nur als Titelzeile, in einer Sitzung kommt nichts doppelt.
- **Hybride Suche:** Bedeutungssuche, Wortsuche (SQLite FTS5) und Nachsortieren kombiniert.
- **Wählbare Suchmodelle:** Katalog mit Modellen mehrerer Hersteller für schwache und starke Rechner, dazu jede OpenAI-kompatible Schnittstelle (Ollama, LM Studio, NVIDIA, Mistral, OpenAI und andere). Siehe [Suchmodelle](#suchmodelle).
- **Feineinstellung:** Gewicht von Bedeutung und Wortlaut, Gründlichkeit, Stellen je Notiz, Neues bevorzugen, Chats gegenüber Notizen. Jede Änderung lässt sich sofort an einer Probefrage ansehen.
- **MCP-Werkzeuge für Claude:** `erinnern`, `lesen`, `merken`, `aendern`, `loeschen`, `bauteil`, `verbindungen`, `neu_einlesen`.

**Wissen**

- **Eine Datei:** Das ganze Wissen liegt in einer `.ng`-Datei. Ein Doppelklick öffnet sie im Reader.
- **Vorhandenes nutzen:** Markdown-Ordner mit `[[Wikilinks]]`, Claude-Code-Verläufe und claude.ai-Exporte werden eingelesen. Neue und geänderte Dateien sind innerhalb einer Minute da.
- **Datenbank statt Markdown:** Auf Wunsch wird die Wissensdatei zum Original. Claude schreibt dann direkt hinein. Siehe [unten](#wissen-in-der-datenbank-statt-in-markdown).
- **Kern und Lernen:** Ein kleiner, fester Kern kommt bei jedem Chat-Start mit. Optional sammelt Neurogram Fakten aus Gesprächen und verdichtet Bereiche zu Übersichtskarten. Strenge, Menge, Sprache, Arbeitszeit und eigene Hinweise sind einstellbar.
- **Schutz sensibler Daten:** Passwörter, Schlüssel und Token werden beim Einlesen entfernt.
- **Alles rücknehmbar:** Was Claude oder Neurogram eingetragen, geändert oder gelöscht hat, steht unter „Gelernt" und lässt sich zurücknehmen.

**Team**

- **Team-Server:** Geteiltes Wissen auf einem eigenen Server. Jede Person behält ihr eigenes Gedächtnis und fragt das gemeinsame mit. Siehe [Team-Server](#team-server).

**Fenster**

| Fenster | Beschreibung |
|---|---|
| **Einstellungen** | Einrichtungs-Assistent und alle Optionen. Profi-Werte lassen sich ein- und ausblenden. |
| **Reader** | Lesen, suchen mit Filtern (Ordner, Zeitraum, Quelle), Gliederung, Links folgen. |
| **Grafik** | Das Gedächtnis als Netz. Lesen, Hinzufügen und Löschen werden sichtbar. |
| **Live-Hintergrund** | Die Netzansicht als Desktop-Hintergrund, auch transparent und über mehrere Monitore. Zeigt keine Namen. |

## Suchmodelle

Das Suchmodell rechnet Texte in Zahlen um, damit die Suche nach Bedeutung findet und nicht nur nach Wörtern. Neurogram lädt ein Modell erst, wenn man es wählt, und zeigt zu jedem, ob es zum eigenen Rechner passt. Jedes Modell der Liste wird [automatisch geladen und geprüft](../../actions/workflows/modelle.yml).

<!-- modelle:anfang -->
| Modell | Hersteller | Größe | Download | Für | Lizenz |
|---|---|---|---|---|---|
| **BGE-M3** (empfohlen) | BAAI | 568 Mio. | 1,1 GB | Grafikkarte ab 4 GB oder guter Prozessor | MIT |
| Arctic Embed L 2.0 | Snowflake | 568 Mio. | 1,2 GB | Grafikkarte ab 4 GB | Apache 2.0 |
| EmbeddingGemma 300M | Google | 308 Mio. | 1,3 GB | Grafikkarte oder Prozessor | Gemma |
| Arctic Embed M 2.0 | Snowflake | 305 Mio. | 0,6 GB | Grafikkarte oder Prozessor | Apache 2.0 |
| Granite Embedding 278M | IBM | 278 Mio. | 1,1 GB | Grafikkarte oder Prozessor | Apache 2.0 |
| Multilingual E5 Small | Microsoft | 118 Mio. | 135–255 MB | schwache Rechner, Raspberry Pi 5 | MIT |
| Granite Embedding 107M | IBM | 107 Mio. | 440 MB | schwache Rechner | Apache 2.0 |
| Potion (drei Größen) | MinishLab | Wort-Tabelle | 31–530 MB | jeder Rechner, sehr schnell | MIT |
| Ohne Modell | – | – | – | reine Wortsuche | – |
<!-- modelle:ende -->

Zum Nachsortieren der besten Treffer gibt es zwei Modelle: **BGE Reranker v2 M3** (BAAI) und **GTE Reranker Base** (Alibaba).

**Was passt zu welchem Rechner?**

| Rechner | Empfehlung |
|---|---|
| Raspberry Pi 5 mit 4 GB | Potion Multilingual oder Multilingual E5 Small |
| Raspberry Pi 5 mit 8 GB | Multilingual E5 Small |
| PC ohne Grafikkarte | Multilingual E5 Small oder Arctic Embed M 2.0 |
| Gaming-PC mit 8–12 GB Grafikspeicher | BGE-M3 mit Nachsortierer (belegt etwa 2,2 GB, der Rest bleibt für andere KI frei) |

**Größere Modelle und Anbieter**

Noch größere Modelle (Qwen3 Embedding 0.6B bis 8B, NVIDIA NV-Embed, E5-Mistral) laufen nicht direkt in Neurogram, sondern über eine Schnittstelle. Unter *Suchmodell → Schnittstelle* lässt sich jede OpenAI-kompatible Adresse eintragen:

| Anbieter | Ort | Hinweis |
|---|---|---|
| Ollama, LM Studio | eigener Rechner | Nichts verlässt den PC. Geeignet für große Modelle auf einem Gaming-PC. |
| NVIDIA (NIM) | Cloud | Einige Modelle sind nur für nicht-kommerzielle Nutzung freigegeben. Lizenz je Modell prüfen. |
| Mistral | Cloud | `mistral-embed`, `codestral-embed` |
| OpenAI, Google, Jina, Voyage | Cloud | |

Bei einem Cloud-Anbieter gehen alle Abschnitte einmal zum Umrechnen dorthin, danach jede Frage. Neurogram sagt das vor dem Umstellen und fragt nach.

## Installation

**Voraussetzungen**

| | Minimum | Empfohlen |
|---|---|---|
| Betriebssystem | Windows 10 (64 Bit) | Windows 11 |
| Arbeitsspeicher | 4 GB (kleines Modell) | 16 GB |
| Grafikkarte | nicht nötig | DirectML-fähig (NVIDIA, AMD, Intel) mit 4 GB |
| Speicherplatz | 0,5–3 GB je nach Suchmodell, plus Wissensdatei | SSD |
| Software | Claude Code | – |

**Schritte**

1. Den Installer `Neurogram-Installer-x.y.z.exe` unter [Releases](../../releases) herunterladen und ausführen.
2. Der Assistent zeigt vorab alle Bestandteile mit Ort und Größe und führt durch die Einrichtung.

| Bestandteil | Speicherort |
|---|---|
| Programm | `C:\Program Files\Neurogram` |
| Suchmodelle (gemeinsam für alle Benutzer) | `%PROGRAMDATA%\Neurogram\modelle` |
| Wissensdatei (pro Benutzer) | `%LOCALAPPDATA%\Neurogram\neurogram.ng` |
| Claude-Code-Anbindung (Hook, MCP) | `~/.claude/settings.json`, `claude mcp` |
| Autostart | Windows-Anmeldung, Symbol im Infobereich |

**Deinstallation:** über *Windows-Einstellungen → Apps*. Hook, MCP-Werkzeuge und Autostart werden entfernt, die Wissensdatei bleibt erhalten.

## Team-Server

Der Team-Server ist derselbe Dienst wie im Programm, nur übers Netz erreichbar und mit Zugangsschlüsseln geschützt. Er hält das geteilte Wissen in einer eigenen Wissensdatei. Die Programme der Mitglieder fragen ihn bei jeder Suche mit; geteilte Treffer sind klar markiert. Das eigene Wissen eines Mitglieds wird nie hochgeladen.

### Mit Docker

```bash
git clone https://github.com/2ndSky95/neurogram
cd neurogram
docker compose up -d --build
docker compose logs neurogram      # zeigt einmalig den ersten Zugangsschlüssel
```

Einstellungen stehen in [`compose.yaml`](compose.yaml):

| Variable | Bedeutung | Standard |
|---|---|---|
| `NEUROGRAM_NAME` | Name, den die Mitglieder sehen | `Team` |
| `NEUROGRAM_MODELL` | Suchmodell aus dem Katalog; leer = nur Wortsuche | `multilingual-e5-small` |
| `NEUROGRAM_PORT` | Port im Container | `47800` |

Alle Daten liegen im Volume `neurogram-daten` (Wissensdatei, Zugänge, Suchmodell, Protokoll).

### Als Programm

Fertige Dateien für Linux (x86_64 und ARM64, zum Beispiel Raspberry Pi 5) hängen an jeder [Version](../../releases). Sie brauchen glibc 2.39 oder neuer (Ubuntu 24.04, Debian 13, aktuelles Raspberry Pi OS); auf älteren Systemen Docker nehmen.

```bash
tar xzf ngr-linux-x86_64.tar.gz
NEUROGRAM_DATEN=/var/lib/neurogram ./ngr server --name Team
```

Unter Windows genügt `ngr.exe server --name Team` aus dem Programmordner.

<details>
<summary>Beispiel für einen systemd-Dienst</summary>

```ini
[Unit]
Description=Neurogram Team-Server
After=network-online.target

[Service]
User=neurogram
Environment=NEUROGRAM_DATEN=/var/lib/neurogram
ExecStart=/usr/local/bin/ngr server --name Team
Restart=on-failure

[Install]
WantedBy=multi-user.target
```
</details>

### Zugänge und Rollen

Jede Person bekommt einen eigenen Schlüssel. Er wird genau einmal gezeigt; der Server speichert nur seinen Fingerabdruck.

```bash
ngr zugang neu anna schreiben      # mit Docker: docker compose exec neurogram ngr zugang …
ngr zugang liste
ngr zugang weg anna
```

| Rolle | Darf |
|---|---|
| `lesen` | suchen und lesen |
| `schreiben` | zusätzlich Notizen anlegen, ändern und löschen |
| `verwalten` | zusätzlich Kernregeln setzen, neu einlesen, Einträge zurücknehmen |

Wer etwas geschrieben hat, legt der Server anhand des Schlüssels fest, nicht die Anfrage.

### Programm verbinden

Im Programm unter *Einstellungen → Team-Server* Adresse und Schlüssel eintragen und auf *Verbindung prüfen* klicken. Zwei Schalter legen fest, ob bei jeder Suche mitgefragt wird und ob Claude dort schreiben darf. Fällt der Server aus, läuft die eigene Suche normal weiter.

### https

Der Server spricht http. Für den Zugriff von außerhalb des eigenen Netzes gehört ein Reverse-Proxy mit https davor, zum Beispiel [Caddy](https://caddyserver.com):

```text
wissen.example.de {
    reverse_proxy 127.0.0.1:47800
}
```

### Sicherung

Zu sichern ist der Datenordner (`/daten` im Container). Für eine saubere Kopie den Server kurz anhalten: `docker compose stop`, Ordner kopieren, `docker compose start`.

## Wissen in der Datenbank statt in Markdown

Standard ist: Der Notiz-Ordner ist das Original, Neurogram liest nur. Unter *Einstellungen → Quellen → Wo dein Wissen lebt* lässt sich das umdrehen. Ein Fenster erklärt vorher jeden Schritt.

| | Notiz-Ordner (Standard) | Datenbank |
|---|---|---|
| Original | die Markdown-Dateien | die Wissensdatei `.ng` |
| Claude schreibt | nur eigene Notizen | jede Notiz, direkt und gezielt (`aendern`) |
| Token beim Schreiben | ganze Datei lesen und schreiben | nur die geänderte Stelle |
| Markdown-Dateien | werden laufend eingelesen | bleiben unberührt liegen, werden nicht mehr gelesen |

- **Zurück geht jederzeit:** Beim Zurückstellen schreibt Neurogram auf Wunsch alle geänderten Notizen in den Ordner zurück.
- **Als Markdown ausgeben:** Der ganze Bestand lässt sich jederzeit in einen Ordner schreiben, etwa als Sicherung oder für Obsidian.
- **CLAUDE.md:** Auf Wunsch ersetzt Neurogram die eigene `CLAUDE.md` durch eine kurze Anweisung, wie Claude das Gedächtnis benutzt. Die alte Datei bleibt als `CLAUDE.md.old` erhalten, ausgewählte Regeln wandern in den Kern.

## Befehlszeile

```text
ngr status                           Zustand des Dienstes
ngr suche "frage"                    Suche testen
ngr einlesen [--neu]                 Einlesen anstoßen (--neu: komplett neu)
ngr einstellen notizen=D:\Notizen    Einstellung ändern
ngr modell <name> [--holen]          Ein Suchmodell laden und prüfen
ngr katalog                          Namen aller ladbaren Modelle
ngr claude ein|aus                   Claude-Code-Anbindung an- oder abmelden
ngr server [--port 47800] [--name Team]    Team-Server starten
ngr zugang neu <name> <rolle> | liste | weg <name>
ngr beenden                          Dienst und Fenster beenden
```

## Leistung

Gemessen mit Version 0.2 auf Windows 11 mit RTX 2080 Ti und BGE-M3. Datenbestand: 156 Notizen und 1.833 Gespräche (etwa 95.600 Abschnitte, Wissensdatei etwa 720 MB).

| Kennzahl | Wert |
|---|---|
| Antwortzeit pro Anfrage (Grafikkarte) | 0,74–1,19 s, meist 0,85 s |
| Antwortzeit pro Anfrage (nur Prozessor) | etwa 5,3 s |
| Treffergenauigkeit, 20 Praxisfragen mit exakter Antwort | 20 / 20 |
| Treffergenauigkeit ohne Suchmodell (nur Wortsuche) | 11 / 20 |
| Einblenden nur bei Bedarf: passende / unpassende Nachrichten | 14 / 15 eingeblendet, 0 / 6 eingeblendet |
| Erstes Einlesen mit allen Vektoren | etwa 19 min, einmalig |
| Grafikspeicher | etwa 2,2 GB |

| | Notizen lesen lassen | Neurogram |
|---|---|---|
| Token pro Anfrage | etwa 7.000–45.000 | etwa 400–750 |
| Wartezeit | etwa 17–19 s | unter 1 s |
| Ältere Gespräche | praktisch nicht erreichbar | vollständig durchsuchbar |

## Aus dem Quellcode bauen

**Programm (Windows).** Voraussetzungen: Rust (stable), Visual Studio Build Tools mit C++, Node.js und `cargo install tauri-cli`.

```text
cd app && cargo tauri build        # Dienst, Fenster und NSIS-Installer
node setup-huelle/bauen.js         # Installer-Oberfläche
```

**Dienst und Team-Server (Linux).** Voraussetzung: Rust (stable).

```bash
cargo build --release -p neurogram-kern --no-default-features --features rechnen
bash werkzeug/server-test.sh target/release/ngr     # Selbsttest von Anfang bis Ende
```

Jeder Stand auf `main` wird automatisch für x86_64 und ARM64 gebaut und getestet, samt Docker-Abbild ([Bau](../../actions/workflows/bau.yml)).

| Ordner | Inhalt |
|---|---|
| `kern/` | Dienst, Suche, Einlesen, Team-Server, Claude-Anbindung (`ngr`) |
| `app/` | Fenster (Tauri): Einstellungen, Reader, Grafik, Live-Hintergrund |
| `setup-huelle/` | Oberfläche des Installers |
| `werkzeug/` | Modell-Export und Server-Selbsttest |

## Datenschutz

- Standard: Alles wird lokal verarbeitet. Es gibt kein Konto und keine Übertragung an Dritte.
- **Online-Suchmodell** (nur wenn gewählt): Texte und Fragen gehen an den gewählten Anbieter.
- **Team-Server** (nur wenn verbunden): Fragen gehen an den eigenen Server. Das eigene Wissen wird nicht hochgeladen. Geschrieben wird dort nur, wenn der Schalter an ist.
- **Lernen mit Claude** (nur wenn gewählt): nutzt das Claude-Konto des Benutzers. Alternativ ein lokales Modell.
- Zugangsschlüssel werden mit dem Windows-Konto verschlüsselt gespeichert.
- Der Desktop-Hintergrund zeigt keine Notiznamen oder Inhalte.

## Lizenz

Neurogram steht unter der [MIT-Lizenz](LICENSE).

Die Suchmodelle gehören ihren Herstellern und werden erst beim Auswählen von [Hugging Face](https://huggingface.co) geladen: BAAI (MIT, Apache 2.0), Alibaba (Apache 2.0), Snowflake (Apache 2.0), IBM (Apache 2.0), Microsoft (MIT), MinishLab (MIT), Google (Gemma-Nutzungsbedingungen).
