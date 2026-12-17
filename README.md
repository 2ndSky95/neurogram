<p align="center"><img src="app/icons/quelle/icon-1024.png" width="112" alt="Neurogram"></p>

# Neurogram

**Lokales Langzeitgedächtnis für [Claude Code](https://claude.com/claude-code), gemacht für große Obsidian-Tresore, viele Markdown-Dateien und alte Chats.**

Claude vergisst nach jedem Chat alles. Die übliche Lösung: Notizen in einen Ordner legen und Claude sagen „lies erst die Notizen“. Das funktioniert, wird aber mit jeder Notiz langsamer und teurer, denn Claude liest ganze Dateien, um einen einzigen Satz zu finden.

Neurogram dreht das um: **Claude bekommt zu jeder Frage automatisch nur die passenden Stellen**, aus allen Notizen und allen alten Gesprächen. Das dauert unter einer Sekunde, und alles bleibt auf dem eigenen PC.

> **Frühe Version (0.2).** Ich arbeite weiter daran. Die Idee anschauen und ausprobieren ist ausdrücklich erwünscht.

## Auf einen Blick

| | |
|---|---|
| **Läuft lokal** | kein Konto, keine Cloud, kein Server, keine API-Kosten |
| **Liest, was schon da ist** | Obsidian-Tresor oder ein beliebiger Markdown-Ordner, Claude-Code-Verläufe, claude.ai-Export |
| **Blendet automatisch ein** | ein Claude-Code-Hook gibt jeder Nachricht die passenden Stellen mit, ca. 400 Token |
| **Werkzeuge für Claude** | `erinnern`, `bauteil`, `verbindungen`, `neu_einlesen` (MCP) |
| **Sucht nach Bedeutung** | Bedeutungssuche (bge-m3) + Wortsuche (SQLite FTS5) + Nachsortieren (bge-reranker) |
| **Schützt Geheimnisse** | Passwörter, Schlüssel und Token werden beim Einlesen entfernt |
| **Zeigt sich als Netz** | als Grafik-Fenster und als Live-Hintergrund auf dem Desktop |

## Die Fenster

Jedes Fenster hat einen eigenen Eintrag im Startmenü, das Programm selbst sitzt leise im Infobereich.

| Fenster | Wofür |
|---|---|
| **Einstellungen** | Beim ersten Start ein Assistent, danach alles Weitere: Notiz-Ordner, Suchmodell wählen oder ein eigenes einbinden, wie viel Claude eingeblendet bekommt, Kern, Lernen und Übersichtskarten. |
| **Reader** | Nur zum Lesen, ähnlich wie Obsidian: Notizen und alte Chats durchblättern, durchsuchen, Links folgen. |
| **Grafik** | Das Gedächtnis als Netz aus Neuronen. Jede Datei ist ein Punkt, jeder Link eine Verbindung. |
| **Live-Hintergrund** | Dasselbe Netz als Desktop-Hintergrund, auf einem oder allen Monitoren, transparent oder mit eigenem Bild. Einschalten per Rechtsklick im Grafik-Fenster, ausschalten auch über das Symbol im Infobereich. |

### Die Grafik

- **Aufbau wie ein Gehirn:** Die Startseite sitzt in der Mitte, jeder Bereich (Ordner) bildet eine eigene lockere Wolke. Große und viel genutzte Notizen sind größer.
- **Nichts hängt lose herum:** Dateien ohne Links werden über ihre Bedeutung mit den zwei ähnlichsten Notizen verbunden.
- **Änderungen sieht man:** Liest Claude eine Notiz, kommt eine neue hinzu oder wird eine gelöscht, feuert genau dieses Neuron. Es blitzt auf, Ringe breiten sich aus, und über jede direkte Verbindung läuft ein Signal zum Nachbarn. Der Rest des Netzes bleibt ruhig.
- **Ruhig im Alltag:** Ohne Änderungen atmet das Netz nur leicht. Die Maus zieht das nächste Neuron sanft an, Verbindungen biegen sich ein wenig mit und gleiten zurück.
- **Privat auf dem Desktop:** Der Hintergrund zeigt keine Namen und keinen Hovertext. Namen gibt es nur im Grafik-Fenster.

## Vorher / nachher

Mein Alltag vorher: ein Obsidian-Tresor als Gedächtnis. Bei jeder Aufgabe liest Claude die Startseite und die Regeln, dann durchsucht ein Helfer die passenden Notizen.

| | Vorher: Obsidian-Tresor lesen | Nachher: Neurogram |
|---|---|---|
| Token pro Frage fürs Erinnern | ca. 7.000 (Grundnotizen) + ca. 38.000 (Such-Helfer) | **ca. 400–750** |
| Wartezeit | 17–19 s | **unter 1 s** |
| Was gefunden wird | was der Helfer zufällig öffnet | alle Notizen **und** alle alten Gespräche |
| Alte Chats | praktisch nie | über 1.800 Gespräche durchsuchbar |
| Muss Claude daran denken? | ja, steht als Regel in CLAUDE.md | nein, kommt automatisch mit |

Das sind rund **50–100× weniger Token**. Die Notizen bleiben dabei unverändert: Obsidian funktioniert weiter wie vorher, Neurogram liest nur.

## Selbst gemessen

Alle Werte stammen von meinem eigenen PC (RTX 2080 Ti, Windows 11) und meinen echten Daten, nicht von einem Hersteller und nicht aus einem künstlichen Benchmark.

**Meine Daten:** 156 Obsidian-Notizen und 1.833 alte Gespräche (claude.ai-Export und Claude-Code-Verläufe). Daraus werden rund 95.600 durchsuchbare Abschnitte, die Datenbank ist etwa 720 MB groß.

### Test 1: 20 echte Fragen, die genaue Antwort muss im Text stehen

Es zählt nur, ob die gesuchte Angabe (eine IP, ein Name, eine Regel) wirklich im eingeblendeten Text steht, nicht nur „ungefähr passend“.

| Version | richtig | Token | Zeit pro Frage |
|---|---|---|---|
| Erster Prototyp (Python) | 17 / 20 | ca. 500 | ca. 0,6 s |
| Python, verbessert | 20 / 20 | ca. 440 | 1,4–1,8 s |
| Neurogram 0.1 (Rust), Grafikkarte | 20 / 20 | ca. 440 | 0,84–0,95 s |
| **Neurogram 0.2, bge-m3 + Nachsortieren, Grafikkarte** | **20 / 20** | **ca. 390** | **0,74–1,19 s (meist 0,85 s)** |
| Neurogram, nur Prozessor | 19 / 20 | ca. 440 | ca. 5,3 s |
| Neurogram 0.2, ohne Suchmodell (nur Wortsuche) | 11 / 20 | ca. 400 | ca. 0,1 s |

Ohne Suchmodell findet Neurogram nur Stellen, in denen die Wörter der Frage vorkommen. Das Suchmodell vergleicht die Bedeutung und findet auch Stellen, die mit anderen Worten aufgeschrieben sind.

### Test 2: alt gegen neu mit echten Claude-Helfern

Zwei Helfer bekamen dieselben 7 Fragen aus meinem Alltag (Server, Regeln, alte Projekte, ein Chat von vor Jahren). Der eine suchte im Obsidian-Tresor, der andere fragte Neurogram.

| Lauf | richtig | Token | Zeit |
|---|---|---|---|
| Obsidian-Tresor, allgemeiner Helfer | 6½ / 7 | 120.501 | 19,3 s |
| Obsidian-Tresor, spezieller Such-Helfer | 6½ / 7 | 38.173 | 17,5 s |
| **Neurogram** | **7 / 7**, fand sogar zwei Widersprüche in den Notizen | 61.835 | 18,9 s |

Ein Helfer bringt selbst viel Grundballast mit. Im Alltag braucht Neurogram aber **gar keinen Helfer**, das automatische Einblenden kostet nur ein paar hundert Token.

### Test 3: Blendet es nur ein, wenn es passt?

| Art der Nachricht | eingeblendet |
|---|---|
| 15 Fragen, zu denen es Notizen gibt | 14 / 15 |
| 6 Nachrichten ohne passendes Wissen (Smalltalk usw.) | 0 / 6 |

### Weitere Messwerte

| | |
|---|---|
| Erstes Einlesen mit allen Vektoren (ca. 90.000 Abschnitte, Grafikkarte) | ca. 19 min, einmalig |
| Abgleich, wenn nichts geändert wurde | unter 1 s |
| Neue oder geänderte Notiz übernehmen | ca. 1 s, automatisch innerhalb 1 Minute |
| Grafikspeicher | ca. 2,2 GB |
| Installer | 22 MB (+ ca. 2,3 GB Suchmodelle, werden beim Einrichten geladen) |

## Was drin ist und woher die Ideen kommen

Es gibt bekannte Gedächtnis-Programme für KI. Neurogram übernimmt Ideen daraus, läuft aber komplett lokal, ohne Konto, ohne Cloud und ohne zusätzliche KI-Kosten.

| Idee | Vorbild | In Neurogram |
|---|---|---|
| Markdown/Obsidian bleibt die Quelle, `[[Links]]` werden zu Verbindungen | **Basic Memory** | ✅ drin (nur lesend) |
| Gedächtnis als MCP-Werkzeuge für Claude | **Basic Memory** | ✅ `erinnern`, `bauteil`, `verbindungen`, `neu_einlesen` |
| Passende Erinnerungen automatisch zu jeder Nachricht | **mem0** | ✅ per Claude-Code-Hook |
| Bedeutungssuche + Wortsuche + Nachsortieren | **Zep** | ✅ bge-m3, SQLite FTS5, bge-reranker |
| Wissensnetz aus Dingen und Verbindungen | **Zep** | ✅ Grundgerüst: Dinge, Verbindungen, feste Angaben wie IPs |
| Fakten mit Zeit („gültig seit / bis“) | **Zep** | 🔧 Verbindungen tragen „gültig ab“, das automatische Ablösen alter Fakten fehlt noch |
| Alte Gespräche als Gedächtnis | **Letta** | ✅ alle Claude-Code- und claude.ai-Gespräche |
| Kleiner Kern immer im Kopf, Archiv auf Abruf | **Letta** | ✅ Kern wird bei jedem Chat-Start mitgegeben, Größe einstellbar |
| Fakten aus Chats herausziehen und pflegen | **mem0** | ✅ wahlweise mit Claude (Haiku) oder einem lokalen Modell (Ollama, LM Studio), jede Änderung lässt sich zurücknehmen |
| Häufig genutzte Erinnerungen steigen im Rang | **mem0 / Zep** | ✅ abschaltbar |
| Verdichten zu kleinen Übersichtskarten | **Letta / Zep** | ✅ sobald Claude eine Weile ruht (der PC ist nachts oft aus) |
| Datenbank als eigentlicher Speicher, ganz ohne Markdown-Dateien | – | 🔜 geplant |

✅ drin · 🔧 teilweise · 🔜 geplant. Lernen und Verdichten sind standardmäßig aus und werden im Einstellungsfenster eingeschaltet.

## Installation (Windows)

1. `Neurogram-Installer-x.y.z.exe` aus den [Releases](../../releases) laden und starten.
2. Neurogram wird für alle Benutzer nach `C:\Program Files\Neurogram` installiert. Jeder Benutzer hat trotzdem sein eigenes Gedächtnis.
3. Beim ersten Start zeigt der Assistent eine Liste mit allem, was eingerichtet wird, mit Ort und Größe. Jeden Punkt kannst du einzeln an- oder abwählen:

| Teil | Ort |
|---|---|
| Programm | `C:\Program Files\Neurogram` |
| Suchmodelle (ca. 2,3 GB, für alle Benutzer gemeinsam) | `%PROGRAMDATA%\Neurogram\modelle` |
| Notizen-Ordner (z. B. Obsidian-Tresor, wird nur gelesen) | frei wählbar oder keiner |
| Datenbank (pro Benutzer) | `%LOCALAPPDATA%\Neurogram\neurogram.db` |
| Anbindung an Claude Code (Hook + MCP-Werkzeuge) | `~/.claude/settings.json`, `claude mcp` |
| Autostart im Infobereich | Windows-Anmeldung |

**Deinstallieren** entfernt Hook, Werkzeuge und Autostart wieder. Deine Datenbank bleibt erhalten.

Grafikkarten von NVIDIA, AMD und Intel werden über DirectML genutzt. Ohne Grafikkarte läuft Neurogram auf dem Prozessor, dann dauert eine Antwort etwa 5 s statt unter 1 s.

## Befehlszeile

```
ngr status                 Zustand des Dienstes
ngr suche "frage"          Suche testen
ngr einlesen [--neu]       Einlesen anstoßen
ngr einstellen notizen=D:\Notizen
ngr claude ein|aus         Hook und Werkzeuge an- oder abmelden
ngr beenden                Dienst und Fenster beenden (z. B. vor einem Update)
```

## Selbst bauen

Voraussetzungen: Rust, Visual Studio Build Tools (C++), Node.js und `cargo install tauri-cli`.

```
cargo build --release              # ngr.exe (Dienst, Hook, MCP)
cd app && cargo tauri build        # Fenster + NSIS-Installer
node setup-huelle/bauen.js         # eigene Installer-Oberfläche drumherum
```

Die Suchmodelle erzeugt `werkzeug/onnx_export.py` aus den Originalen auf Hugging Face. Das Icon entsteht aus `app/icons/quelle/icon.py`.

## Lizenz

MIT. Die Suchmodelle stammen von BAAI: [bge-m3](https://huggingface.co/BAAI/bge-m3) (MIT) und [bge-reranker-v2-m3](https://huggingface.co/BAAI/bge-reranker-v2-m3) (Apache 2.0).
