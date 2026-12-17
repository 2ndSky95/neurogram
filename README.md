# Neurogram

**Lokales Langzeitgedächtnis für [Claude Code](https://claude.com/claude-code), gemacht für große Obsidian-Tresore und viele Markdown-Dateien.**

Claude vergisst nach jedem Chat alles. Die übliche Lösung: Notizen in einen Ordner legen und Claude sagen „lies erst die Notizen“. Das funktioniert, wird aber mit jeder Notiz langsamer und teurer. Claude liest ganze Dateien, um einen einzigen Satz zu finden.

Neurogram dreht das um: **Claude bekommt zu jeder Frage automatisch nur die 3 passenden Stellen**, aus allen Notizen und allen alten Gesprächen. Das dauert etwa eine Sekunde, alles bleibt auf dem eigenen PC.

> **Frühe Version.** Ich feile weiter daran. Die Idee anschauen und ausprobieren ist ausdrücklich erwünscht.

Neurogram besteht aus drei Fenstern, jedes hat einen eigenen Eintrag im Startmenü:

| Fenster | Wofür |
|---|---|
| **Neurogram Einstellungen** | Beim ersten Start ein Assistent, danach alle Einstellungen: Suchmodell wählen, laden oder ein eigenes einbinden, wie lange das Modell im Speicher bleibt, wie viel Claude eingeblendet bekommt, Kern, Lernen und Übersichtskarten. |
| **Neurogram Reader** | Nur zum Lesen, ähnlich wie Obsidian: Notizen und alte Chats durchblättern, durchsuchen, Links folgen. |
| **Neurogram Grafik** | Das Gedächtnis als Netz. Zeigt, wie es Monat für Monat wächst und was Claude am häufigsten nutzt. |

## Vorher / nachher

Mein Alltag vorher: ein Obsidian-Tresor als Gedächtnis. Bei jeder Aufgabe liest Claude die Startseite und die Regeln, dann durchsucht ein Helfer die passenden Notizen.

| | Vorher: Obsidian-Tresor lesen | Nachher: Neurogram |
|---|---|---|
| Token pro Frage fürs Erinnern | ca. 7.000 (Grundnotizen) + ca. 38.000 (Such-Helfer) | **ca. 440** |
| Wartezeit | 17–19 s | **ca. 1 s** |
| Was gefunden wird | was der Helfer zufällig öffnet | alle Notizen **und** alle alten Gespräche |
| Alte Chats | praktisch nie | ca. 1.800 Gespräche durchsuchbar |
| Muss Claude daran denken? | ja, steht als Regel in CLAUDE.md | nein, kommt automatisch mit |

Das sind rund **100× weniger Token** und **15× schneller**. Die Notizen bleiben dabei unverändert: Obsidian funktioniert weiter wie vorher, Neurogram liest nur.

## Selbst gemessen

Alle Werte stammen von meinem eigenen PC (RTX 2080 Ti, Windows 11) und meinen echten Daten. Sie sind nicht von einem Hersteller übernommen und auch kein künstlicher Benchmark.

**Meine Daten:** 156 Obsidian-Notizen, 1.831 alte Gespräche (claude.ai-Export und Claude-Code-Verläufe, zusammen ca. 2,6 GB). Daraus werden 95.455 durchsuchbare Abschnitte, die Datenbank ist 607 MB groß.

### Test 1: 20 echte Fragen, die genaue Antwort muss im Text stehen

Es zählt nur, ob die gesuchte Angabe (eine IP, ein Name, eine Regel) wirklich im eingeblendeten Text steht, nicht nur „ungefähr passend“.

| Version | richtig | Token | Zeit pro Frage |
|---|---|---|---|
| Erster Prototyp (Python) | 17 / 20 | ca. 500 | ca. 0,6 s |
| Python, verbessert | 20 / 20 | ca. 440 | 1,4–1,8 s |
| Neurogram 0.1 (Rust), Grafikkarte | 20 / 20 | ca. 440 | 0,84–0,95 s |
| **Neurogram 0.2, BGE-M3 + Nachsortieren, Grafikkarte** | **20 / 20** | **ca. 390** | **0,74–1,19 s (meist 0,85 s)** |
| Neurogram, nur Prozessor | 19 / 20 | ca. 440 | ca. 5,3 s |
| Neurogram 0.2, ohne Suchmodell (nur Wortsuche) | 11 / 20 | ca. 400 | ca. 0,1 s |

Ohne Suchmodell findet Neurogram nur Stellen, in denen die Wörter der Frage vorkommen. Ist die Antwort mit anderen Worten aufgeschrieben, geht sie verloren. Das Suchmodell vergleicht die Bedeutung und findet solche Stellen trotzdem.

### Test 2: alt gegen neu mit echten Claude-Helfern

Zwei Helfer bekamen dieselben 7 Fragen aus meinem Alltag (Server, Regeln, alte Projekte, ein Chat von vor Jahren). Der eine suchte im Obsidian-Tresor, der andere fragte Neurogram.

| Lauf | richtig | Token | Zeit |
|---|---|---|---|
| Obsidian-Tresor, allgemeiner Helfer | 6½ / 7 | 120.501 | 19,3 s |
| Obsidian-Tresor, spezieller Such-Helfer | 6½ / 7 | 38.173 | 17,5 s |
| **Neurogram** | **7 / 7**, fand sogar zwei Widersprüche in den Notizen | 61.835 | 18,9 s |

Ein Helfer bringt selbst viel Grundballast mit. Im Alltag braucht Neurogram aber **gar keinen Helfer**, das automatische Einblenden kostet ca. 440 Token.

### Test 3: Blendet es nur ein, wenn es passt?

| Art der Nachricht | eingeblendet |
|---|---|
| 15 Fragen, zu denen es Notizen gibt | 14 / 15 |
| 6 Nachrichten ohne passendes Wissen (Smalltalk usw.) | 0 / 6 |

### Weitere Messwerte

| | |
|---|---|
| Erstes Einlesen (alles) | ca. 2,5 min |
| Abgleich, wenn nichts geändert wurde | 0,5 s |
| Änderungen an Notizen werden übernommen | innerhalb 1 Minute |
| Grafikspeicher | ca. 2,2 GB |
| Programm / Installer | 46 MB / 20 MB (+ 2,3 GB Suchmodelle) |

## Was drin ist und woher die Ideen kommen

Es gibt bekannte Gedächtnis-Programme für KI. Neurogram übernimmt Ideen daraus, läuft aber komplett lokal, ohne Konto, ohne Cloud und ohne zusätzliche KI-Kosten.

| Idee | Vorbild | In Neurogram |
|---|---|---|
| Markdown/Obsidian bleibt die Quelle, `[[Links]]` werden zu Verbindungen | **Basic Memory** | ✅ drin (nur lesend) |
| Gedächtnis als MCP-Werkzeuge für Claude | **Basic Memory** | ✅ `erinnern`, `bauteil`, `verbindungen`, `neu_einlesen` |
| Passende Erinnerungen automatisch zu jeder Nachricht | **mem0** (Suche vor jeder Antwort) | ✅ drin, per Claude-Code-Hook |
| Bedeutungssuche + Wortsuche + Nachsortieren | **Zep** (hybride Suche) | ✅ drin (bge-m3, SQLite FTS5, bge-reranker) |
| Wissensnetz aus Dingen und Verbindungen | **Zep** (Knowledge Graph) | ✅ Grundgerüst: Dinge, Verbindungen, feste Angaben wie IPs |
| Fakten mit Zeit („gültig seit / bis“) | **Zep** | 🔧 teilweise: Verbindungen und Angaben tragen „gültig ab“, das automatische Ablösen alter Fakten fehlt noch |
| Alte Gespräche als Gedächtnis | **Letta** (Archiv-Gedächtnis) | ✅ alle Claude-Code- und claude.ai-Gespräche |
| Kleiner Kern immer im Kopf, Archiv auf Abruf | **Letta** | ✅ Kern wird bei jedem Chat-Start mitgegeben, Größe einstellbar |
| Fakten aus Chats selbst herausziehen und pflegen | **mem0** | ✅ wahlweise mit Claude (Haiku) oder einem lokalen Modell (Ollama, LM Studio), jede Änderung lässt sich zurücknehmen |
| Häufig genutzte Erinnerungen steigen im Rang | **mem0 / Zep** | ✅ abschaltbar |
| Verdichten zu kleinen Übersichtskarten | **Letta / Zep** | ✅ nicht nachts, sondern sobald Claude eine Weile ruht (der PC ist nachts oft aus) |

✅ drin · 🔧 teilweise · 🔜 geplant. Lernen und Verdichten sind standardmäßig aus und werden im Einstellungsfenster eingeschaltet.

**Was anders ist:**
- **Kein Server, kein Docker, keine API-Kosten.** mem0, Letta und Zep brauchen meist einen Server oder Cloud-Dienst und rufen für jede Erinnerung ein Sprachmodell auf. Neurogram rechnet lokal auf der Grafikkarte oder dem Prozessor.
- **Liest das vorhandene Wissen.** Man muss nichts neu eintippen: Obsidian-Tresor und alte Chats sind sofort durchsuchbar.
- **Passwörter und Schlüssel werden beim Einlesen herausgefiltert.**
- **Mehrere Benutzer an einem PC** haben jeweils ihr eigenes Gedächtnis, gesichert mit einem Zufallsschlüssel.

## Installation (Windows)

1. `Neurogram_x.y.z_x64-setup.exe` aus den [Releases](../../releases) laden und starten.
2. Wählen: **Nur für mich** (ohne Admin) oder **Für alle Benutzer**.
3. Beim ersten Start zeigt Neurogram eine Liste mit allem, was eingerichtet wird, mit Ort und Größe. Jeden Punkt kannst du einzeln an- oder abwählen:

| Teil | Ort |
|---|---|
| Programm | `%LOCALAPPDATA%\Programs\Neurogram` oder `Program Files` |
| Suchmodelle (ca. 2,3 GB, werden geladen, für alle Benutzer gemeinsam) | `%PROGRAMDATA%\Neurogram\modelle` |
| Notizen-Ordner (z. B. Obsidian-Tresor, wird nur gelesen) | frei wählbar oder keiner |
| Datenbank (pro Benutzer) | `%LOCALAPPDATA%\Neurogram\neurogram.db` |
| Anbindung an Claude Code (Hook + MCP-Werkzeuge) | `~/.claude/settings.json`, `claude mcp` |
| Autostart im Infobereich | Windows-Anmeldung |

**Deinstallieren** entfernt den Hook, die Werkzeuge und den Autostart wieder. Deine Datenbank bleibt erhalten.

Grafikkarten von NVIDIA, AMD und Intel werden über DirectML genutzt. Ohne Grafikkarte läuft Neurogram auf dem Prozessor, dann dauert eine Antwort etwa 5 s statt 1 s.

## Befehlszeile

```
ngr status                 Zustand des Dienstes
ngr suche "frage"          Suche testen
ngr einlesen [--neu]       Einlesen anstoßen
ngr einstellen notizen=D:\Notizen
ngr claude ein|aus         Hook und Werkzeuge an- oder abmelden
```

## Selbst bauen

Voraussetzungen: Rust, Visual Studio Build Tools (C++) und `cargo install tauri-cli`.

```
cargo build --release              # ngr.exe (Dienst, Hook, MCP)
cd app && cargo tauri build        # Fenster + Installer
```

Die Modelle erzeugt `werkzeug/onnx_export.py` aus den Originalen auf Hugging Face.

## Lizenz

MIT. Die Suchmodelle stammen von BAAI: [bge-m3](https://huggingface.co/BAAI/bge-m3) (MIT) und [bge-reranker-v2-m3](https://huggingface.co/BAAI/bge-reranker-v2-m3) (Apache 2.0).
