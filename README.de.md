<p align="center">
  <img src="app/icons/quelle/icon-1024.png" width="96" alt="Neurogram">
</p>

<h1 align="center">Neurogram</h1>

<p align="center">
  <b>Das Langzeitgedächtnis für KI-Werkzeuge zum Programmieren.</b><br>
  Findet in Notizen und alten Gesprächen die passenden Stellen und gibt der KI nur diese mit.
</p>

<p align="center">
  <a href="https://github.com/2ndSky95/neurogram/releases/latest"><img src="https://img.shields.io/github/v/release/2ndSky95/neurogram?label=version&color=6f42c1" alt="Aktuelle Version"></a>
  <a href="https://github.com/2ndSky95/neurogram/actions/workflows/bau.yml"><img src="https://github.com/2ndSky95/neurogram/actions/workflows/bau.yml/badge.svg" alt="Bau"></a>
  <img src="https://img.shields.io/badge/programm-Windows%20%7C%20Linux%20%7C%20macOS-0078d4" alt="Windows, Linux, macOS">
  <img src="https://img.shields.io/badge/server-Windows%20%7C%20Linux%20%7C%20macOS%20%7C%20Docker-e95420" alt="Server: Windows, Linux, macOS, Docker">
  <img src="https://img.shields.io/badge/sprachen-27-1f9d8a" alt="27 Sprachen">
  <img src="https://img.shields.io/badge/lizenz-MIT-2ea44f" alt="Lizenz MIT">
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Deutsch</b>
</p>

<p align="center">
  <a href="#herunterladen"><b>Herunterladen</b></a> ·
  <a href="#schnellstart">Schnellstart</a> ·
  <a href="#funktionen">Funktionen</a> ·
  <a href="#suchmodelle">Suchmodelle</a> ·
  <a href="#ki-werkzeuge">KI-Werkzeuge</a> ·
  <a href="#server">Server</a> ·
  <a href="#leistung">Leistung</a> ·
  <a href="#datenschutz">Datenschutz</a>
</p>

<p align="center">
  <img src="docs/bilder/uebersicht.png" width="900" alt="Neurogram: Übersicht mit dem Verlauf der letzten 30 Tage">
</p>

<table>
  <tr>
    <td align="center" width="25%"><b>350–750 Token</b><br><sub>pro Suche statt 7.000–45.000 beim Lesen ganzer Notizen</sub></td>
    <td align="center" width="25%"><b>Unter 1 Sekunde</b><br><sub>bis die passenden Stellen bei der KI sind</sub></td>
    <td align="center" width="25%"><b>Ein Gedächtnis für alle</b><br><sub>Claude Code, Codex, Gemini CLI, Cursor und jedes Werkzeug mit MCP</sub></td>
    <td align="center" width="25%"><b>Lokal</b><br><sub>Ohne Server und Online-Modell verlässt nichts den Rechner</sub></td>
  </tr>
</table>

<sub>Die Messwerte und wie sie entstanden sind, stehen unter <a href="#leistung">Leistung</a>.</sub>

## Überblick

Neurogram gibt KI-Werkzeugen das Wissen, das schon da ist: Markdown-Notizen (zum Beispiel ein Obsidian-Tresor), frühere Gespräche und claude.ai-Exporte. Zu jeder Nachricht legt es die passenden Abschnitte dazu, statt ganze Dateien lesen zu lassen. Das spart Token und Zeit und macht auch alte Gespräche wieder auffindbar. Alle verbundenen Werkzeuge teilen sich dasselbe Gedächtnis.

| Teil | Läuft auf | Aufgabe |
|---|---|---|
| **Neurogram** (Programm) | Windows 10 und 11, Linux, macOS (Apple Silicon) | Eigenes Gedächtnis, Einstellungen, Reader, Grafik, Anbindung an die KI-Werkzeuge |
| **Server** (optional) | Linux, macOS, Docker, Raspberry Pi 5, Windows | Ein Gedächtnis im Netz: für die eigenen Geräte oder als geteiltes Wissen für ein Team |

## Einblicke

<table>
  <tr>
    <td width="50%" valign="top"><img src="docs/bilder/reader.png" alt="Reader"><br><b>Reader</b><br><sub>Das ganze Wissen zum Lesen: Ordnerbaum, Reiter, Suche, Verlinkungen und das Umfeld jeder Notiz als kleines Netz.</sub></td>
    <td width="50%" valign="top"><img src="docs/bilder/grafik.png" alt="Grafik"><br><b>Grafik</b><br><sub>Das Gedächtnis als Netz, im Fenster oder als Live-Hintergrund. Form, Kräfte und Farben sind einstellbar.</sub></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/bilder/finden.png" alt="Finden"><br><b>Finden</b><br><sub>Vier Stufen von Sparsam bis Maximal, jede mit ihrer Obergrenze an Token. Alles Feine liegt unter „Erweitert“.</sub></td>
    <td valign="top"><img src="docs/bilder/suchmodell.png" alt="Suchmodelle"><br><b>Suchmodelle</b><br><sub>Ein Katalog für schwache und starke Rechner. Neurogram zeigt, was zum eigenen Gerät passt.</sub></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/bilder/ki-werkzeuge.png" alt="KI-Werkzeuge"><br><b>KI-Werkzeuge</b><br><sub>Gefundene Werkzeuge mit einem Schalter verbinden. Alle teilen sich dasselbe Wissen.</sub></td>
    <td valign="top"><img src="docs/bilder/hell.png" alt="Heller Modus"><br><b>Hell oder dunkel</b><br><sub>Dunkler und heller Modus oder wie das System, in allen Fenstern.</sub></td>
  </tr>
  <tr>
    <td valign="top"><img src="docs/bilder/japanisch.png" alt="Neurogram auf Japanisch"><br><b>27 Sprachen</b><br><sub>Die Fenster folgen der Sprache des Systems, hier Japanisch.</sub></td>
    <td valign="top"><img src="docs/bilder/arabisch.png" alt="Neurogram auf Arabisch"><br><b>Von rechts nach links</b><br><sub>Arabisch spiegelt die ganze Oberfläche.</sub></td>
  </tr>
