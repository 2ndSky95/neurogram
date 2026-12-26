// Test data for opening the windows in a normal browser (without the program). Not used inside Neurogram.
if (!window.__TAURI__) {
  const doks = [
    ["Infrastruktur/Backup.md", "Backup", "# Backup\n\nLäuft täglich um **3:00** auf [[Server 230]] und sichert alle Projekte nach [[NAS]].\n\n## Ablauf\n\n| Schritt | Wann | Ziel |\n|---|---|---|\n| Datenbanken | 3:00 | NAS /sicherung |\n| Dateien | 3:15 | NAS /dateien |\n\n## Befehl\n\n```bash\nrestic backup /srv --tag nacht\n```\n\n> [!note] Aufbewahrung\n> Es bleiben 7 tägliche, 4 wöchentliche und 6 monatliche Stände.\n\n- [x] Test-Wiederherstellung am 02.12.2026\n- [ ] Zweites Ziel einrichten"],
    ["Infrastruktur/Server 230.md", "Server 230", "# Server 230\n\nKleiner Server im Keller. Dienste: [[Backup]], [[Netzwerk]], Datenbank.\n\n- 64 GB RAM\n- 2 TB NVMe"],
    ["Infrastruktur/NAS.md", "NAS", "# NAS\n\nZiel für das [[Backup]]. 4 Platten, RAID 5."],
    ["Infrastruktur/Netzwerk.md", "Netzwerk", "# Netzwerk\n\nRouter, [[Server 230]], [[NAS]]. Gast-Netz getrennt."],
    ["Mathematik/Sternzeit.md", "Sternzeit", "# Sternzeit\n\nFormel: $\\theta = 280{,}46 + 360{,}9856 \\cdot d$\n\nGebraucht in [[Sternkarte]]."],
    ["Mathematik/RSA.md", "RSA", "# RSA\n\nSchlüssel mindestens **3072 Bit**. Siehe [[Primzahlen]]."],
    ["Mathematik/Primzahlen.md", "Primzahlen", "# Primzahlen\n\nMiller-Rabin für große Zahlen. Gebraucht in [[RSA]]."],
    ["Projekte/Sternkarte.md", "Sternkarte", "# Sternkarte\n\nWebseite mit drehbarer Karte. Nutzt [[Sternzeit]] und [[Webseite]]."],
    ["Projekte/Webseite.md", "Webseite", "# Webseite\n\nLäuft auf [[Server 230]]."],
    ["neurogram/Gemerkt/Backup-Zeit.md", "Backup-Zeit", "# Backup-Zeit\n\nBackup läuft seit 15.12.2026 um 3:00 statt 2:00."],
    ["neurogram/Übersicht/Infrastruktur.md", "Übersicht: Infrastruktur", "# Übersicht: Infrastruktur\n\nServer, Netz und Sicherung zu Hause.\n\n- [[Server 230]] trägt alle Dienste\n- [[Backup]] täglich 3:00 nach [[NAS]]\n\n*Stand 2026-12-16*"],
  ].map(([pfad, titel, inhalt], i) => ({ id: i + 1, pfad, titel, inhalt, art: "wissen", geaendert: `2026-${String(6 + (i % 6)).padStart(2, "0")}-${String(3 + i).padStart(2, "0")}`, genutzt: (i * 7) % 13 }));
  const links = [[1, 2], [1, 3], [2, 1], [2, 4], [3, 1], [4, 2], [4, 3], [5, 8], [6, 7], [7, 6], [8, 5], [8, 9], [9, 2], [11, 2], [11, 1], [11, 3]];
  // ?voll: every row in its fullest state (update found, backup on, long status texts),
  // the state anzeige-pruefen.js measures
  const VOLL = location.search.includes("voll");
  // ?update=aktuell|seite|neu|fehler|laedt: the update bar with one button, with two (nothing to install here), with
  // three, without GitHub, and in the middle of a download
  const UPD = new URLSearchParams(location.search).get("update") || (VOLL ? "neu" : "");
  const updStand = () => ({ hier: "0.7.1", dort: UPD === "aktuell" ? "0.7.1" : "0.7.2", neu: UPD !== "aktuell", datei: UPD === "seite" || UPD === "aktuell" ? null : { name: "Neurogram-Installer-0.7.2.exe", groesse: 24000000 }, zeit: "2026-12-26 18:00" });
  // ?spiel: a game is open and the memory was given back; ?spiel=belegt: it is still held
  const SPIEL = location.search.includes("spiel") && (location.search.includes("spiel=belegt") ? "belegt" : "frei");
  const lernmodelle = [
    { name: "qwen3.5-4b", titel: "Qwen 3.5 4B", hersteller: "Alibaba", lizenz: "Apache 2.0", text: "Der gute Mittelweg für die meisten Rechner.", laden_mb: 2740, speicher_mb: 4000, da: VOLL },
    { name: "qwen3.5-9b", titel: "Qwen 3.5 9B", hersteller: "Alibaba", lizenz: "Apache 2.0", text: "Am gründlichsten. Für Rechner mit einer großen Grafikkarte.", laden_mb: 5680, speicher_mb: 7300, da: false }];
  let frei = SPIEL === "frei";
  // ?ki=codex or ?ki=claude: only this assistant is on the machine
  const NUR = new URLSearchParams(location.search).get("ki");
  const KIS = [{ id: "claude", programm: "Claude Code", name: "Claude", firma: "Anthropic", da: NUR !== "codex" }, { id: "codex", programm: "Codex", name: "Codex", firma: "OpenAI", da: NUR !== "claude" }];
  const WER = NUR === "codex" ? "codex" : "claude", ANMELDEN = { stand: 0 };
  const einst = { updates: true, notizen: "C:\\Users\\Anna\\Dokumente\\Notizen", verlaeufe: true, verlaeufe_codex: NUR === "codex" || location.search.includes("gelernt"), claude: NUR !== "codex", autostart: location.hash !== "#neu", symbol_klick: "haupt", grafikkarte: true, suchmodell: "bge-m3", nachsortieren: true, leistung: VOLL ? "voll" : "leise", modell_laden: location.hash === "#neu" ? "start" : "werkzeug", halten_werkzeug: true, frei_vollbild: true, spiel_hinweis: true, spiele_discord: true, frei_programme: "", sortierer: "bge-reranker-v2-m3", such_anbieter: null, server: location.search.includes("team") ? { name: "Werkstatt", adresse: "https://wissen.werkstatt.example", schluessel: "dpapi:00", suchen: true, schreiben: false } : null, suche: { bedeutung: 1, breite: 60, kandidaten: 24, je_notiz: 2, chats: 0.8, neues: 0, stark: 0.6, karten: 5, nachbarn: 3, stichwort: 0, doppelt: 0.92, titel_mehr: 3, fakten: true, karten_bonus: 1, vermutet: "erster" }, einblenden_min_woerter: 3, werkzeug_anzahl: 5, werkzeug_zeichen: 600, kern_gelernt: true, kern_karte: true, kern_neu: true, merksaetze: true, lokal_schluessel: "", einblenden_ab: 0.3, wissen_ort: location.search.includes("indb") ? "datenbank" : "notizen", schreiber: { fakten: 5, strenge: "normal", arten: ["entscheidung", "einstellung", "pfad", "vorliebe", "korrektur"], lesen_zeichen: 40000, min_zeichen: 0, je_tag: 0, sprache: "", hinweis: "", stempel: false, karte_woerter: 180, karte_punkte: 8, karte_ab: 3, karte_hinweis: "", von_uhr: 0, bis_uhr: 0, temperatur: 0.2, rueckblick_tage: 30 }, modell_halten_min: 0, einblenden_anzahl: 3, einblenden_zeichen: 600, einblenden_sparsam: true, kern_an: true, kern_token: 1500, rang_nutzung: true, lernen: "aus", verdichten: "aus", helfer_claude: "haiku", helfer_codex: "sparsam", lern_modell: "qwen3.5-4b", lokal_adresse: "http://127.0.0.1:11434/v1", lokal_modell: "", ruhe_min: 10, eingerichtet: location.hash !== "#neu" };
  if (VOLL || location.search.includes("lernen")) einst.lernen = "eigen";
  if (VOLL) einst.sicherung_ordner = "D:\\Sicherungen\\Neurogram";
  const probeWz = [
    { id: "codex", name: "OpenAI Codex", da: true, verbunden: true, datei: "C:\\Users\\Anna\\.codex\\config.toml", hooks: true, hooks_an: true, hooks_warten: true, regeln: "AGENTS.md", regeln_an: false },
    { id: "gemini", name: "Gemini CLI", da: true, verbunden: false, datei: "C:\\Users\\Anna\\.gemini\\settings.json", hooks: true, hooks_an: false, regeln: "GEMINI.md", regeln_an: false },
    { id: "antigravity", name: "Google Antigravity", da: false, verbunden: false, datei: "C:\\Users\\Anna\\.gemini\\config\\mcp_config.json", hooks: false, hooks_an: false, regeln: null, regeln_an: false },
    { id: "cursor", name: "Cursor", da: true, verbunden: false, datei: "C:\\Users\\Anna\\.cursor\\mcp.json", hooks: false, hooks_an: false, regeln: null, regeln_an: false },
    { id: "grok", name: "Grok Build", da: false, verbunden: false, datei: "C:\\Users\\Anna\\.grok\\config.toml", hooks: false, hooks_an: false, regeln: null, regeln_an: false },
    { id: "copilot", name: "GitHub Copilot", da: false, verbunden: false, datei: "C:\\Users\\Anna\\.copilot\\mcp-config.json", hooks: false, hooks_an: false, regeln: null, regeln_an: false },
  ];
  if (NUR) for (const w of probeWz) w.da = w.id === NUR;
  if (location.hash === "#neu") for (const w of probeWz) Object.assign(w, { verbunden: false, hooks_an: false, hooks_warten: false });
  const gel = [
    { id: 6, zeit: "2026-12-19T22:10:00", art: "neu", pfad: "neurogram/Vorlieben/Antworten immer kurz.md", titel: "Antworten immer kurz", nachher: "# Antworten immer kurz\n\n> Ab jetzt bitte immer kurz antworten, ohne lange Einleitung.\n\nWörtlich übernommen.", herkunft: "Chat: Backup umstellen", zurueck: 0, sorte: "vorliebe", gewicht: 3, wie: "woertlich", kern: 0 },
    { id: 5, zeit: "2026-12-18T19:02:00", art: "neu", pfad: "neurogram/Korrekturen/Nicht Port 8080.md", titel: "Nicht Port 8080", nachher: "# Nicht Port 8080\n\n> Nein, das ist falsch: der Dienst läuft auf 8443, nicht auf 8080.", herkunft: "Chat: Netzwerk", zurueck: 0, sorte: "korrektur", gewicht: 3, wie: "woertlich", kern: 1 },
    { id: 4, zeit: "2026-12-17T10:12:00", art: "neu", pfad: "neurogram/Gemerkt/Backup-Zeit.md", titel: "Backup-Zeit", nachher: "# Backup-Zeit\n\nBackup läuft seit 15.12.2026 um 3:00.", herkunft: "Chat: Backup umstellen", zurueck: 0 },
    { id: 3, zeit: "2026-12-16T18:40:00", art: "karte", pfad: "neurogram/Übersicht/Infrastruktur.md", titel: "Übersicht: Infrastruktur", nachher: "…", herkunft: "Verdichten", zurueck: 0 },
    { id: 2, zeit: "2026-12-16T09:05:00", art: "geaendert", pfad: "neurogram/Gemerkt/RSA.md", titel: "RSA", nachher: "# RSA\n\nmindestens 3072 Bit", herkunft: "Claude", zurueck: 0 },
    { id: 1, zeit: "2026-12-14T21:30:00", art: "neu", pfad: "neurogram/Gemerkt/Kalender.md", titel: "Kalender", nachher: "…", herkunft: "Claude", zurueck: 1 },
  ];
  let kern = [{ id: 1, text: "Antworte auf Deutsch, kurz und ohne Fachwörter." }, { id: 2, text: "Server 230 ist der Hauptserver (64 GB RAM, Keller)." }, { id: 3, text: "Keine Passwörter in Notizen schreiben." }];
  // A large made-up network (about 400 notes in 9 areas) for the graph window.
  function vielesNetz() {
    const bereiche = ["Infrastruktur", "Projekte", "Mathematik", "Familie", "Musik", "Regeln", "Reisen", "Programme", "Ideen"];
    const knoten = [], kanten = [];
    let id = 1;
    for (const [bi, b] of bereiche.entries()) {
      const zahl = 20 + ((bi * 37) % 50);
      const start = id;
      for (let i = 0; i < zahl; i++, id++) {
        knoten.push({ id, name: `${b} ${i + 1}`, quelle: id, pfad: `${b}/${b} ${i + 1}.md`, datum: "2026-12-01", genutzt: (id * 7) % 9, zuletzt: null });
        if (i) kanten.push({ von: id, nach: start + Math.floor(Math.random() * i) });
        if (i > 3 && Math.random() < 0.6) kanten.push({ von: id, nach: start + Math.floor(Math.random() * i) });
      }
    }
    for (let i = 0; i < 45; i++) kanten.push({ von: 1 + Math.floor(Math.random() * (id - 1)), nach: 1 + Math.floor(Math.random() * (id - 1)) });
    return { knoten, kanten, chats: [] };
  }
  // Like a real vault: one big index note linked to most notes, a few small chains, some loners.
  function sternNetz() {
    const bereiche = ["HomeLab", "Projekte", "Regeln", "Ich", "Musik", "Reisen"];
    const knoten = [], kanten = [];
    for (let id = 1; id <= 170; id++) {
      const b = id === 1 ? "Start" : bereiche[id % bereiche.length];
      knoten.push({ id, name: id === 1 ? "Stichwortverzeichnis" : `${b} ${id}`, quelle: id, pfad: `${b}/${b} ${id}.md`, datum: "2026-12-01", genutzt: 0, zuletzt: null });
      if (id > 1 && id < 135) kanten.push({ von: 1, nach: id });
      if (id > 5 && id % 4 === 0) kanten.push({ von: id, nach: id - 3 });
    }
    return { knoten, kanten, chats: [] };
  }
  // Like the vault: Start -> area overviews -> notes -> sub-notes, plus an index linked to most.
  function baumNetz() {
    const knoten = [], kanten = [];
    let id = 0;
    const neu = (name, pfad) => { knoten.push({ id: ++id, name, quelle: id, pfad, datum: "2026-12-01", genutzt: (id * 5) % 7 === 0 ? 12 : 0, laenge: (id * 937) % 6000, zuletzt: null }); return id; };
    const start = neu("Start", "Start.md");
    const index = neu("Stichwortverzeichnis", "Stichwortverzeichnis.md");
    kanten.push({ von: start, nach: index });
    const bereiche = ["HomeLab", "Projekte", "Regeln", "Ich", "Musik", "Reisen", "Spiele"];
    bereiche.forEach((b, bi) => {
      const ueb = neu(`${b} Übersicht`, `${b}/${b}.md`);
      kanten.push({ von: start, nach: ueb });
      const zahl = 6 + (bi * 5) % 14;
      for (let i = 0; i < zahl; i++) {
        const n = neu(`${b} ${i + 1}`, `${b}/${b} ${i + 1}.md`);
        kanten.push({ von: ueb, nach: n });
        if (Math.random() < 0.7) kanten.push({ von: index, nach: n });
        const unter = (i * 7 + bi) % 4;
        for (let u = 0; u < unter; u++) { const m = neu(`${b} ${i + 1}.${u + 1}`, `${b}/${b} ${i + 1}.${u + 1}.md`); kanten.push({ von: n, nach: m }); }
      }
    });
    for (let i = 0; i < 8; i++) neu(`Lose ${i + 1}`, `${bereiche[i % 7]}/Lose ${i + 1}.md`);
    return { knoten, kanten, chats: [] };
  }
  // ?stoerung=anmelden|kontingent|fehlt|lokal|sonst|modell|server|dienst: how a problem looks
  let STOERUNG = new URLSearchParams(location.search).get("stoerung");
  if (["anmelden", "kontingent", "fehlt", "sonst"].includes(STOERUNG)) einst.lernen = WER;
  if (STOERUNG === "lokal") einst.lernen = "lokal";
  const stoerung = () => {
    const lernen = (art, text) => ({ helfer: "Fehler: " + text, helfer_fehler: { art, text, wer: WER, wartend: 3 } });
    switch (STOERUNG) {
      case "anmelden": return lernen("anmelden", WER === "codex" ? "Codex ist nicht angemeldet. Im Terminal „codex login“ eingeben." : "Claude Code ist nicht angemeldet. Im Terminal „claude“ starten und dort /login eingeben.");
      case "kontingent": return lernen("kontingent", (WER === "codex" ? "Das Codex" : "Das Claude") + "-Kontingent ist gerade aufgebraucht. Neurogram versucht es später wieder.");
      case "fehlt": return lernen("fehlt", (WER === "codex" ? "Codex" : "Claude Code") + " nicht gefunden");
      case "lokal": return lernen("lokal", "Das Sprachmodell unter http://127.0.0.1:11434/v1 antwortet nicht: io: Connection refused");
      case "sonst": return lernen("sonst", (WER === "codex" ? "Codex" : "Claude Code") + " hat ohne Meldung abgebrochen.");
      case "modell": return { geladen: false, geraet: null, modell_fehler: "Suchmodell BGE-M3 nicht geladen: model.onnx" };
      case "server": return { geteilt: { name: "Werkstatt", suchen: true, schreiben: false, fehler: "Der Server ist nicht erreichbar (timeout: connect)." } };
      default: return {};
    }
  };
  window.probe = async (c, a = {}) => {
    switch (c) {
      case "lage": return { einstellungen: einst, benutzer: "Anna", programm: "C:\\Program Files\\Neurogram", installiert_fuer: "benutzer", daten: "C:\\Users\\Anna\\AppData\\Local\\Neurogram", datenbank: "C:\\Users\\Anna\\AppData\\Local\\Neurogram\\neurogram.ng", datenbank_mb: 812, modelle_ordner: "C:\\ProgramData\\Neurogram\\modelle", modelle: [
          {"name": "bge-m3", "titel": "BGE-M3", "hersteller": "BAAI", "bauweise": "Neuronales Netz", "text": "Der bewährte Allrounder: versteht Bedeutung, „Sicherung“ findet auch „Backup“.", "sprache": "über 100 Sprachen", "lizenz": "MIT", "firmen": true, "parameter_mio": 568, "zahlen": 1024, "findet": 4, "antwort": "ca. 1 s", "laden_mb": 1100, "laden_cpu_mb": 570, "speicher_mb": 1100, "klasse": "gross", "empfohlen": true, "rolle": "suche", "da": true, "art": "netz", "mb": 1150, "bekannt": true},
          {"name": "arctic-embed-l-v2", "titel": "Arctic Embed L 2.0", "hersteller": "Snowflake", "bauweise": "Neuronales Netz", "text": "Auf das Wiederfinden von Textstellen getrimmt, gleiche Größe wie BGE-M3.", "sprache": "über 70 Sprachen", "lizenz": "Apache 2.0", "firmen": true, "parameter_mio": 568, "zahlen": 1024, "findet": 5, "antwort": "ca. 1 s", "laden_mb": 1150, "laden_cpu_mb": 590, "speicher_mb": 1200, "klasse": "gross", "empfohlen": false, "rolle": "suche", "da": false, "art": null, "mb": null, "bekannt": true},
          {"name": "embeddinggemma-300m", "titel": "EmbeddingGemma 300M", "hersteller": "Google", "bauweise": "Neuronales Netz", "text": "Für Geräte mit wenig Speicher gebaut und in seiner Größe sehr treffsicher.", "sprache": "über 100 Sprachen", "lizenz": "Gemma", "firmen": true, "parameter_mio": 308, "zahlen": 768, "findet": 4, "antwort": "ca. 0,5 s", "laden_mb": 1260, "laden_cpu_mb": 330, "speicher_mb": 1300, "klasse": "mittel", "empfohlen": false, "rolle": "suche", "da": false, "art": null, "mb": null, "bekannt": true},
          {"name": "arctic-embed-m-v2", "titel": "Arctic Embed M 2.0", "hersteller": "Snowflake", "bauweise": "Neuronales Netz", "text": "Halb so groß wie BGE-M3 und fast so treffsicher. Gut neben anderen Programmen.", "sprache": "über 70 Sprachen", "lizenz": "Apache 2.0", "firmen": true, "parameter_mio": 305, "zahlen": 768, "findet": 4, "antwort": "ca. 0,5 s", "laden_mb": 630, "laden_cpu_mb": 330, "speicher_mb": 700, "klasse": "mittel", "empfohlen": false, "rolle": "suche", "da": false, "art": null, "mb": null, "bekannt": true},
          {"name": "granite-embedding-278m", "titel": "Granite Embedding 278M", "hersteller": "IBM", "bauweise": "Neuronales Netz", "text": "Für Firmen gedacht: nur mit Daten trainiert, deren Nutzung geklärt ist.", "sprache": "12 Sprachen, auch Deutsch", "lizenz": "Apache 2.0", "firmen": true, "parameter_mio": 278, "zahlen": 768, "findet": 3, "antwort": "ca. 0,5 s", "laden_mb": 1120, "laden_cpu_mb": 1120, "speicher_mb": 1200, "klasse": "mittel", "empfohlen": false, "rolle": "suche", "da": false, "art": null, "mb": null, "bekannt": true},
          {"name": "multilingual-e5-small", "titel": "Multilingual E5 Small", "hersteller": "Microsoft", "bauweise": "Neuronales Netz", "text": "Das kleine Netz für schwache Rechner: versteht Bedeutung und braucht kaum Speicher.", "sprache": "über 90 Sprachen", "lizenz": "MIT", "firmen": true, "parameter_mio": 118, "zahlen": 384, "findet": 3, "antwort": "ca. 0,2 s", "laden_mb": 255, "laden_cpu_mb": 135, "speicher_mb": 300, "klasse": "klein", "empfohlen": false, "rolle": "suche", "da": true, "art": "netz", "mb": 258, "bekannt": true},
          {"name": "granite-embedding-107m", "titel": "Granite Embedding 107M", "hersteller": "IBM", "bauweise": "Neuronales Netz", "text": "Die kleine Ausgabe für Firmen, läuft auch ohne Grafikkarte flott.", "sprache": "12 Sprachen, auch Deutsch", "lizenz": "Apache 2.0", "firmen": true, "parameter_mio": 107, "zahlen": 384, "findet": 3, "antwort": "ca. 0,2 s", "laden_mb": 440, "laden_cpu_mb": 440, "speicher_mb": 500, "klasse": "klein", "empfohlen": false, "rolle": "suche", "da": false, "art": null, "mb": null, "bekannt": true},
          {"name": "potion-multilingual-128M", "titel": "Potion Multilingual", "hersteller": "MinishLab", "bauweise": "Wort-Tabelle", "text": "Schlägt Wörter nach, statt zu rechnen. Sehr schnell, findet etwas weniger.", "sprache": "über 100 Sprachen", "lizenz": "MIT", "firmen": true, "parameter_mio": 128, "zahlen": 256, "findet": 2, "antwort": "unter 0,1 s", "laden_mb": 530, "laden_cpu_mb": 530, "speicher_mb": 300, "klasse": "klein", "empfohlen": false, "rolle": "suche", "da": false, "art": null, "mb": null, "bekannt": true},
          {"name": "potion-retrieval-32M", "titel": "Potion Retrieval", "hersteller": "MinishLab", "bauweise": "Wort-Tabelle", "text": "Auf das Wiederfinden von Textstellen trainiert. Klein und schnell.", "sprache": "nur Englisch", "lizenz": "MIT", "firmen": true, "parameter_mio": 32, "zahlen": 512, "findet": 2, "antwort": "unter 0,1 s", "laden_mb": 131, "laden_cpu_mb": 131, "speicher_mb": 80, "klasse": "klein", "empfohlen": false, "rolle": "suche", "da": false, "art": null, "mb": null, "bekannt": true},
          {"name": "potion-base-8M", "titel": "Potion Mini", "hersteller": "MinishLab", "bauweise": "Wort-Tabelle", "text": "Das kleinste Modell, für sehr schwache Rechner.", "sprache": "nur Englisch", "lizenz": "MIT", "firmen": true, "parameter_mio": 8, "zahlen": 256, "findet": 1, "antwort": "unter 0,1 s", "laden_mb": 31, "laden_cpu_mb": 31, "speicher_mb": 20, "klasse": "klein", "empfohlen": false, "rolle": "suche", "da": true, "art": "statisch", "mb": 31, "bekannt": true},
          {"name": "", "titel": "Ohne Modell", "hersteller": "Neurogram", "bauweise": "Stichwortsuche", "text": "Findet nur Stellen mit den gleichen Wörtern. Nichts zu laden.", "sprache": "jede Sprache", "lizenz": "", "firmen": true, "parameter_mio": 0, "zahlen": 0, "findet": 1, "antwort": "sofort", "laden_mb": 0, "laden_cpu_mb": 0, "speicher_mb": 0, "klasse": "klein", "empfohlen": false, "rolle": "suche", "da": true, "art": null, "mb": null, "bekannt": true},
          {"name": "bge-reranker-v2-m3", "titel": "BGE Reranker v2 M3", "hersteller": "BAAI", "bauweise": "Neuronales Netz", "text": "Der gründliche Nachsortierer: liest Frage und Fundstelle zusammen.", "sprache": "über 100 Sprachen", "lizenz": "Apache 2.0", "firmen": true, "parameter_mio": 568, "zahlen": 0, "findet": 5, "antwort": "+0,5 s", "laden_mb": 1100, "laden_cpu_mb": 570, "speicher_mb": 1100, "klasse": "mittel", "empfohlen": true, "rolle": "sortierer", "da": true, "art": "netz", "mb": 1152, "bekannt": true},
          {"name": "gte-reranker-base", "titel": "GTE Reranker Base", "hersteller": "Alibaba", "bauweise": "Neuronales Netz", "text": "Halb so groß und etwa doppelt so schnell, etwas weniger gründlich.", "sprache": "über 70 Sprachen", "lizenz": "Apache 2.0", "firmen": true, "parameter_mio": 306, "zahlen": 0, "findet": 4, "antwort": "+0,25 s", "laden_mb": 650, "laden_cpu_mb": 360, "speicher_mb": 700, "klasse": "mittel", "empfohlen": false, "rolle": "sortierer", "da": false, "art": null, "mb": null, "bekannt": true},
          {"name": "mein-modell", "titel": "mein-modell", "rolle": "suche", "da": true, "art": "netz", "mb": 420, "bekannt": false}], lernmodelle: lernmodelle, lern_vorschlag: location.search.includes("schwach") ? "qwen3.5-4b" : "qwen3.5-9b", grafikkarten: location.search.includes("schwach") ? [] : ["NVIDIA GeForce RTX 3060"], grafikspeicher_mb: location.search.includes("schwach") ? null : 12288, arbeitsspeicher_mb: location.search.includes("schwach") ? 4096 : 32768, notizen_zahl: 156, notizen_mb: 4, verlaeufe: { claude: { ordner: "C:\\Users\\Anna\\.claude\\projects", zahl: NUR === "codex" ? 0 : 214, mb: NUR === "codex" ? 0 : 380 }, codex: { ordner: "C:\\Users\\Anna\\.codex\\sessions", zahl: NUR === "claude" ? 0 : 96, mb: NUR === "claude" ? 0 : 140 } }, kis: KIS, alte_db: null, autostart: true, claude_da: NUR !== "codex", version: "0.7.1" };
      case "wissen_da": return true;
      case "entfernen": await new Promise(r => setTimeout(r, 800)); return location.search.includes("mac") ? { fehler: [], notizen: null, wissen: a.wissen ? null : "/Users/anna/Library/Application Support/Neurogram/neurogram.ng", befehl: "" } : { fehler: [], notizen: "/home/anna/Dokumente/Neurogram-Notizen", wissen: a.wissen ? null : "/home/anna/.local/share/Neurogram/neurogram.ng", befehl: "sudo apt remove neurogram" };
      case "schliessen_da": case "schliessen": case "ganz_beenden": return null;
      case "speicher_frei": frei = true; return true;
      case "spiel_stand": return { spiel: "Cyberpunk 2077", werkzeuge: ["Claude"], geladen: SPIEL === "belegt", speicher: { gesamt_mb: 12115, eigen_mb: SPIEL === "belegt" ? 2210 : 96 } };
      case "status": if (STOERUNG === "dienst") return { aus: true };
        return { version: "0.5.0", laeuft_seit_s: 11400, nachsortierer: frei ? null : "Grafikkarte", umfeld: { werkzeuge: ["claude", "codex"], spiel: SPIEL ? { name: "Cyberpunk 2077", allein: false } : null, im_weg: SPIEL ? "„Cyberpunk 2077“ läuft" : null },
        speicher: location.search.includes("schwach") ? null : { karte: "NVIDIA GeForce RTX 3060", gesamt_mb: 12115, eigen_mb: frei ? 96 : 2210 }, ki_vor_s: location.search.includes("kiaktiv") ? 20 : 4000, ruht: frei ? (SPIEL ? "„Cyberpunk 2077“ läuft" : "von Hand freigegeben") : null,
        suchmodell: "bge-m3", geraet: frei ? null : "Grafikkarte", geladen: !frei, quellen: { wissen: 156, chat: 1834 }, eigene: 12, abschnitte: 95455, abschnitte_im_speicher: 95455, dinge: 405, verbindungen: 1947, kern: kern.length, geteilt: location.search.includes("team") ? { name: "Werkstatt", suchen: true, schreiben: false, fehler: null } : null, gelernt_neu: 3, letzter_abgleich: "2026-12-17 10:20:00", fortschritt: { text: "", fertig: 0, gesamt: 0, laeuft: false }, helfer: "Wartet, bis die KI ruht", ...stoerung() };
      // ?abgemeldet: switching on leads to the sign-in; ?scheitert: it is given up in the browser
      case "ki_angemeldet": await new Promise(r => setTimeout(r, 300)); return !location.search.includes("abgemeldet");
      case "ki_anmelden": {
        if (a.schritt === "start") Object.assign(ANMELDEN, { stand: 0, wer: a.wert });
        if (a.schritt === "stand") ANMELDEN.stand++;
        const ende = ANMELDEN.stand > 14 && !location.search.includes("warten"), gut = ende && !location.search.includes("scheitert");
        if (gut) STOERUNG = null;
        return { ki: ANMELDEN.wer, laeuft: !ende, fertig: gut, browser: ANMELDEN.stand > 3, code: ANMELDEN.wer === "claude" && ANMELDEN.stand > 3 };
      }
      case "ordner_zahl": return { zahl: 156, mb: 4 };
      case "dokumente": return doks.map(({ inhalt, ...d }) => d);
      case "dokument": {
        const d = a.id ? doks.find(x => x.id === a.id) : a.pfad ? doks.find(x => x.pfad === a.pfad) : doks.find(x => x.titel === a.titel);
        if (!d) throw "nicht gefunden";
        const rueck = links.filter(([, z]) => z === d.id).map(([v]) => ({ id: v, titel: doks[v - 1].titel }));
        return { ...d, importiert: "2026-12-17T08:00:00", abschnitte: 4, rueck, verlauf: d.pfad.startsWith("neurogram/") ? [{ zeit: "2026-12-17T10:12:00", art: "neu", herkunft: "Claude" }] : [] };
      }
      case "bildschirme": return [{ nr: 0, name: "DISPLAY2", b: 2560, h: 1440, x: -2560, y: 0, haupt: false }, { nr: 1, name: "DISPLAY1", b: 2560, h: 1440, x: 0, y: 0, haupt: true }, { nr: 2, name: "DISPLAY3", b: 1920, h: 1080, x: 2560, y: 200, haupt: false }];
      case "hintergrund_stand": return window.probeWand || { an: false, ziel: "haupt" };
      case "grafik_feld": return false;
      case "wand_maus": return window.probeMaus || null;
      case "akzentfarbe": return window.probeAkzent || [0, 120, 215];
      case "leerlauf": return window.probeLeerlauf || 0;
      case "hintergrund_bild": {
        // ?zwei: two monitors of different size, the second one lower
        const d = devicePixelRatio || 1, w = innerWidth * d, h = innerHeight * d;
        const schirme = location.search.includes("zwei") ? [{ x: 0, y: 0, b: w * 0.57, h }, { x: w * 0.57, y: h * 0.22, b: w * 0.43, h: h * 0.78 }] : [];
        return { schirme };
      }
      case "hintergrund_setzen": window.probeWand = a.ziel == null ? { an: false, ziel: (window.probeWand || { ziel: "haupt" }).ziel } : { an: true, ziel: a.ziel }; return null;
      case "grafik_daten": if (location.search.includes("echt")) return window.probeEcht || (window.probeEcht = await (await fetch("echt-test.json")).json());
        if (location.search.includes("baum")) return window.probeBaum || (window.probeBaum = baumNetz());
        if (location.search.includes("stern")) return window.probeStern || (window.probeStern = sternNetz());
        if (location.search.includes("viel")) return window.probeViel || (window.probeViel = vielesNetz());
        return { knoten: doks.map(d => ({ id: d.id, name: d.titel, quelle: d.id, pfad: d.pfad, datum: d.geaendert, genutzt: d.genutzt })), kanten: links.map(([von, nach]) => ({ von, nach })), chats: [["2026-06", 18], ["2026-07", 31], ["2026-08", 22], ["2026-09", 40], ["2026-10", 37], ["2026-11", 52], ["2026-12", 14]].map(([monat, zahl]) => ({ monat, zahl })) };
      case "gelernt": return gel;
      case "kern_liste": return kern;
      case "kern_speichern": kern = a.texte.map((text, i) => ({ id: i, text })); return null;
      case "dienst":
        if (a.pfad === "/anbieter_modelle") return { modelle: ["qwen3-embedding:4b", "bge-m3:latest", "nomic-embed-text", "llama3.2:3b"] };
        if (a.pfad === "/server_pruefen") { if (!/^https?:/.test(a.daten.server.adresse)) throw "Die Server-Adresse muss mit http:// oder https:// beginnen."; return { name: "Werkstatt", version: "0.7.1", notizen: 214, abschnitte: 1630, rolle: "schreiben", zugang: "anna" }; }
        if (a.pfad === "/lesen") return { text: "Urlaubsregel (neurogram/Büro/Urlaubsregel.md, 2026-12-18)\n# Urlaubsregel\n\nUrlaub wird sechs Wochen vorher im Kalender eingetragen.\n\n## Vertretung\n\nDie Vertretung steht im selben Eintrag." };
        if (a.pfad === "/anbieter_pruefen") { if (!a.daten.anbieter.modell) throw "Kein Modell angegeben."; return { zahlen: 2560, ms: 184 }; }
        if (a.pfad === "/suche") return { ms: 812, text: "x".repeat(1480), ganz: 21400, weitere: a.daten.ab ? 0 : 4, treffer: doks.filter(d => !a.daten.ordner || d.pfad.startsWith(a.daten.ordner + "/")).slice(a.daten.ab ? 3 : 0, a.daten.ab ? 6 : 3).map((d, i) => ({ titel: d.titel, ueberschrift: (d.inhalt.match(/^##\s+(.+)$/m) || [])[1] || null, pfad: d.pfad, art: "wissen", stand: d.geaendert, text: d.inhalt.replace(/[#*|`>-]/g, " ").slice(0, 300), sicher: a.daten.schnell ? 0 : [0.94, 0.71, 0.38][i] })).concat(location.search.includes("team") && !a.daten.ab ? [{ id: -7, titel: "Urlaubsregel", ueberschrift: "Urlaubsregel", pfad: "neurogram/Büro/Urlaubsregel.md", art: "wissen", stand: "2026-12-18", text: "Urlaub wird sechs Wochen vorher im Kalender eingetragen.", sicher: 0.66, geteilt: "Werkstatt" }] : []) };
        if (a.pfad === "/verlauf") {
          // made-up usage of the last weeks: more on weekdays
          const verbrauch = [], gelernt = [], quellen = [], heute = new Date();
          for (let i = 200; i >= 0; i--) {
            const t = new Date(heute.getFullYear(), heute.getMonth(), heute.getDate() - i), tag = `${t.getFullYear()}-${String(t.getMonth() + 1).padStart(2, "0")}-${String(t.getDate()).padStart(2, "0")}`;
            const n = (t.getDay() % 6 ? 9 : 2) + (i * 7) % 5;
            if (i < 45) { verbrauch.push({ tag, art: "kern", anfragen: 3, treffer: 9, zeichen: 3 * 2400, ganz: 3 * 2400 }); verbrauch.push({ tag, art: "einblenden", anfragen: n, treffer: n * 2, zeichen: n * 1100, ganz: n * 9800 }); verbrauch.push({ tag, art: "werkzeug", anfragen: n >> 2, treffer: n, zeichen: n * 400, ganz: n * 4100 }); }
            if (i % 3 === 0) gelernt.push({ tag, zahl: 1 + i % 4 });
            if (i % 2 === 0) quellen.push({ tag, notizen: i % 5, chats: 3 + i % 7 });
          }
          return { verbrauch, gelernt, quellen };
        }
        if (a.pfad === "/kern") return { text: "- Antworte auf Deutsch, kurz und ohne Fachwörter.\nVom Nutzer gesagt (gilt weiter):\n- Ab jetzt bitte immer kurz antworten.", teile: [
          { name: "eigen", titel: "Eigene Zeilen", zeilen: kern.map(k => k.text) },
          { name: "gelernt", titel: "Vom Nutzer gesagt (gilt weiter)", zeilen: ["Ab jetzt bitte immer kurz antworten, ohne lange Einleitung. (19.12.2026)", "Nein, das ist falsch: der Dienst läuft auf 8443, nicht auf 8080. (18.12.2026)"] },
          { name: "karte", titel: "Was im Gedächtnis liegt", zeilen: ["Infrastruktur (4): Server 230, Backup, NAS, Netzwerk", "Mathematik (3): RSA, Primzahlen, Modulo", "Projekte (2): Webseite, Familien-Board"] },
          { name: "neu", titel: "Zuletzt geändert", zeilen: ["Backup", "Server 230"] }] };
        if (a.pfad === "/merksatz") { const x = gel.find(g => g.pfad === a.daten.pfad); if (x) x.kern = a.daten.kern; return { ok: true }; }
        if (a.pfad === "/hochladen") return { gesamt: 156, neu: 149, gleich: 7, ausgelassen: 0 };
        if (a.pfad === "/helfer") return { ok: true };
        if (a.pfad === "/lernkosten") {
          // ?gelernt: learning has been running for a while
          const an = location.search.includes("gelernt") || VOLL, beide = an && !NUR, s = (laeufe, ein, aus, eintraege, fehler = 0) => an ? [...(beide ? [{ wer: "codex", laeufe: 1 + (laeufe >> 1), ein: ein >> 1, cache: 0, aus: aus >> 1, eintraege: 1 + (eintraege >> 1), fehler: 0, gemessen: true }] : []), { wer: WER, laeufe, ein, cache: 0, aus, eintraege, fehler, gemessen: true }] : [];
          const lauf = (zeit, art, titel, ein, aus, eintraege, mehr) => ({ zeit, art, titel, wer: WER, modell: WER === "codex" ? "gpt-6-luna" : "claude-haiku-4-5", ein, cache: 0, aus, gemessen: true, eintraege, fehler: null, ...mehr });
          return { heute: s(2, 14873, 612, 3), monat: s(41, 268410, 11930, 57, 1), gesamt: s(63, 401226, 18044, 88, 1).concat(an ? [{ wer: "lokal", laeufe: 1, ein: 5100, cache: 0, aus: 240, eintraege: 1, fehler: 0, gemessen: false }] : []),
            laeufe: an ? [lauf("2026-12-22T14:20:00", "lernen", "2026-12-22 Backup auf das neue NAS umstellen", 9641, 388, 3), lauf("2026-12-22T11:05:00", "lernen", "2026-12-22 Tippfehler in der Webseite", 8232, 224, 0, beide ? { wer: "codex", modell: "gpt-6-luna" } : {}),
              lauf("2026-12-21T19:42:00", "karte", "Infrastruktur", 3120, 410, 1, { cache: 1200 }), lauf("2026-12-21T18:10:00", "lernen", "2026-12-21 Router einrichten", 0, 0, 0, { fehler: (WER === "codex" ? "Das Codex" : "Das Claude") + "-Kontingent ist gerade aufgebraucht. Neurogram versucht es später wieder." }),
              lauf("2026-12-20T21:00:00", "lernen", "2026-12-20 Sternkarte drehen", 5100, 240, 1, { wer: "lokal", modell: "qwen2.5:7b", gemessen: false }), lauf("2026-12-20T17:30:00", "lernen", "2026-12-20 Primzahlen", 7011, 301, 2)] : [],
            vorschau: Object.fromEntries([["claude", 0], ["codex", 3000]].map(([w, z]) => [w, { chats: 42, je_chat: 6480 + z, token: 42 * (6480 + z), hoechstens: 10700 + z, karten: 3, karten_token: 14200 + 3 * z, karte_hoechstens: 9000 + z, zuschlag: z }])) };
        }
        if (a.pfad === "/karten") return { wartet: [{ bereich: "Projekte", dokumente: 2 }], fertig: [{ bereich: "Infrastruktur", stand: "2026-12-16T18:40:00" }, { bereich: "Mathematik", stand: "2026-12-15T11:00:00" }], helfer: "Wartet, bis die KI ruht" };
        return { ok: true };
      case "werkzeuge_stand": return { liste: probeWz, schnipsel: JSON.stringify({ mcpServers: { neurogram: { command: "C:/Program Files/Neurogram/ngr.exe", args: ["werkzeuge"] } } }, null, 2) };
      case "einrichten": for (const w of probeWz) if (a.auswahl.verbinden?.includes(w.id)) w.verbunden = true; return null;
      case "werkzeug_setzen": { const w = probeWz.find(x => x.id === a.id); w.verbunden = a.an; w.hooks_an = a.an && a.hooks && w.hooks; w.regeln_an = a.an && a.hinweis && !!w.regeln; return probeWz; }
      case "schluessel_schuetzen": return "dpapi:" + Math.random().toString(16).slice(2); // differs on every call, like the real protection
      case "sicherung_stand": return { ordner: einst.sicherung_ordner, da: true, anzahl: 2, letzte: window.probeGesichert || VOLL ? { name: "neurogram-2026-12-20.ng", tag: "2026-12-20", mb: 746.5 } : null };
      case "sicherung_jetzt": await new Promise(r => setTimeout(r, 800)); window.probeGesichert = true; return {};
      case "update_stand":
        if (UPD === "laedt") setTimeout(() => updateSetzen({ stand: updStand(), phase: "laedt", prozent: 46 }), 0);
        return { stand: UPD && UPD !== "fehler" ? updStand() : null, kann: true };
      case "update_suchen": await new Promise(r => setTimeout(r, 900)); if (UPD === "fehler") throw "offline"; return updStand();
      case "update_installieren": await new Promise(r => setTimeout(r, 1500)); return null;
      case "update_seite": return null;
      case "regeln_stand": { const um = window.probeRegelnUm || (window.probeRegelnUm = new Set()); return { kern_token: 1500, dateien: [
          { id: "claude", name: "Claude Code", datei: "CLAUDE.md", pfad: "C:\\Users\\Anna\\.claude\\CLAUDE.md", vorhanden: true, unsere: um.has("claude"), alt_vorhanden: um.has("claude"), verbunden: true, zeichen: 2140 },
          { id: "codex", name: "OpenAI Codex", datei: "AGENTS.md", pfad: "C:\\Users\\Anna\\.codex\\AGENTS.md", vorhanden: true, unsere: um.has("codex"), alt_vorhanden: um.has("codex"), verbunden: true, zeichen: 410 },
          { id: "gemini", name: "Gemini CLI", datei: "GEMINI.md", pfad: "C:\\Users\\Anna\\.gemini\\GEMINI.md", vorhanden: false, unsere: false, alt_vorhanden: false, zeichen: 0 }],
        stuecke: um.has("claude") ? [] : [
          { text: "Antworte auf Deutsch, kurz und ohne Fachwörter.", ueberschrift: "", art: "da", quellen: ["claude"] },
          { text: "Vor „fertig“ das Ergebnis selbst prüfen.", ueberschrift: "", art: "kern", quellen: ["claude", "codex"] },
          { text: "Keine Passwörter, API-Schlüssel oder Token aufschreiben.", ueberschrift: "", art: "kern", quellen: ["claude"] },
          { text: "Absolute Daten verwenden (29.09.2026), keine relativen.", ueberschrift: "", art: "kern", quellen: ["claude"] },
          { text: "Vor dem Löschen fragen: – Dateien – Datenbanken – ganze Ordner", ueberschrift: "Arbeitsweise", art: "kern", quellen: ["claude"] },
          { text: "Tests vor jedem Commit laufen lassen, bei Rot nichts hochladen.", ueberschrift: "Arbeitsweise", art: "kern", quellen: ["codex"] },
          { text: "Server 230 steht unter 192.168.1.20, Anmeldung nur mit Schlüssel.", ueberschrift: "Server", art: "notiz", quellen: ["claude"] },
          { text: "Sicherung jede Nacht um 3:00 nach /mnt/backup/taeglich, sonntags zusätzlich auf das NAS.", ueberschrift: "Server", art: "notiz", quellen: ["claude"] },
          { text: "| Dienst | Port |\n|---|---|\n| Web | 8080 |\n| Datenbank | 5432 |", ueberschrift: "Server › Dienste", art: "notiz", quellen: ["claude"] }] }; }
      case "regeln_uebernehmen": (window.probeRegelnUm || (window.probeRegelnUm = new Set())), a.wahl.ersetzen.forEach(x => window.probeRegelnUm.add(x)); return { kern: a.wahl.stuecke.filter(x => x.art === "kern").length, notizen: 2, ersetzt: a.wahl.ersetzen.length };
      case "regeln_zurueck": window.probeRegelnUm.delete(a.id); return {};
      case "umstieg_stand": return { ort: einst.wissen_ort, notizen: 156, eigene: 12, ohne_text: 0, abweichend: 4, claude_md: { pfad: "C:\\Users\\Anna\\.claude\\CLAUDE.md", vorhanden: true, unsere: einst.wissen_ort === "datenbank", alt_vorhanden: einst.wissen_ort === "datenbank", zeichen: 2140,
        regeln: einst.wissen_ort === "datenbank" ? [] : ["Immer auf Deutsch antworten, auch kurze Zwischenmeldungen.", "Zu Beginn jeder Aufgabe zuerst Start.md im Notizen-Ordner lesen.", "Neues Wissen in den Notizen-Ordner schreiben, bestehende Notiz ergänzen statt neue anlegen.", "Keine Passwörter, API-Schlüssel oder Token aufschreiben.", "Absolute Daten verwenden (29.09.2026), keine relativen.", "Vor „fertig“ das Ergebnis selbst prüfen."] } };
      case "umstieg": einst.wissen_ort = a.wahl.ziel; return { geschrieben: a.wahl.zurueckschreiben ? 4 : 0 };
      default: return null;
    }
  };
}
