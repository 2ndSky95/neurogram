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
  const einst = { notizen: "C:\\Users\\Anna\\Dokumente\\Notizen", verlaeufe: true, claude: true, autostart: true, grafikkarte: true, suchmodell: "bge-m3", nachsortieren: true, modell_halten_min: 0, einblenden_anzahl: 3, einblenden_zeichen: 600, kern_an: true, kern_token: 1500, rang_nutzung: true, lernen: "aus", verdichten: "aus", helfer_claude: "haiku", lokal_adresse: "http://127.0.0.1:11434/v1", lokal_modell: "", ruhe_min: 10, eingerichtet: location.hash !== "#neu" };
  const gel = [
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
  window.probe = async (c, a = {}) => {
    switch (c) {
      case "lage": return { einstellungen: einst, benutzer: "Anna", programm: "C:\\Program Files\\Neurogram", installiert_fuer: "benutzer", daten: "C:\\Users\\Anna\\AppData\\Local\\Neurogram", datenbank: "C:\\Users\\Anna\\AppData\\Local\\Neurogram\\neurogram.db", datenbank_mb: 812, modelle_ordner: "C:\\ProgramData\\Neurogram\\modelle", modelle: [{ name: "bge-m3", da: true, art: "netz", mb: 1150, bekannt: true }, { name: "potion-multilingual-128M", da: false, art: null, mb: null, bekannt: true }, { name: "bge-reranker-v2-m3", da: true, art: "netz", mb: 1152, bekannt: true }], grafikkarten: ["NVIDIA GeForce RTX 3060"], notizen_zahl: 156, notizen_mb: 4, verlaeufe_ordner: "C:\\Users\\Anna\\.claude\\projects", verlaeufe_zahl: 214, verlaeufe_mb: 380, alte_db: null, autostart: true, claude_da: true, version: "0.2.0" };
      case "status": return { version: "0.2.0", suchmodell: "bge-m3", geraet: "Grafikkarte", geladen: true, quellen: { wissen: 156, chat: 1834 }, eigene: 12, abschnitte: 95455, abschnitte_im_speicher: 95455, dinge: 405, verbindungen: 1947, kern: kern.length, gelernt_neu: 3, letzter_abgleich: "2026-12-17 10:20:00", fortschritt: { text: "", fertig: 0, gesamt: 0, laeuft: false }, helfer: "Wartet, bis Claude ruht" };
      case "ordner_zahl": return { zahl: 156, mb: 4 };
      case "dokumente": return doks.map(({ inhalt, ...d }) => d);
      case "dokument": {
        const d = a.id ? doks.find(x => x.id === a.id) : doks.find(x => x.titel === a.titel);
        if (!d) throw "nicht gefunden";
        const rueck = links.filter(([, z]) => z === d.id).map(([v]) => ({ id: v, titel: doks[v - 1].titel }));
        return { ...d, importiert: "2026-12-17T08:00:00", abschnitte: 4, rueck, verlauf: d.pfad.startsWith("neurogram/") ? [{ zeit: "2026-12-17T10:12:00", art: "neu", herkunft: "Claude" }] : [] };
      }
      case "bildschirme": return [{ nr: 0, name: "DISPLAY1", b: 2560, h: 1440 }, { nr: 1, name: "DISPLAY2", b: 1920, h: 1080 }];
      case "hintergrund_stand": return window.probeWand || null;
      case "wand_maus": return window.probeMaus || null;
      case "hintergrund_bild": {
        // ?zwei: two monitors of different size, the second one lower
        const d = devicePixelRatio || 1, w = innerWidth * d, h = innerHeight * d;
        const schirme = location.search.includes("zwei") ? [{ x: 0, y: 0, b: w * 0.57, h }, { x: w * 0.57, y: h * 0.22, b: w * 0.43, h: h * 0.78 }] : [];
        return { schirme, durchsichtig: false, bild: null };
      }
      case "hintergrund_setzen": window.probeWand = a.wand; return null;
      case "grafik_daten": if (location.search.includes("echt")) return window.probeEcht || (window.probeEcht = await (await fetch("echt-test.json")).json());
        if (location.search.includes("baum")) return window.probeBaum || (window.probeBaum = baumNetz());
        if (location.search.includes("stern")) return window.probeStern || (window.probeStern = sternNetz());
        if (location.search.includes("viel")) return window.probeViel || (window.probeViel = vielesNetz());
        return { knoten: doks.map(d => ({ id: d.id, name: d.titel, quelle: d.id, pfad: d.pfad, datum: d.geaendert, genutzt: d.genutzt })), kanten: links.map(([von, nach]) => ({ von, nach })), chats: [["2026-06", 18], ["2026-07", 31], ["2026-08", 22], ["2026-09", 40], ["2026-10", 37], ["2026-11", 52], ["2026-12", 14]].map(([monat, zahl]) => ({ monat, zahl })) };
      case "gelernt": return gel;
      case "kern_liste": return kern;
      case "kern_speichern": kern = a.texte.map((text, i) => ({ id: i, text })); return null;
      case "dienst":
        if (a.pfad === "/suche") return { ms: 812, text: "", treffer: doks.slice(0, 3).map((d, i) => ({ titel: d.titel, ueberschrift: i ? null : "Ablauf", pfad: d.pfad, art: "wissen", stand: d.geaendert, text: d.inhalt.replace(/[#*|`>-]/g, " ").slice(0, 300), sicher: [0.94, 0.71, 0.38][i] })) };
        if (a.pfad === "/karten") return { wartet: [{ bereich: "Projekte", dokumente: 2 }], fertig: [{ bereich: "Infrastruktur", stand: "2026-12-16T18:40:00" }, { bereich: "Mathematik", stand: "2026-12-15T11:00:00" }], helfer: "Wartet, bis Claude ruht" };
        return { ok: true };
      default: return null;
    }
  };
}