</table>

<sub>Alle Bilder zeigen Beispieldaten.</sub>

## Herunterladen

| System | Paket |
|---|---|
| **Windows 10 und 11** | [Installer (.exe)](https://github.com/2ndSky95/neurogram/releases/latest) |
| **Linux x86_64** | [.deb](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-linux-x86_64.deb) · [.rpm](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-linux-x86_64.rpm) |
| **Linux ARM64** | [.deb](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-linux-aarch64.deb) · [.rpm](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-linux-aarch64.rpm) |
| **macOS (Apple Silicon)** | [.dmg](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-macos-arm64.dmg) |
| **Server** (ein Gedächtnis für mehrere Geräte oder ein Team) | Windows: [Setup (.exe)](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-Server-Setup.exe) · Linux und Mac: [eine Zeile](#server-einrichten) · [Docker](#mit-docker) |

Voraussetzungen, Speicherorte und Deinstallation stehen unter [Installation](#installation). Was sich geändert hat, steht bei den [Versionen](https://github.com/2ndSky95/neurogram/releases) und in der [Änderungsliste](CHANGELOG.md) (englisch).

## Schnellstart

Am einfachsten richtet deine KI alles selbst ein. Den passenden Text aufklappen, kopieren und in Claude Code, Codex, Gemini CLI oder ein anderes KI-Werkzeug einfügen, das auf deinem Rechner Befehle ausführen darf.

<details>
<summary><b>Programm auf einem Windows-PC installieren</b></summary>

```text
Installiere Neurogram, ein Langzeitgedächtnis für KI-Werkzeuge, auf diesem Windows-PC.

1. Lade von https://github.com/2ndSky95/neurogram/releases/latest die Datei
   Neurogram-Installer-<Version>.exe in meinen Download-Ordner.
2. Starte den Installer und warte, bis ich die Windows-Abfrage bestätigt habe.
3. Sag mir, was ich im Einrichtungs-Assistenten wählen muss (Notiz-Ordner, Suchmodell, KI-Programme).
   Empfiehl mir ein Suchmodell, das zu meiner Grafikkarte und meinem Arbeitsspeicher passt.
4. Prüfe mit "C:\Program Files\Neurogram\ngr.exe" status, ob der Dienst läuft,
   und ob neurogram nach einem Neustart unter deinen eigenen MCP-Servern steht.
5. Ändere nichts an meinen Notizen und an meinen Regeldateien (CLAUDE.md, AGENTS.md, GEMINI.md).
```

</details>

<details>
<summary><b>Server auf einem Linux-Rechner oder Mac einrichten</b></summary>

```text
Richte auf diesem Rechner den Neurogram-Server ein (ein Gedächtnis für meine Geräte oder mein Team).

1. Lies https://github.com/2ndSky95/neurogram/blob/main/server/installieren.sh und sag mir kurz, was es tut.
2. Sag mir dann diese Zeile, damit ich sie selbst im Terminal ausführe
   (sie fragt nach meinem Passwort und zeigt am Ende Adresse und Schlüssel):
   curl -fsSL https://raw.githubusercontent.com/2ndSky95/neurogram/main/server/installieren.sh | sudo bash
3. Prüfe danach mit "curl http://127.0.0.1:47800/gesund", ob der Server läuft.
4. Erklär mir, wie ich mit "sudo neurogram-server" für jedes Gerät und jeden Kollegen
   einen eigenen Schlüssel anlege.
5. Weise mich darauf hin, dass der Server ohne https nur im eigenen Netz erreichbar sein sollte.
```

</details>

## Funktionen

**Suchen und Einblenden**

- **Automatisches Einblenden:** Ein Hook ergänzt jede Nachricht um die passenden Stellen (in der [Messung](#leistung) 75–190 Token). Schwächere Treffer erscheinen nur als Titelzeile, in einer Sitzung kommt nichts doppelt.
- **Auch anders formulierte Fragen:** Passt eine Stelle dem Sinn nach, ohne dass die Suche sicher ist, nennt Neurogram sie als „vielleicht passend“: die beste mit kurzem Text, wenn sonst nichts sicher ist, weitere als Titelzeile. Das kostet nur wenige Token.
- **Vier Stufen statt vieler Regler:** Sparsam, Ausgewogen, Gründlich, Maximal. Jede Stufe zeigt, wie viele Token sie höchstens kostet. Wer will, stellt unter „Erweitert“ jeden Wert einzeln ein.
- **Ausprobieren mit Bilanz:** Eine Probefrage zeigt, was die KI bekäme, wie viele Token das sind und wie viel die ganzen Notizen gekostet hätten.
- **Hybride Suche:** Bedeutungssuche, Wortsuche (SQLite FTS5), Karteikarten ganzer Notizen, verlinkte Nachbarn und Nachsortieren kombiniert.
- **Läuft durch:** Verliert die Grafikkarte die Modelle (Treiber-Update, Ruhezustand), lädt der Dienst sie selbst neu, notfalls auf dem Prozessor.
- **Bekannte Werte zuerst:** Fragt die Nachricht nach Adresse, Nummer oder Version eines bekannten Dings, steht der Wert als eine Zeile ganz oben.
- **Wählbare Suchmodelle:** Katalog mit Modellen mehrerer Hersteller für schwache und starke Rechner, dazu jede OpenAI-kompatible Schnittstelle (Ollama, LM Studio, NVIDIA, Mistral, OpenAI und andere). Siehe [Suchmodelle](#suchmodelle).
- **MCP-Werkzeuge:** `recall` (suchen), `read` (ein Treffer oder eine ganze Notiz über ihren Namen, auch nur die Gliederung einer langen Notiz), `remember` (merken), `change` (ändern), `delete` (löschen), `facts` (was über ein Gerät oder einen Wert bekannt ist), `connections` (Verbindungen), `reindex` (neu einlesen). Bis 0.6.6 hatten sie deutsche Namen (`erinnern`, `lesen`, `merken`, `aendern`, `loeschen`, `bauteil`, `verbindungen`, `neu_einlesen`); Aufrufe damit funktionieren weiter.

**Wissen**

- **Eine Datei:** Das ganze Wissen liegt in einer `.ng`-Datei. Ein Doppelklick öffnet sie im Reader.
- **Vorhandenes nutzen:** Markdown-Ordner mit `[[Wikilinks]]`, Gespräche aus Claude Code und Codex und claude.ai-Exporte werden eingelesen. Neue und geänderte Dateien sind innerhalb einer Minute da.
- **Datenbank statt Markdown:** Auf Wunsch wird die Wissensdatei zum Original. Die KI schreibt dann direkt hinein. Siehe [unten](#wissen-in-der-datenbank-statt-in-markdown).
- **Lernt von selbst, ohne KI:** Sagst du in einem Gespräch, wie etwas ab jetzt sein soll, oder korrigierst du die KI, übernimmt Neurogram deinen Satz wörtlich. Das kostet keine Token und braucht kein Konto.
- **Kern, der sich selbst füllt:** Zu Beginn jeder Sitzung bekommt die KI das Wichtigste: deine festen Zeilen, deine Wünsche und Korrekturen, eine Landkarte des Gedächtnisses und was sich zuletzt geändert hat. Jeder Teil lässt sich abschalten, der Platz ist begrenzt.
- **Lernen mit KI (optional):** Ein Schreiber (Claude, Codex oder ein Modell auf dem eigenen Rechner) sammelt Fakten aus Gesprächen und verdichtet Bereiche zu Übersichtskarten. Strenge, Menge, Sprache, Arbeitszeit und eigene Hinweise sind einstellbar. Ab Werk aus. Das Modell für den eigenen Rechner (Qwen 3.5 mit 4 oder 9 Milliarden Parametern, 2,7 oder 5,7 GB, Apache 2.0) lädt Neurogram selbst und startet es mit [llama.cpp](https://github.com/ggml-org/llama.cpp), nur solange es lernt; Token braucht es keine. Mit Claude oder Codex verbraucht es dort dein Kontingent: Vor dem Einschalten steht da, wie viel ungefähr, danach jeder Lauf mit seinen Token.
- **Verlauf:** Die Übersicht zeigt pro Tag oder pro Monat, wie oft gesucht wurde, wie viele Token geliefert und gegenüber ganzen Notizen gespart wurden und was neu ins Gedächtnis kam.
- **Schutz sensibler Daten:** Passwörter, Schlüssel und Token werden beim Einlesen entfernt.
- **Alles rücknehmbar:** Was die KI oder Neurogram eingetragen, geändert oder gelöscht hat, steht unter „Gelernt" und lässt sich zurücknehmen.
- **Ein Regelwerk für alle Werkzeuge:** Deine Regeldateien werden einmal übernommen, ohne KI in Kern und Notizen sortiert und erreichen jedes verbundene Werkzeug. Werkzeuge mit Sitzungs-Hook bekommen den Kern über den Hook, alle anderen mit der Begrüßung des MCP-Servers (soweit das Werkzeug diese Begrüßung an sein Modell weitergibt).

**Server**

- **Meine Geräte:** Ein Gedächtnis für PC, Laptop und Server. Was sich die KI merkt, landet auf dem eigenen Server; die Notizen eines Geräts lassen sich mit einem Klick hochladen.
- **Team:** Geteiltes Wissen für mehrere Leute. Jede Person behält ihr eigenes Gedächtnis und fragt das gemeinsame mit. Siehe [Server](#server).

**Fenster**

| Fenster | Beschreibung |
|---|---|
| **Einstellungen** | Einrichtungs-Assistent und alle Optionen. Vorn steht, was jeder braucht; der Rest liegt unter „Erweitert“. |
| **Reader** | Eigenes Fenster mit eigenem Symbol: Ordnerbaum, Reiter, Schnellwahl, Suche mit Filtern, Gliederung, Rückverweise, Nachbarschaft als Netz, Grafik-Ansicht. Seitenleisten lassen sich ziehen und ausblenden. |
| **Grafik** | Das Gedächtnis als Netz. Lesen, Hinzufügen und Löschen werden sichtbar. Formen (Wolke, Kreis, Weit, Gehirn), Kräfte und Farben sind einstellbar. |
| **Live-Hintergrund** | Nur Windows: die Netzansicht als Desktop-Hintergrund, auch transparent und über mehrere Monitore. Zeigt keine Namen. |

**Fenster per Befehl öffnen**

```text
neurogram -settings    Einstellungen
neurogram -graph       Grafik
neurogram -reader      Reader
```

Das geht auch mit zwei Strichen. Läuft Neurogram schon, erscheint nur das Fenster, ein zweites Programm startet nicht. Unter Windows funktioniert der Befehl im Terminal und unter „Ausführen“ (Windows-Taste + R), nachdem Neurogram einmal geöffnet war; ein schon offenes Terminal dafür neu öffnen. Unter Linux geht er sofort. Auf dem Mac: `/Applications/Neurogram.app/Contents/MacOS/neurogram -graph`.

- **27 Sprachen:** Die Fenster folgen der Sprache des Systems, sonst Englisch, und lassen sich umstellen. Die Übersetzungen sind maschinell erstellt; Korrekturen sind willkommen (`werkzeug/sprachen/`).
- **Hell oder dunkel:** Dunkler und heller Modus oder wie das System.
- **Designs:** Neurogram, Nordlicht, Papier, Neon, Kirschblüte und Kontrast, jedes dunkel und hell.
- **Sicherung:** Unter *Allgemein* wählst du einen Ordner, und Neurogram schreibt einmal am Tag eine vollständige, geprüfte Kopie der Wissensdatei hinein, während es weiterläuft. Die neuesten 1 bis 7 Kopien bleiben. Lege den Ordner dorthin, wo deine eigene Datensicherung ihn mitnimmt.
- **Updates:** Neurogram fragt bei jedem Öffnen der Einstellungen bei GitHub nach einer neuen Version und zeigt sie ganz oben unter *Allgemein*. Unter Windows lädt ein Klick den Installer, prüft ihn gegen die Prüfsumme der Version und installiert ihn. Die neueste [Liste der Modelle und Spiele](listen/README.md) kommt gleich mit. Abschaltbar.
- **Macht Platz:** Neurogram zeigt, wie viel Grafikspeicher es belegt, und gibt ihn auf Klick frei. Läuft ein Spiel (auch im Fenster) oder ein Vollbild-Programm und die KI fragt nichts, macht es von selbst Platz. Ist beim Spielstart noch ein KI-Werkzeug offen, erinnert ein kurzer Hinweis daran (abschaltbar). Anzeige, Spiele-Erkennung und Hinweis gibt es unter Windows. Das Suchmodell lädt wahlweise beim Start, mit dem Coding-Werkzeug oder bei der ersten Frage.

## Suchmodelle

Das Suchmodell rechnet Texte in Zahlen um, damit die Suche nach Bedeutung findet und nicht nur nach Wörtern. Neurogram lädt ein Modell erst, wenn man es wählt, und zeigt zu jedem, ob es zum eigenen Rechner passt. Jedes Modell der Liste wird [automatisch geladen und geprüft](https://github.com/2ndSky95/neurogram/actions/workflows/modelle.yml).

<!-- modelle:anfang -->
| Modell | Hersteller | Größe | Download | Für | Lizenz |
|---|---|---|---|---|---|
| Arctic Embed L 2.0 (höchste Trefferqualität) | Snowflake | 568 Mio. | 1,2 GB | Grafikkarte ab 4 GB | Apache 2.0 |
| **BGE-M3** (empfohlen) | BAAI | 568 Mio. | 1,1 GB | Grafikkarte ab 4 GB oder guter Prozessor | MIT |
| EmbeddingGemma 300M | Google | 308 Mio. | 1,3 GB | Grafikkarte oder Prozessor | Gemma |
| Arctic Embed M 2.0 | Snowflake | 305 Mio. | 0,6 GB | Grafikkarte oder Prozessor | Apache 2.0 |
| Granite Embedding 278M | IBM | 278 Mio. | 1,1 GB | Grafikkarte oder Prozessor | Apache 2.0 |
| Multilingual E5 Small | Microsoft | 118 Mio. | 135–255 MB | schwache Rechner, Raspberry Pi 5 | MIT |
| Granite Embedding 107M | IBM | 107 Mio. | 440 MB | schwache Rechner | Apache 2.0 |
| Potion (drei Größen) | MinishLab | Wort-Tabelle | 31–530 MB | jeder Rechner, sehr schnell | MIT |
| Ohne Modell | – | – | – | reine Wortsuche | – |
<!-- modelle:ende -->

Zum Nachsortieren der besten Treffer gibt es zwei Modelle: **BGE Reranker v2 M3** (BAAI) und **GTE Reranker Base** (Alibaba). Das Nachsortieren ist mit Abstand die schwerste Arbeit einer Suche und läuft deshalb nur mit voller Leistung (siehe unten).

**Was passt zu welchem Rechner?**

| Rechner | Empfehlung |
|---|---|
| Raspberry Pi 5 mit 4 GB | Potion Multilingual oder Multilingual E5 Small |
| Raspberry Pi 5 mit 8 GB | Multilingual E5 Small |
| PC ohne Grafikkarte | Multilingual E5 Small oder Arctic Embed M 2.0 |
| Gaming-PC mit 8–12 GB Grafikspeicher | BGE-M3; mit voller Leistung auch der Nachsortierer (zusammen etwa 2,2 GB, der Rest bleibt für andere KI frei) |

**Wie viel darf Neurogram rechnen?** Eine Wahl unter *Schnelleinstellungen* und in der Einrichtung:

| Stufe | Was sie tut |
|---|---|
| Leise (Standard) | Eine kleine Rechnung je Frage. Neue Notizen und Chats werden langsam und mit Pausen eingelesen. |
| Kurz | Sucht genauso sparsam und gibt den Speicher 20 Sekunden nach der letzten Frage frei. Die nächste Frage lädt das Modell neu: Das dauert ein paar Sekunden und kostet mehr als die Suche selbst. |
| Voll | Der Nachsortierer prüft die besten Treffer noch einmal, und Neues wird so schnell wie möglich eingelesen. Der Rechner kann bei jeder Frage laut werden. |

**Größere Modelle und Anbieter**

Noch größere Modelle (Qwen3 Embedding 0.6B bis 8B, NVIDIA NV-Embed, E5-Mistral) laufen nicht direkt in Neurogram, sondern über eine Schnittstelle. Unter *Suchmodell → Erweitert → Über eine Schnittstelle* lässt sich jede OpenAI-kompatible Adresse eintragen:

| Anbieter | Ort | Hinweis |
|---|---|---|
| Ollama, LM Studio | eigener Rechner | Nichts verlässt den PC. Geeignet für große Modelle auf einem Gaming-PC. |
| NVIDIA (NIM) | Cloud | Einige Modelle sind nur für nicht-kommerzielle Nutzung freigegeben. Lizenz je Modell prüfen. |
| Mistral | Cloud | `mistral-embed`, `codestral-embed` |
| OpenAI, Google, Jina, Voyage | Cloud | |

Bei einem Cloud-Anbieter gehen alle Abschnitte einmal zum Umrechnen dorthin, danach jede Frage. Neurogram sagt das vor dem Umstellen und fragt nach.

## KI-Werkzeuge

Unter *Einstellungen → KI-Werkzeuge* zeigt Neurogram, welche Werkzeuge es auf dem Rechner findet, und verbindet sie mit einem Schalter. Auf Linux und macOS geht dasselbe mit `ngr connect`. Neurogram ändert in den Dateien der Werkzeuge nur den eigenen Eintrag und nimmt ihn beim Trennen wieder heraus.

| Werkzeug | Werkzeuge (MCP) | Automatisches Einblenden | Eintrag in |
|---|---|---|---|
| Claude Code | ja | ja | `~/.claude/settings.json`, `claude mcp` |
| OpenAI Codex | ja | ja (Hooks) | `~/.codex/config.toml`, `~/.codex/hooks.json` |
| Gemini CLI | ja | ja (Hooks) | `~/.gemini/settings.json` |
| Google Antigravity | ja | – | `~/.gemini/config/mcp_config.json` |
| Cursor (auch Grok Build im Editor) | ja | – | `~/.cursor/mcp.json` |
| Grok Build (Terminal) | ja | – | `~/.grok/config.toml` |
| GitHub Copilot (Befehlszeile und Agenten in VS Code) | ja | – | `~/.copilot/mcp-config.json` |
| OpenCode | ja | – | `~/.config/opencode/opencode.json` (neues und älteres Format) |
| VS Code (eigene Datei), Windsurf, Devin, Kiro, Qwen Code, Claude Desktop | ja | – | die jeweilige MCP-Datei |
| Jedes andere Werkzeug mit MCP | ja | – | Eintrag zum Kopieren im Programm oder mit `ngr connect` |

Ohne automatisches Einblenden schlägt die KI selbst nach (`recall`). Für Codex und Gemini CLI kann Neurogram dazu einen kurzen, markierten Hinweis in `AGENTS.md` beziehungsweise `GEMINI.md` schreiben.

Getestet ist die Anbindung mit Claude Code. Die anderen Werkzeuge sind nach ihrer Dokumentation angebunden (Stand Dezember 2026) und noch nicht an echten Installationen erprobt; Rückmeldungen sind willkommen.

## Installation

**Voraussetzungen**

| | Minimum | Empfohlen |
|---|---|---|
| Betriebssystem | Windows 10 (64 Bit), Linux mit glibc 2.39 (Ubuntu 24.04, Debian 13), macOS 11 auf Apple Silicon | Windows 11 |
| Arbeitsspeicher | 4 GB (kleines Modell) | 16 GB |
| Grafikkarte | nicht nötig | Windows: DirectML-fähig (NVIDIA, AMD, Intel) mit 4 GB |
| Speicherplatz | 0,5–3 GB je nach Suchmodell, plus Wissensdatei | SSD |
| Software | ein KI-Werkzeug, zum Beispiel Claude Code oder Codex | – |

**Windows**

1. Den Installer `Neurogram-Installer-x.y.z.exe` von der [aktuellen Version](https://github.com/2ndSky95/neurogram/releases/latest) herunterladen und ausführen.
2. Der Assistent zeigt vorab alle Bestandteile mit Ort und Größe und führt durch die Einrichtung.
3. Beim ersten Start erklärt ein Tutorial in neun kurzen Schritten, was Neurogram macht und was es deinen Rechner kostet, und richtet es nebenbei ein. Vor dem Klick auf „Einrichten“ wird nichts verändert.

| Bestandteil | Speicherort |
|---|---|
| Programm | `C:\Program Files\Neurogram` |
| Suchmodelle (gemeinsam für alle Benutzer) | `%PROGRAMDATA%\Neurogram\modelle` |
| Wissensdatei (pro Benutzer) | `%LOCALAPPDATA%\Neurogram\neurogram.ng` |
| Claude-Code-Anbindung (Hook, MCP) | `~/.claude/settings.json`, `claude mcp` |
| Autostart (standardmäßig aus) | Windows-Anmeldung, Symbol im Infobereich |

**Schließen oder beenden:** Beim Schließen des Fensters fragt Neurogram nach. *Weiterlaufen lassen* behält das Symbol neben der Uhr, und deine KI kann sich weiter erinnern. *Ganz beenden* beendet auch im Hintergrund alles. Es bleibt aus, auch nach einem Neustart des Computers, bis du Neurogram wieder öffnest. Deine KI arbeitet so lange normal weiter, nur ohne Gedächtnis. (Ist der Autostart an, öffnet es sich beim Anmelden.)

**Deinstallation:** über *Windows-Einstellungen → Apps*. Danach ist der Computer wie vorher: Laufende Programme, Hooks, Hinweise in Anweisungsdateien, MCP-Einträge und Erlaubnisse aller verbundenen Werkzeuge, Autostart und geladene Modelle werden entfernt. Was andere in dieselben Dateien geschrieben haben, bleibt. Deine Notizen und Sicherungen werden nie angefasst. Das gelernte Wissen bleibt, außer du wählst im Deinstallationsprogramm das Löschen. Offene KI-Werkzeuge danach einmal neu starten. Andere Konten auf dem Computer werden mit aufgeräumt und behalten ihr Wissen.

**Linux und macOS**

An jeder [Version](https://github.com/2ndSky95/neurogram/releases) hängen Pakete: `.deb` und `.rpm` für Linux (x86_64 und ARM64) und ein `.dmg` für macOS auf Apple Silicon. Sie werden bei jedem Stand automatisch gebaut; unter Linux prüft der Bau zusätzlich, dass das Programm startet. Auf echten Rechnern sind diese Pakete noch wenig erprobt.

```bash
sudo apt install ./Neurogram-linux-x86_64.deb     # Fedora: sudo dnf install ./Neurogram-linux-x86_64.rpm
ngr connect                                     # zeigt die gefundenen KI-Werkzeuge
ngr connect claude                              # oder codex, gemini, cursor …
```

- Das macOS-Paket ist nicht bei Apple beglaubigt. Beim ersten Start: Rechtsklick auf das Programm → *Öffnen*.
- Die Suche rechnet auf Linux und macOS auf dem Prozessor. Der Live-Hintergrund ist Windows vorbehalten.
- Wer nur den Dienst will (ohne Fenster), nimmt `ngr-linux-….tar.gz` oder `ngr-macos-arm64.tar.gz`.

## Server

Der Server ist derselbe Dienst wie im Programm, nur übers Netz erreichbar und mit Zugangsschlüsseln geschützt. Er hält sein Wissen in einer eigenen Wissensdatei. Im Programm wählt man, wofür er da ist:

| | Meine Geräte | Team |
|---|---|---|
| Gedacht für | PC, Laptop und Server einer Person | mehrere Leute |
| Suche | fragt den Server bei jeder Suche mit | fragt den Server bei jeder Suche mit |
| Merken | landet auf dem Server, gilt auf allen Geräten | bleibt beim Mitglied; geteilt wird nur auf ausdrücklichen Wunsch |
| Eigene Notizen | mit einem Klick hochladen (*Notizen hochladen*) | werden nie hochgeladen |

Treffer vom Server sind als solche markiert. Fällt er aus, läuft die eigene Suche normal weiter, und Gemerktes bleibt auf dem Gerät.

### Server einrichten

Der Server läuft auf einem Rechner, der eingeschaltet bleibt: ein Büro-PC, ein Mac mini, ein Raspberry Pi oder ein richtiger Server. Alle anderen brauchen nur das normale Programm.

**Windows 10, 11 und Windows Server:** [Neurogram-Server-Setup.exe](https://github.com/2ndSky95/neurogram/releases/latest/download/Neurogram-Server-Setup.exe) herunterladen und doppelklicken. Das Setup ist nicht signiert; meldet Windows deshalb „Der Computer wurde durch Windows geschützt“, auf *Weitere Informationen → Trotzdem ausführen* klicken.

**Linux und Mac (Apple-Chip):** Terminal öffnen, diese Zeile einfügen und das Passwort des Rechners eingeben:

```bash
curl -fsSL https://raw.githubusercontent.com/2ndSky95/neurogram/main/server/installieren.sh | sudo bash
```

Am Ende stehen die **Adresse** und dein **Schlüssel** da. Beides im Programm unter *Einstellungen → Erweitert → Server* eintragen, fertig. Der Server startet ab jetzt mit dem Rechner von selbst.

**Kollegen und weitere Geräte dazunehmen:** Jeder bekommt einen eigenen Schlüssel. Dafür gibt es auf dem Server ein kleines Menü:

| | Menü öffnen | Aktualisieren | Entfernen |
|---|---|---|---|
| Windows | Startmenü → *Neurogram-Server verwalten* | neues Setup ausführen | *Windows-Einstellungen → Apps* |
| Linux und Mac | `sudo neurogram-server` | im Menü | im Menü |

Wissen und Zugänge bleiben beim Aktualisieren und beim Entfernen erhalten.

<details>
<summary>Was dabei eingerichtet wird</summary>

| | Windows | Linux | macOS |
|---|---|---|---|
| Programm | `C:\Program Files\Neurogram-Server` | `/usr/local/libexec/neurogram-server` | `/usr/local/libexec/neurogram-server` |
| Daten (nur für Verwalter lesbar) | `C:\ProgramData\Neurogram-Server` | `/var/lib/neurogram` | `/usr/local/var/neurogram` |
| Startet als | Aufgabe `Neurogram-Server`, Konto LocalService | systemd-Dienst `neurogram-server`, eigener Benutzer | launchd-Dienst, eigener Benutzer |
| Firewall | offen nur für private Netze | ufw und firewalld: offen nur für private Netze | für dieses Programm offen |

Auf Linux-Systemen mit glibc älter als 2.39 (Ubuntu 22.04, Debian 12) richtet dieselbe Zeile den Server in Docker ein. Beim ersten Einrichten auf Linux und Mac lassen sich Name, Port und Suchmodell mitgeben: `… | sudo NEUROGRAM_NAME=Büro NEUROGRAM_PORT=47900 bash`.

</details>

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
| `NEUROGRAM_NAME` | Name, den die Programme anzeigen | `Team` |
| `NEUROGRAM_MODELL` | Suchmodell aus dem Katalog; leer = nur Wortsuche | `multilingual-e5-small` |
| `NEUROGRAM_PORT` | Port im Container | `47800` |

Alle Daten liegen im Volume `neurogram-daten` (Wissensdatei, Zugänge, Suchmodell, Protokoll).

### Von Hand

Die Dateien `ngr-….tar.gz` für Linux und macOS hängen an jeder [Version](https://github.com/2ndSky95/neurogram/releases): entpacken und `NEUROGRAM_DATEN=<ordner> ./ngr server --name Zuhause` starten. Unter Windows geht dasselbe mit der `ngr.exe` aus dem Programmordner.

### Zugänge und Rollen

Jedes Gerät und jede Person bekommt einen eigenen Schlüssel. Er wird genau einmal gezeigt; der Server speichert nur seinen Fingerabdruck. Am einfachsten geht es über das Menü, auf Linux und Mac auch direkt:

```bash
sudo neurogram-server neu laptop schreiben    # mit Docker: docker compose exec neurogram ngr access add laptop write
sudo neurogram-server liste
sudo neurogram-server weg laptop
```

| Rolle | Darf |
|---|---|
| `read` (lesen) | suchen und lesen |
| `write` (schreiben) | zusätzlich Notizen anlegen, ändern, löschen und von einem Gerät hochladen |
| `manage` (verwalten) | zusätzlich Kernregeln setzen, neu einlesen, Einträge zurücknehmen |

Wer etwas geschrieben hat, legt der Server anhand des Schlüssels fest, nicht die Anfrage.

### Programm verbinden

Im Programm unter *Einstellungen → Erweitert → Server* zuerst *Meine Geräte* oder *Team* wählen, dann Adresse und Schlüssel eintragen und auf *Verbindung prüfen* klicken. Danach lässt sich einstellen, wie viele Treffer vom Server dazukommen und ob dort geschrieben wird.

### https

Der Server spricht http. Für den Zugriff von außerhalb des eigenen Netzes gehört ein Reverse-Proxy mit https davor, zum Beispiel [Caddy](https://caddyserver.com):

```text
wissen.example.de {
    reverse_proxy 127.0.0.1:47800
}
```

### Sicherung

Zu sichern ist der Datenordner (siehe *Was dabei eingerichtet wird*, mit Docker `/daten` im Container). Für eine saubere Kopie den Server vorher kurz anhalten, mit Docker zum Beispiel `docker compose stop`, Ordner kopieren, `docker compose start`.

## Wissen in der Datenbank statt in Markdown

Standard ist: Der Notiz-Ordner ist das Original, Neurogram liest nur. Unter *Einstellungen → Quellen → Erweitert* lässt sich das umdrehen. Ein Fenster erklärt vorher jeden Schritt.

| | Notiz-Ordner (Standard) | Datenbank |
|---|---|---|
| Original | die Markdown-Dateien | die Wissensdatei `.ng` |
| Die KI schreibt | nur eigene Notizen | jede Notiz, direkt und gezielt (`change`) |
| Token beim Schreiben | ganze Datei lesen und schreiben | nur die geänderte Stelle |
| Markdown-Dateien | werden laufend eingelesen | bleiben unberührt liegen, werden nicht mehr gelesen |

- **Zurück geht jederzeit:** Beim Zurückstellen schreibt Neurogram auf Wunsch alle geänderten Notizen in den Ordner zurück.
- **Als Markdown ausgeben:** Der ganze Bestand lässt sich jederzeit in einen Ordner schreiben, etwa als Sicherung oder für Obsidian.
- **Regeldateien (`CLAUDE.md`, `AGENTS.md`, `GEMINI.md`):** *Regeln übernehmen* (unter *Kern* und *KI-Werkzeuge*) liest deine Anweisungsdateien vollständig: Listen mit Unterpunkten, Absätze, Tabellen und Code-Blöcke. Kurze, allgemeine Regeln werden für den Kern vorgeschlagen, alles andere wird zur Notiz und taucht auf, wenn das Thema kommt; Regeln, die in mehreren Dateien stehen, werden zusammengelegt. Jede Zeile lässt sich vor dem Übernehmen umstellen. Danach steht in jeder Datei nur noch eine kurze Anweisung, wie die KI das Gedächtnis benutzt; das Original bleibt daneben als `.old` erhalten. *Zurückholen* stellt es wieder her. Die Datei eines Werkzeugs, das nicht mit Neurogram verbunden ist, bleibt, wie sie ist.

<p align="center"><img src="docs/bilder/regeln.png" width="820" alt="Regeln übernehmen"></p>

## Befehlszeile

Bis Version 0.6.6 hießen die Befehle deutsch (`ngr verbinden`, `ngr zugang neu` …). Sie funktionieren weiter.

```text
ngr status                                       Zustand des Dienstes
ngr search "frage"                               Suche testen
ngr index [--full]                               Einlesen anstoßen (--full: komplett neu)
ngr set notes=D:\Notizen                         Einstellung ändern
ngr set power=quiet                              wie viel es rechnen darf: quiet, brief oder full
ngr model <name> [--download]                    Ein Suchmodell laden und prüfen
ngr catalog                                      Namen aller ladbaren Modelle
ngr connect [werkzeug] [--hooks] [--note]        KI-Werkzeuge zeigen oder eines verbinden
ngr disconnect <werkzeug>                        Eintrag wieder herausnehmen
ngr claude on|off                                Claude-Code-Anbindung an- oder abmelden
ngr server [--port 47800] [--name Zuhause] [--data <ordner>]   Server starten
ngr access add <name> <rolle> | list | remove <name>
ngr stop                                         beenden: Dienst und Fenster, bis Neurogram wieder geöffnet wird
ngr cleanup [--knowledge]                        vor dem Entfernen: alles zurücksetzen (--knowledge: auch die Wissensdatei löschen)
```

## Leistung

**Version 0.7.0: Arbeit je Nachricht.** Gemessen am 22.12.2026 unter Linux auf einem Prozessor mit 4 Kernen, ohne Grafikkarte, mit BGE-M3. Gleicher erfundener Datenbestand wie unten (96.032 Abschnitte), 50 Fragen mit genauer Antwort. *Vorher* ist der Entwicklungsstand direkt vor dieser Änderung; *Voll* arbeitet weiter so.

| Kennzahl | Vorher | Leise (neuer Standard) |
|---|---|---|
| Rechenzeit des Prozessors je Nachricht | 3,1 s | 0,24 s |
| Dabei beschäftigte Kerne | 3,9 von 4 | 1,9 von 4 |
| Antwortzeit je Nachricht | 0,8 s | 0,13 s |
| Genaue Antwort von selbst eingeblendet | 42 / 50 | 40 / 50 |
| Genaue Antwort mit dem Werkzeug `recall` | 48 / 50 | 48 / 50 |
| Eingeblendet bei passenden / unpassenden Nachrichten | 22 / 25, 0 / 20 | 20 / 25, 2 / 20 |

Mit den 156 Notizen allein sind es vorher 3,35 s und jetzt 0,05 s. Wie viel leiser eine Grafikkarte wird, ist noch nicht gemessen.

**Version 0.6.6 gegen 0.2, gleiche Testdaten.** Gemessen am 21.12.2026 unter Linux auf einem Prozessor mit 4 Kernen, mit BGE-M3 und Nachsortierer. Datenbestand: 156 erfundene Notizen und 1.833 erfundene Gespräche (96.032 Abschnitte).

| Kennzahl | 0.2 | 0.6.6 |
|---|---|---|
| Token je Suche mit `recall` | im Mittel 300 (166–416) | im Mittel 521 (347–739) |
| Treffer mit Text je Suche (Standard) | 3 | 5, dazu bis zu 3 kurze |
| Genaue Antwort im gelieferten Text, 20 Fragen | 14 / 20 | 19 / 20 |
| Dasselbe ohne Suchmodell (nur Wortsuche) | 13 / 20 | 14 / 20 |
| Token je Nachricht beim automatischen Einblenden | im Mittel 123 (54–180) | im Mittel 126 (75–186) |
| Eingeblendet bei passenden / unpassenden Nachrichten | 11 / 15, 0 / 6 | 12 / 15, 0 / 6 |
| Antwortzeit je Suche (nur Prozessor) | 1,0 s | 0,94 s |

Token sind Zeichen geteilt durch 4, wie im Programm. Wie viele es im Alltag sind, hängt von der Länge der eigenen Notizen ab. Nachmessen: `python3 werkzeug/leistung/messen.py <Pfad zu ngr> --modelle <Ordner> --gespraeche 1833`.

**Ältere Messung mit 0.1 und 0.2.** Diese Werte stammen von Windows 11 mit RTX 2080 Ti und echten Daten (156 Notizen, 1.833 Gespräche, etwa 95.600 Abschnitte). Sie sind mit 0.6.6 nicht nachgemessen und mit der Tabelle oben nicht direkt vergleichbar.

| Kennzahl | Wert (0.1 / 0.2) |
|---|---|
| Antwortzeit pro Anfrage (Grafikkarte) | 0,74–1,19 s, meist 0,85 s |
| Antwortzeit pro Anfrage (nur Prozessor) | etwa 5,3 s |
| Treffergenauigkeit, 20 Praxisfragen mit exakter Antwort | 20 / 20 |
| Treffergenauigkeit ohne Suchmodell (nur Wortsuche) | 11 / 20 |
| Einblenden nur bei Bedarf: passende / unpassende Nachrichten | 14 / 15 eingeblendet, 0 / 6 eingeblendet |
| Erstes Einlesen mit allen Vektoren | etwa 19 min, einmalig |
| Grafikspeicher | etwa 2,2 GB |
| Notizen von der KI lesen lassen, zum Vergleich | etwa 7.000–45.000 Token, 17–19 s |

## Aus dem Quellcode bauen

**Programm (Windows).** Voraussetzungen: Rust (stable), Visual Studio Build Tools mit C++, Node.js und `cargo install tauri-cli`.

```text
cd app && cargo tauri build        # Dienst, Fenster und NSIS-Installer
node setup-huelle/bauen.js         # Installer-Oberfläche
```

**Dienst und Server (Linux, macOS).** Voraussetzung: Rust (stable).

```bash
cargo build --release -p neurogram-kern --no-default-features --features rechnen
bash werkzeug/server-test.sh target/release/ngr     # Selbsttest von Anfang bis Ende
```

**Programm (Linux, macOS).** Zusätzlich die [Tauri-Voraussetzungen](https://tauri.app/start/prerequisites/) und `cargo install tauri-cli`.

```bash
sh werkzeug/ngr-bauen.sh           # baut den Dienst und legt ihn für das Paket bereit
cd app && cargo tauri build        # .deb und .rpm, auf macOS .dmg
```

Jeder Stand auf `main` wird automatisch gebaut und getestet: der Dienst für Linux (x86_64, ARM64) und macOS, das Docker-Abbild und das Programm für Linux und macOS ([Bau](https://github.com/2ndSky95/neurogram/actions/workflows/bau.yml)).

| Ordner | Inhalt |
|---|---|
| `kern/` | Dienst, Suche, Einlesen, Server, Anbindung der KI-Werkzeuge (`ngr`) |
| `app/` | Fenster (Tauri): Einstellungen, Reader, Grafik, Live-Hintergrund |
| `setup-huelle/` | Oberfläche des Installers |
| `server/` | Einrichten des Servers: Skript für Linux und macOS, Setup für Windows |
| `werkzeug/` | Modell-Export, Server-Selbsttest, Leistungsmessung, Bau-Helfer für Linux und macOS |

## Datenschutz

- Standard: Alles wird lokal verarbeitet. Es gibt kein Konto, und nichts von deinem Wissen geht an Dritte.
- **Online-Suchmodell** (nur wenn gewählt): Texte und Fragen gehen an den gewählten Anbieter.
- **Server** (nur wenn verbunden): Fragen gehen an den eigenen Server. Als *Team* wird das eigene Wissen nie hochgeladen, und geschrieben wird dort nur auf ausdrücklichen Wunsch. Als *Meine Geräte* landet Gemerktes dort; Notizen nur, wenn man sie hochlädt.
- **KI-Werkzeuge:** Neurogram trägt in deren Einstellungen nur den eigenen Eintrag ein und lässt eine Datei unberührt, die es nicht sicher lesen kann.
- **Lernen:** Das Übernehmen von Wünschen und Korrekturen läuft ohne KI auf dem Rechner. Lernen mit einem Schreiber (nur wenn gewählt) nutzt das Claude- oder Codex-Konto des Benutzers, ein Modell, das Neurogram auf diesem Rechner startet, oder eine selbst gewählte Adresse.
- Zugangsschlüssel werden unter Windows mit dem Windows-Konto verschlüsselt gespeichert, auf Linux und macOS in der eigenen Einstellungsdatei.
- **Updates** (abschaltbar unter *Allgemein*): Bei jedem Öffnen der Einstellungen, und einmal nach einem Start ohne Fenster, fragt Neurogram bei `api.github.com` nach der neuesten Version. Übertragen werden nur Name und Version des Programms; GitHub sieht dabei wie bei jedem Download deine IP-Adresse. Installiert wird nichts ohne Klick. Genauso kommt einmal am Tag von `raw.githubusercontent.com` die neueste Liste der Modelle und Spiele.
- **Spiele erkennen** (Windows, abschaltbar unter *Schnelleinstellungen*): Einmal in der Woche lädt Neurogram die Liste der Spiele, die Discord kennt, direkt von `discord.com`. Discord sieht dabei deine IP-Adresse; welche Spiele du hast oder spielst, wird nicht übertragen. Ein Discord-Konto ist nicht nötig.
- Der Desktop-Hintergrund zeigt keine Notiznamen oder Inhalte.

## Lizenz

Neurogram steht unter der [MIT-Lizenz](LICENSE).

Die Suchmodelle gehören ihren Herstellern und werden erst beim Auswählen von [Hugging Face](https://huggingface.co) geladen: BAAI (MIT, Apache 2.0), Alibaba (Apache 2.0), Snowflake (Apache 2.0), IBM (Apache 2.0), Microsoft (MIT), MinishLab (MIT), Google (Gemma-Nutzungsbedingungen).
