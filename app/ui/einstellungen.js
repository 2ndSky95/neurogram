// Settings window: first-start wizard, afterwards all settings. The same builders serve both;
// in the wizard changes are collected, afterwards every change is saved at once.
let L = null, E = null, imAssistent = false, uebernehmen = false;

// --- model catalogue (texts shown to the user) -------------------------------------------
const MODELLE = {
  "bge-m3": {
    name: "BGE-M3", von: "BAAI · neuronales Netz", empfohlen: true,
    text: "Versteht Bedeutung: „Sicherung“ findet auch „Backup“. Über 100 Sprachen, auch lange Abschnitte.",
    werte: [["Findet", 5], ["Antwort", "ca. 1 s"], ["Download", "1,1 GB"], ["Läuft auf", "Grafikkarte oder Prozessor"]],
  },
  "potion-multilingual-128M": {
    name: "Potion Multilingual", von: "MinishLab · Model2Vec",
    text: "Schlägt jedes Wort in einer fertigen Tabelle nach, statt zu rechnen. Sehr schnell und sparsam, findet etwas weniger.",
    werte: [["Findet", 3], ["Antwort", "unter 0,1 s"], ["Download", "0,5 GB"], ["Läuft auf", "nur Prozessor"]],
  },
  "": {
    name: "Ohne Modell", von: "Stichwortsuche (BM25)",
    text: "Findet nur Stellen, in denen die gleichen Wörter vorkommen. Nichts zu laden.",
    werte: [["Findet", 2], ["Antwort", "sofort"], ["Download", "nichts"], ["Läuft auf", "Prozessor"]],
  },
};
const SORTIERER = "bge-reranker-v2-m3";

function speichern(teil) {
  Object.assign(E, teil);
  if (imAssistent) return;
  invoke("einstellungen_speichern", { neu: teil })
    .then(neu => melde(neu ? "Gespeichert · Dienst startet neu" : "Gespeichert"))
    .catch(e => melde("Nicht gespeichert: " + e, true));
}
let meldeUhr;
function melde(t, fehler) {
  const m = $("#meldung");
  m.textContent = t;
  m.style.color = fehler ? "var(--red)" : "";
  m.classList.add("an");
  clearTimeout(meldeUhr);
  meldeUhr = setTimeout(() => m.classList.remove("an"), fehler ? 6000 : 2200);
}

// --- small builders ----------------------------------------------------------------------
function opt(titel, text, ...steuer) {
  return el("div.opt", {}, el("div.ot", {}, el("b", { text: titel }), text ? (text instanceof Node ? text : el("span", { text })) : null), el("div.steuer", {}, ...steuer));
}
const feldSchalter = (k, nachher) => schalter(!!E[k], v => { speichern({ [k]: v }); nachher && nachher(v); });
const feldSegment = (k, wahlen, nachher) => segment(wahlen, E[k], v => { speichern({ [k]: v }); nachher && nachher(v); });
function hinweis(icon, text) { return el("div.hinweis", {}, ico(icon), el("span", {}, text)); }
function weg(schritte, aus) {
  const w = el("div.weg" + (aus ? ".aus" : ""));
  schritte.forEach((s, i) => { if (i) w.append(ico("arrow")); w.append(el("b", { text: s })); });
  return w;
}
function token(n) { return "≈ " + zahl(Math.round(n / 10) * 10) + " Token"; }

// --- knowledge sources ---------------------------------------------------------------------
function ordnerWaehlen(beiWahl) {
  if (!TAURI) return;
  TAURI.dialog.open({ directory: true, title: "Notizen-Ordner wählen", defaultPath: E.notizen || undefined }).then(async p => {
    if (!p) return;
    const z = await invoke("ordner_zahl", { pfad: p });
    beiWahl(p, z);
  });
}
function wissenQuellen() {
  const box = el("div.wahlen");
  const notiz = el("label.wahl" + (E.notizen ? ".an" : ""));
  const pfad = el("span.pfad", { text: E.notizen || "Kein Ordner gewählt" });
  const zahlNotiz = el("div.wv", {}, el("b", { text: zahl(L.notizen_zahl ?? 0) }), " Notizen", el("br"), el("span", { text: L.notizen_mb != null ? groesse(L.notizen_mb) : "" }));
  const haken = el("input", { type: "checkbox", checked: !!E.notizen });
  haken.onchange = () => { if (!haken.checked) { speichern({ notizen: null }); notiz.classList.remove("an"); pfad.textContent = "Kein Ordner gewählt"; } else if (!E.notizen) { haken.checked = false; aendern.click(); } };
  const aendern = el("button.btn.klein", { text: E.notizen ? "Ändern" : "Wählen" });
  aendern.onclick = e => {
    e.preventDefault();
    ordnerWaehlen((p, z) => {
      speichern({ notizen: p });
      pfad.textContent = p; haken.checked = true; notiz.classList.add("an"); aendern.textContent = "Ändern";
      zahlNotiz.replaceChildren(el("b", { text: zahl(z.zahl) }), " Notizen", el("br"), el("span", { text: groesse(z.mb) }));
    });
  };
  notiz.append(haken, ico("folder", "gross"), el("div.wt", {}, el("b", { text: "Notizen-Ordner" }), pfad, el("span", { text: "Markdown-Dateien, z. B. ein Obsidian-Tresor. Wird nur gelesen." })), zahlNotiz, aendern);

  const chat = el("label.wahl" + (E.verlaeufe ? ".an" : ""));
  const h2 = el("input", { type: "checkbox", checked: !!E.verlaeufe });
  h2.onchange = () => { speichern({ verlaeufe: h2.checked }); chat.classList.toggle("an", h2.checked); };
  chat.append(h2, ico("chat", "gross"), el("div.wt", {}, el("b", { text: "Claude-Code-Gespräche" }), el("span", { text: "Nur deine Fragen und Claudes Antworten. Passwörter und Schlüssel werden vorher entfernt." })),
    el("div.wv", {}, el("b", { text: zahl(L.verlaeufe_zahl) }), " Chats", el("br"), el("span", { text: groesse(L.verlaeufe_mb) })));
  box.append(notiz, chat);

  if (imAssistent && L.alte_db) {
    const alt = el("label.wahl");
    const h3 = el("input", { type: "checkbox" });
    h3.onchange = () => { uebernehmen = h3.checked; alt.classList.toggle("an", h3.checked); };
    alt.append(h3, ico("db", "gross"), el("div.wt", {}, el("b", { text: "Altes Gedächtnis übernehmen" }), el("span", { text: "Spart das erneute Umrechnen. Die alte Datei bleibt unverändert." })), el("div.wv", { text: "gefunden" }));
    box.append(alt);
  }
  return box;
}

// --- models --------------------------------------------------------------------------------
let modellBox = null;
function modellInfo(name) { return L.modelle.find(m => m.name === name) || { name, da: false }; }
function modellKarten() {
  const box = el("div.modelle");
  modellBox = box;
  const namen = ["bge-m3", "potion-multilingual-128M", "", ...L.modelle.filter(m => !m.bekannt).map(m => m.name)];
  for (const n of namen) {
    const k = MODELLE[n] || { name: n, von: "Eigenes Modell · " + (modellInfo(n).art === "statisch" ? "Wort-Tabelle" : "neuronales Netz"), text: "Aus deinem Ordner übernommen.", werte: [["Größe", groesse(modellInfo(n).mb)]] };
    const m = modellInfo(n);
    const karte = el("label.modell" + (E.suchmodell === n ? ".an" : ""), { "data-n": n });
    const radio = el("input", { type: "radio", name: "suchmodell", checked: E.suchmodell === n });
    const dl = el("dl");
    for (const [a, w] of k.werte) dl.append(el("dt", { text: a }), el("dd", {}, typeof w === "number" ? el("i.balken5", { style: `--n:${w}`, title: `${w} von 5` }) : w));
    const unten = el("div.unten");
    karte.append(radio, el("div.mk", {}, el("b", { text: k.name }), k.empfohlen ? el("span.marke-klein", { text: "Empfohlen" }) : null), el("div.mn", { text: k.von }), el("div.beschr", { text: k.text }), dl, unten);
    zustand(unten, n, m);
    radio.onchange = () => waehleModell(n);
    box.append(karte);
  }
  if (imAssistent) return box;
  const b = el("button.btn.klein", {}, ico("plus"), "Ordner wählen");
  b.onclick = async () => {
    if (!TAURI) return;
    const p = await TAURI.dialog.open({ directory: true, title: "Modell-Ordner wählen" });
    if (!p) return;
    try { const name = await invoke("modell_eigen", { pfad: p }); L = await invoke("lage"); melde(`„${name}“ übernommen`); zeigeBereich("modelle"); }
    catch (e) { melde(String(e), true); }
  };
  return el("div.gruppe-opt", {}, box,
    opt("Eigenes Modell hinzufügen", "Ein Ordner mit tokenizer.json und model.onnx (neuronales Netz) oder model.safetensors (Model2Vec-Tabelle). Danach erscheint es oben als Karte.", b));
}
function zustand(unten, n, m) {
  unten.replaceChildren();
  if (n === "") { unten.append(el("span.zustand.da", { text: "Immer da" })); return; }
  if (imAssistent) { unten.append(el("span.zustand" + (m.da ? ".da" : ""), { text: m.da ? "Schon geladen" : "Wird beim Einrichten geladen" })); return; }
  if (laedt === n) { unten.append(el("span.zustand", { text: "Lädt …" }), el("div.leistebalken.wachs", {}, el("i", { style: "width:0%" }))); return; }
  if (m.da) {
    unten.append(el("span.zustand.da", { text: "Geladen · " + groesse(m.mb) }));
    if (E.suchmodell !== n) {
      const weg = el("button.btn.klein.leer", { text: "Entfernen", title: "Löscht nur die Modell-Dateien, nicht dein Wissen." });
      weg.onclick = async e => {
        e.preventDefault();
        if (!weg.dataset.sicher) { weg.dataset.sicher = 1; weg.textContent = "Wirklich?"; return; }
        try { await invoke("modell_loeschen", { name: n }); L = await invoke("lage"); zeigeBereich("modelle"); } catch (x) { melde(String(x), true); }
      };
      unten.append(weg);
    }
  } else {
    unten.append(el("span.zustand", { text: "Nicht geladen" }));
    const b = el("button.btn.klein", {}, ico("down"), "Laden");
    b.onclick = e => { e.preventDefault(); laden(n); };
    unten.append(b);
  }
}
let laedt = null, nachLaden = null;
function laden(n, danach) {
  laedt = n; nachLaden = danach || null;
  invoke("modell_laden", { name: n });
  zeigeBereich("modelle");
}
function waehleModell(n) {
  const m = modellInfo(n);
  $$(".modell[data-n]", modellBox).forEach(x => x.classList.toggle("an", x.dataset.n === n));
  if (imAssistent || n === "" || m.da) { speichern({ suchmodell: n }); sortiererZeile(); return; }
  // Not on disk yet: download first, switch afterwards.
  laden(n, () => { speichern({ suchmodell: n }); });
}
let sortZeile = null;
function sortiererZeile() {
  if (!sortZeile) return;
  sortZeile.classList.toggle("aus", E.suchmodell === "");
}
function modellOptionen() {
  const g = el("div.gruppe-opt");
  const s = modellInfo(SORTIERER);
  sortZeile = opt("Nachsortieren mit BGE Reranker v2 M3", "Liest die 20 besten Treffer noch einmal ganz und sortiert sie neu. Genauer, braucht ca. 0,5 s und 1,1 GB mehr.",
    !imAssistent && !s.da && E.nachsortieren ? el("span.zustand.leise.klein", { text: "noch nicht geladen" }) : null,
    feldSchalter("nachsortieren", v => { if (v && !imAssistent && !modellInfo(SORTIERER).da) laden(SORTIERER); }));
  g.append(sortZeile);
  sortiererZeile();
  const gk = L.grafikkarten[0];
  g.append(opt("Grafikkarte verwenden", gk ? `Erkannt: ${gk}. Rechnet etwa 10× schneller als der Prozessor.` : "Keine passende Grafikkarte erkannt. Es rechnet der Prozessor.",
    gk ? feldSchalter("grafikkarte") : el("span.leise", { text: "nicht verfügbar" })));
  if (!imAssistent) {
    g.append(opt("Modell im Speicher halten", "Solange es geladen ist, kommt jede Antwort sofort. Danach wird es entladen und gibt den Speicher frei; die nächste Frage dauert dann ein paar Sekunden länger.",
      feldSegment("modell_halten_min", [[0, "Immer"], [5, "5 Min."], [15, "15 Min."], [60, "1 Std."]])));
  }
  return g;
}

// --- Claude Code -----------------------------------------------------------------------------
function claudeOptionen() {
  const g = el("div.gruppe-opt");
  if (!L.claude_da) g.append(hinweis("info", "Claude Code wurde auf diesem PC nicht gefunden. Die Einstellungen greifen, sobald es installiert ist."));
  g.append(opt("Mit Claude Code verbinden", "Trägt Neurogram in die Benutzer-Einstellungen von Claude Code ein. Ausschalten entfernt den Eintrag wieder.", feldSchalter("claude")));
  const ausgabe = el("output");
  const regler = el("input", { type: "range", min: 0, max: 10, value: E.einblenden_anzahl });
  const neu = () => { const n = +regler.value; ausgabe.textContent = n ? `${n} ${n === 1 ? "Stelle" : "Stellen"} · ${token(n * (E.einblenden_zeichen + 90) / 4)}` : "aus"; };
  regler.oninput = neu;
  regler.onchange = () => speichern({ einblenden_anzahl: +regler.value });
  neu();
  g.append(opt("Erinnerungen zu jeder Nachricht", "Bevor Claude deine Nachricht liest, sucht Neurogram passende Stellen und legt sie dazu.", el("div.regler", {}, regler, ausgabe)));
  g.append(opt("Länge je Stelle", "Längere Stellen geben mehr Zusammenhang, kosten aber mehr Token.",
    feldSegment("einblenden_zeichen", [[300, "kurz"], [600, "mittel"], [1200, "lang"]], neu)));
  g.append(opt("Kern zu Sitzungsbeginn", "Die wichtigsten festen Fakten über dich (Seite „Kern“). Claude bekommt sie einmal, wenn eine Sitzung startet.",
    feldSegment("kern_token", [[500, "500"], [1500, "1.500"], [3000, "3.000"]]), el("span.leise.klein", { text: "Token" }), feldSchalter("kern_an")));
  g.append(opt("Häufig Genutztes nach oben", "Was Claude oft bekommt, rückt bei ähnlich guten Treffern ein paar Plätze vor. Ein besserer Treffer bleibt immer vorn.", feldSchalter("rang_nutzung")));
  g.append(opt("Werkzeuge für Claude", el("span", {}, "Claude kann selbst nachschlagen ", el("code", { text: "erinnern" }), " und sich etwas merken ", el("code", { text: "merken" }), ". Gehört zur Verbindung oben."), el("span.leise", { text: "immer dabei" })));
  return g;
}

// --- learning and condensing -----------------------------------------------------------------
function schreiberWahl(k) {
  return feldSegment(k, [["aus", "Aus"], ["claude", "Claude", !L.claude_da], ["lokal", "Lokales Modell"]], () => { schreiberBox && schreiberFelder(); wegeNeu(); });
}
let schreiberBox = null, wegLernen = null, wegKarten = null;
function wegeNeu() {
  if (!wegLernen) return;
  const r = `Claude ${E.ruhe_min} Min. ruhig`;
  const s = E.lernen === "claude" ? "Claude Haiku liest den Chat" : E.lernen === "lokal" ? "Lokales Modell liest den Chat" : "Schreiber liest den Chat";
  wegLernen.replaceWith(wegLernen = weg(["Chat in Claude Code", r, s, "bis zu 5 neue Fakten", "Ordner „Neurogram › Gemerkt“"], E.lernen === "aus"));
  const s2 = E.verdichten === "claude" ? "Claude Haiku fasst zusammen" : E.verdichten === "lokal" ? "Lokales Modell fasst zusammen" : "Schreiber fasst zusammen";
  wegKarten.replaceWith(wegKarten = weg(["Bereich geändert", r, s2, "Karte mit max. 180 Wörtern", "„Neurogram › Übersicht“"], E.verdichten === "aus"));
}
function schreiberFelder() {
  const g = schreiberBox;
  g.replaceChildren();
  const braucht = [E.lernen, E.verdichten];
  if (braucht.includes("claude")) {
    const sel = el("select.eingabe");
    for (const [w, t] of [["haiku", "Haiku (sparsam, empfohlen)"], ["sonnet", "Sonnet (gründlicher)"]]) sel.append(el("option", { value: w, text: t, selected: E.helfer_claude === w }));
    sel.onchange = () => speichern({ helfer_claude: sel.value });
    g.append(opt("Claude-Modell", "Läuft über dein Claude-Abo mit Claude Code, ohne Werkzeuge und ohne Zugriff auf Dateien. Verbraucht etwas von deinem Nutzungs-Kontingent.", sel));
  }
  if (braucht.includes("lokal")) {
    const adr = el("input.eingabe", { value: E.lokal_adresse, style: "width:230px", spellcheck: false });
    adr.onchange = () => speichern({ lokal_adresse: adr.value.trim() });
    const mod = el("input.eingabe", { value: E.lokal_modell, placeholder: "z. B. qwen2.5:7b", style: "width:160px", spellcheck: false });
    mod.onchange = () => speichern({ lokal_modell: mod.value.trim() });
    g.append(opt("Lokales Sprachmodell", "Ollama oder LM Studio auf diesem PC. Kostet nichts, braucht aber selbst Grafikspeicher. Ollama: 127.0.0.1:11434/v1 · LM Studio: 127.0.0.1:1234/v1", adr, mod));
  }
  if (braucht.some(b => b !== "aus")) {
    g.append(opt("Erst arbeiten, wenn Claude ruht", "Der Schreiber startet nur, wenn Claude so lange nichts gefragt wurde und kein Einlesen läuft. Was liegen bleibt, holt er beim nächsten Mal nach, egal wann der PC an ist.",
      feldSegment("ruhe_min", [[5, "5 Min."], [10, "10 Min."], [30, "30 Min."]], wegeNeu)));
  }
}
function lernenOptionen() {
  const g = el("div.gruppe-opt");
  wegLernen = el("div"); wegKarten = el("div");
  g.append(opt("Aus Chats lernen", "Liest jedes Gespräch einmal und trägt nur neue, dauerhaft gültige Fakten ein. Startet erst ab dem Einschalten; ältere Chats bleiben unberührt.", schreiberWahl("lernen")));
  g.append(el("div.weg-box", {}, wegLernen));
  g.append(opt("Übersichtskarten schreiben", "Hat sich in einem Bereich (z. B. „Projekte“) etwas geändert, wird eine kurze Übersicht dazu neu geschrieben. Bereiche mit weniger als 3 Dokumenten bekommen keine.", schreiberWahl("verdichten")));
  g.append(el("div.weg-box", {}, wegKarten));
  schreiberBox = el("div.gruppe-opt");
  g.append(schreiberBox);
  schreiberFelder();
  wegeNeu();
  g.append(hinweis("undo", "Alles Gelernte steht auf der Seite „Gelernt“ und lässt sich dort einzeln zurücknehmen. Deine eigenen Notizen werden nie verändert."));
  return g;
}

// ============================ wizard ============================
const SEITEN = [
  ["Willkommen", () => [
    el("h1", { text: "Ein Gedächtnis für Claude Code" }),
    el("p.unter", { text: "Neurogram merkt sich dein Wissen und gibt Claude bei jeder Frage die passenden Stellen." }),
    el("div.fluss", {},
      el("div.knoten", {}, ico("folder", "gross"), el("b", { text: "Dein Wissen" }), el("span", { text: "Notizen, alte Chats" })), ico("arrow", "pfeil"),
      el("div.knoten.akzent", {}, ico("logo", "gross"), el("b", { text: "Neurogram" }), el("span", { text: "ordnet, verknüpft, findet" })), ico("arrow", "pfeil"),
      el("div.knoten", {}, ico("chat", "gross"), el("b", { text: "Claude Code" }), el("span", { text: "bekommt nur das Passende" }))),
    el("div.fakten", {},
      el("div", {}, ico("lock"), el("b", { text: "Lokal" }), el("span", { text: "Alles bleibt auf diesem PC" })),
      el("div", {}, ico("book"), el("b", { text: "Reader" }), el("span", { text: "Wissen lesen wie in Obsidian" })),
      el("div", {}, ico("graph"), el("b", { text: "Grafik" }), el("span", { text: "Sehen, wie es wächst" }))),
  ]],
  ["Wissen", () => [el("h1", { text: "Woher kommt das Wissen?" }), el("p.unter", { text: "Neurogram liest nur. Deine Dateien bleiben unverändert." }), wissenQuellen(),
    hinweis("info", "Nichts gewählt? Dann startet Neurogram leer und füllt sich über Claude.")]],
  ["Suchmodell", () => [el("h1", { text: "Womit soll gesucht werden?" }), el("p.unter", { text: "Das Suchmodell rechnet jeden Abschnitt einmal in Zahlen um. Später jederzeit wechselbar, auch gegen ein eigenes." }), modellKarten(), modellOptionen()]],
  ["Claude Code", () => [el("h1", { text: "Was bekommt Claude?" }), el("p.unter", { text: "Mehr Erinnerungen geben besseren Überblick, kosten aber Token." }), claudeOptionen()]],
  ["Lernen", () => [el("h1", { text: "Soll Neurogram selbst dazulernen?" }), el("p.unter", { text: "Dafür braucht es einen Schreiber, der Text versteht. Ohne Schreiber bleibt alles wie eingelesen." }), lernenOptionen()]],
  ["Überblick", () => [el("h1", { text: "Das passiert jetzt" }), el("p.unter", { text: "Mit „Einrichten“ geht es los. Das Fenster darf danach zu, es läuft im Hintergrund weiter." }), ueberblick()]],
  ["Einrichten", () => [el("h1", { text: "Wird eingerichtet" }), el("p.unter", { text: "Du kannst das Fenster schließen. Neurogram arbeitet im Infobereich unten rechts weiter." }), ablauf()]],
];
function ueberblick() {
  const t = el("table.tab");
  const zeile = (i, a, b, c) => t.append(el("tr", {}, el("td", {}, ico(i)), el("td", { text: a }), el("td.leise", { text: b }), el("td.r", { text: c })));
  const m = MODELLE[E.suchmodell];
  if (E.suchmodell) {
    const mi = modellInfo(E.suchmodell);
    zeile("down", `Suchmodell ${m ? m.name : E.suchmodell} ${mi.da ? "prüfen" : "laden"}`, L.modelle_ordner, mi.da ? "schon da" : m.werte[2][1]);
    if (E.nachsortieren) zeile("down", `Nachsortierer ${modellInfo(SORTIERER).da ? "prüfen" : "laden"}`, L.modelle_ordner, modellInfo(SORTIERER).da ? "schon da" : "1,1 GB");
  }
  zeile("db", "Wissensdatei anlegen", L.daten, "");
  const was = [E.notizen && `${zahl(L.notizen_zahl)} Notizen`, E.verlaeufe && `${zahl(L.verlaeufe_zahl)} Chats`].filter(Boolean).join(" und ");
  if (was) zeile("folder", `${was} einlesen`, "nur lesen", "");
  if (uebernehmen) zeile("db", "Altes Gedächtnis übernehmen", "alte Datei bleibt", "");
  if (E.claude) zeile("plug", "Mit Claude Code verbinden", "Benutzer-Einstellungen von Claude Code", "");
  const auto = schalter(E.autostart, v => (E.autostart = v));
  auto.classList.add("mini");
  t.append(el("tr", {}, el("td", {}, ico("play")), el("td", { text: "Mit Windows starten" }), el("td.leise", { text: "nur für dein Konto" }), el("td.r", {}, auto)));
  return el("div", {}, t, el("div", { style: "height:10px" }), hinweis("undo", "Über „Apps“ in Windows lässt sich alles wieder entfernen. Deine Notizen bleiben unberührt."));
}
const SCHRITTE = [
  ["modelle", "Suchmodell bereitstellen", "Damit Neurogram nach Bedeutung suchen kann, nicht nur nach Wörtern."],
  ["claude", "Claude Code verbinden", "Claude bekommt ab jetzt passende Erinnerungen."],
  ["dienst", "Hintergrund-Dienst starten", "Lädt das Suchmodell und hält es bereit."],
  ["einlesen", "Wissen einlesen und verstehen", "Notizen und Chats werden in Abschnitte zerlegt und einmal umgerechnet. Dauert beim ersten Mal am längsten."],
];
function ablauf() {
  const ol = el("ol.ablauf");
  for (const [id, t, s] of SCHRITTE) ol.append(el("li", { "data-s": id }, el("span.st"), el("div", {}, el("b", { text: t }), el("span", { text: s }), el("div.balken", { hidden: true }, el("i"))), el("em")));
  return ol;
}
function schrittSetzen(id, stand, text, anteil) {
  const li = $(`.ablauf li[data-s="${id}"]`);
  if (!li) return;
  const vorher = SCHRITTE.findIndex(s => s[0] === id);
  $$(".ablauf li").forEach((x, i) => { if (i < vorher && !x.classList.contains("fertig")) { x.className = "fertig"; $(".st", x).replaceChildren(ico("check")); $(".balken", x).hidden = true; } });
  li.className = stand;
  $(".st", li).replaceChildren(stand === "fertig" ? ico("check") : stand === "laeuft" ? el("i.dreh") : "");
  $("em", li).textContent = text || "";
  const b = $(".balken", li);
  b.hidden = !(stand === "laeuft" && anteil != null);
  if (anteil != null) $("i", b).style.width = Math.round(anteil * 100) + "%";
}

let seite = 0;
function assistent() {
  imAssistent = true;
  $("#assistent").hidden = false;
  $("#a-version").textContent = "Version " + L.version;
  const liste = $("#schrittliste"), punkte = $("#punkte");
  SEITEN.forEach(([n]) => { liste.append(el("li", { text: n })); punkte.append(el("i")); });
  $("#weiter").onclick = () => {
    if (seite === SEITEN.length - 2) return einrichtenStarten();
    if (seite === SEITEN.length - 1) return fertig();
    zeige(seite + 1);
  };
  $("#zurueck").onclick = () => zeige(seite - 1);
  zeige(0);
}
function zeige(n) {
  seite = Math.max(0, Math.min(SEITEN.length - 1, n));
  $$(".seite", $("#a-seiten")).forEach(s => s.remove());
  const s = el("section.seite.an", {}, ...SEITEN[seite][1]());
  $("#a-seiten").prepend(s);
  $$("#schrittliste li").forEach((x, i) => { x.classList.toggle("an", i === seite); x.classList.toggle("fertig", i < seite); x.onclick = seite < SEITEN.length - 1 && i < SEITEN.length - 1 ? () => zeige(i) : null; });
  $$("#punkte i").forEach((p, i) => p.classList.toggle("an", i === seite));
  $("#zurueck").style.visibility = seite === 0 || seite === SEITEN.length - 1 ? "hidden" : "visible";
  $("#weiter").textContent = ["Los geht's", "Weiter", "Weiter", "Weiter", "Weiter", "Einrichten", "Im Hintergrund weiter"][seite];
  $("#weiter").disabled = false;
}
let einrichtenLaeuft = false;
function einrichtenStarten() {
  zeige(SEITEN.length - 1);
  einrichtenLaeuft = true;
  if (!E.suchmodell) schrittSetzen("modelle", "fertig", "ohne Modell");
  invoke("einrichten", { auswahl: { einstellungen: E, uebernehmen } });
  // After the service started it reads the knowledge; follow its progress.
  const uhr = setInterval(async () => {
    if (!einrichtenLaeuft) return clearInterval(uhr);
    const s = await invoke("status").catch(() => ({ aus: true }));
    if (!$(".ablauf li[data-s=dienst].fertig")) return;
    if (s.aus || !s.fortschritt) return schrittSetzen("einlesen", "laeuft", "Warte auf den Hintergrund-Dienst …");
    const f = s.fortschritt;
    if (f.laeuft) schrittSetzen("einlesen", "laeuft", f.text || "Läuft …", f.gesamt ? f.fertig / f.gesamt : null);
    else if (s.letzter_fehler) {
      schrittSetzen("einlesen", "", "Fehler, neuer Versuch in einer Minute");
      const z = $(".seite.an .fehlerzeile") || $(".seite.an").appendChild(el("div.fehlerzeile"));
      z.textContent = s.letzter_fehler;
    }
    else if (!s.letzter_abgleich) schrittSetzen("einlesen", "laeuft", "Startet gleich …");
    else if (s.letzter_abgleich) {
      $(".seite.an .fehlerzeile")?.remove();
      schrittSetzen("einlesen", "fertig", `${zahl(s.abschnitte)} Abschnitte`);
      $("#weiter").textContent = "Fertig";
      einrichtenLaeuft = false;
    }
  }, 1500);
}
function fertig() { location.reload(); }

// ============================ settings ============================
const BEREICHE = [
  ["uebersicht", "Übersicht", "home"],
  ["modelle", "Suchmodell", "chip"],
  ["claude", "Claude Code", "plug"],
  ["kern", "Kern", "core"],
  ["lernen", "Lernen und Karten", "learn"],
  ["gelernt", "Gelernt", "spark"],
  ["wissen", "Allgemein", "gear"],
];
let aktiv = "uebersicht", S = null;
function haupt() {
  $("#haupt").hidden = false;
  for (const [id, t, i] of BEREICHE) {
    const b = el("button", { "data-b": id }, ico(i), t);
    if (id === "gelernt") b.append(el("span.zahl", { id: "gelernt-zahl", hidden: true }));
    b.onclick = () => zeigeBereich(id);
    $("#nav").append(b);
  }
  $("#o-reader").onclick = () => invoke("fenster_oeffnen", { wer: "reader" });
  $("#o-grafik").onclick = () => invoke("fenster_oeffnen", { wer: "grafik" });
  zeigeBereich(location.hash.slice(1) || "uebersicht");
  addEventListener("hashchange", () => zeigeBereich(location.hash.slice(1) || "uebersicht"));
  statusHolen();
  setInterval(statusHolen, 3000);
}
function kopf(titel, text, ...rechts) {
  return el("div.kopf", {}, el("div", {}, el("h2", { text: titel }), text ? el("span.leise", { text }) : null), rechts.length ? el("div.zeile", {}, ...rechts) : null);
}
async function zeigeBereich(id) {
  aktiv = id;
  $$("#nav button").forEach(b => b.classList.toggle("an", b.dataset.b === id));
  const sek = el("section.bereich.an", { id: "b-" + id });
  $("#bereiche").replaceChildren(sek);
  const bau = BAU[id];
  if (bau) sek.append(...(await bau()).filter(Boolean));
}
const BAU = {
  async uebersicht() {
    const g = (await invoke("gelernt")).filter(x => !x.zurueck).slice(0, 5);
    const k = await invoke("dienst", { pfad: "/karten", daten: {} }).catch(() => null);
    const s = S || {};
    const kachel = (a, b, c) => el("div.kachel", { "data-k": a }, el("span", { text: a }), el("b", { text: b }), el("em", { text: c }));
    const lernListe = el("ul.liste");
    if (!g.length) lernListe.append(el("li.leise", { text: E.lernen === "aus" ? "Lernen ist aus. Einschalten unter „Lernen und Karten“." : "Noch nichts gelernt." }));
    for (const x of g) lernListe.append(el("li", {}, el("span.tag." + (x.art === "neu" ? "neu" : x.art === "karte" ? "ok" : "geaendert"), { text: x.art === "neu" ? "Neu" : x.art === "karte" ? "Karte" : "Ergänzt" }), el("span.ellipse.wachs", { text: x.titel }), el("em", { text: datum(x.zeit) })));
    const kartenListe = el("ul.liste");
    if (!k) kartenListe.append(el("li.leise", { text: "Dienst nicht erreichbar." }));
    else {
      for (const w of k.wartet.slice(0, 4)) kartenListe.append(el("li", {}, el("span.tag.warte", { text: "Wartet" }), el("span.wachs", { text: w.bereich }), el("em", { text: E.verdichten === "aus" ? "Karten aus" : "wenn Claude ruht" })));
      for (const f of k.fertig.slice(0, 6 - Math.min(4, k.wartet.length))) kartenListe.append(el("li", {}, el("span.tag.ok", { text: "Aktuell" }), el("span.wachs", { text: f.bereich }), el("em", { text: datum(f.stand) })));
      if (!k.wartet.length && !k.fertig.length) kartenListe.append(el("li.leise", { text: "Noch keine Bereiche mit 3 oder mehr Dokumenten." }));
    }
    const offen = (wer, i, t, u) => { const b = el("button", {}, ico(i), el("span", {}, el("b", { text: t }), el("em", { text: u }))); b.onclick = () => invoke("fenster_oeffnen", { wer }); return b; };
    return [
      el("div.kacheln", {},
        kachel("Notizen", zahl(s.quellen?.wissen), s.eigene ? `+ ${zahl(s.eigene)} von Neurogram` : "aus deinem Ordner"),
        kachel("Chats", zahl(s.quellen?.chat), "Claude-Code-Gespräche"),
        kachel("Abschnitte", zahl(s.abschnitte), E.suchmodell ? (MODELLE[E.suchmodell]?.name || E.suchmodell) : "nur Stichwörter"),
        kachel("Verbindungen", zahl(s.verbindungen), `${zahl(s.dinge)} Dinge erkannt`)),
      el("div.grosse-oeffner", {}, offen("reader", "book", "Reader", "Wissen lesen, durchsuchen, verlinkt folgen"), offen("grafik", "graph", "Grafik", "Sehen, wie dein Gedächtnis wächst")),
      el("div.zwei", {},
        el("div.karte", {}, el("h3", {}, ico("spark"), "Zuletzt gelernt"), lernListe),
        el("div.karte", {}, el("h3", {}, ico("cards"), "Übersichtskarten"), kartenListe)),
      await wachstum(),
    ];
  },
  modelle: () => [
    kopf("Suchmodell", "Rechnet jeden Abschnitt einmal in Zahlen um. Beim Wechsel wird alles einmal neu umgerechnet; das alte Modell bleibt gespeichert."),
    modellKarten(), modellOptionen(),
    el("div.zeile.leise.klein", {}, ico("folder"), el("span.ellipse.wachs", { text: L.modelle_ordner }), ordnerKnopf(L.modelle_ordner)),
  ],
  claude: () => [kopf("Claude Code", "Was Claude von Neurogram bekommt und wann."), claudeOptionen()],
  async kern() {
    const liste = await invoke("kern_liste");
    const box = el("div.kernliste");
    const zaehler = el("span.zaehler", { style: "white-space:nowrap" }), balken = el("div.leistebalken", { style: "width:180px" }, el("i"));
    const speichernKnopf = el("button.btn.pri.klein", { text: "Speichern", disabled: true });
    const zaehlen = () => {
      const z = $$("input", box).reduce((s, i) => s + i.value.length + 3, 0), t = Math.round(z / 4);
      zaehler.replaceChildren(el("b", { text: zahl(t) }), ` von ${zahl(E.kern_token)} Token`);
      balken.classList.toggle("voll", t > E.kern_token);
      $("i", balken).style.width = Math.min(100, t / E.kern_token * 100) + "%";
    };
    const zeile = text => {
      const i = el("input.eingabe", { value: text, placeholder: "z. B. Antworte auf Deutsch und kurz." });
      i.oninput = () => { speichernKnopf.disabled = false; zaehlen(); };
      const weg = el("button.icoknopf", { title: "Zeile entfernen" }, ico("x"));
      weg.onclick = () => { z.remove(); speichernKnopf.disabled = false; zaehlen(); };
      const z = el("div.zeile", {}, i, weg);
      box.append(z);
      return i;
    };
    liste.forEach(k => zeile(k.text));
    const neu = el("button.btn.klein", {}, ico("plus"), "Zeile");
    neu.onclick = () => zeile("").focus();
    speichernKnopf.onclick = async () => {
      await invoke("kern_speichern", { texte: $$("input", box).map(i => i.value) });
      speichernKnopf.disabled = true; melde("Kern gespeichert");
    };
    zaehlen();
    return [
      kopf("Kern", "Feste Fakten, die immer gelten. Claude bekommt sie zu Beginn jeder Sitzung, ohne danach zu suchen. Claude kann selbst Zeilen ergänzen.", zaehler, balken),
      E.kern_an ? null : hinweis("info", "Der Kern ist ausgeschaltet. Einschalten unter „Claude Code“."),
      box, el("div.zeile", {}, neu, el("span.wachs"), speichernKnopf),
    ];
  },
  lernen: async () => {
    const k = await invoke("dienst", { pfad: "/karten", daten: {} }).catch(() => null);
    const jetzt = el("button.btn.klein", {}, ico("play"), "Jetzt ausführen");
    jetzt.disabled = E.lernen === "aus" && E.verdichten === "aus";
    jetzt.onclick = async () => {
      jetzt.disabled = true; jetzt.lastChild.textContent = "Läuft …";
      try { const r = await invoke("dienst", { pfad: "/helfer", daten: {} }); melde(r.text || "Fertig"); } catch (e) { melde(String(e), true); }
      zeigeBereich("lernen");
    };
    const st = el("span.leise.klein", { text: k ? k.helfer : "" });
    return [kopf("Lernen und Karten", "Neurogram ergänzt sein Wissen selbst, wenn du das willst. Nie nachts, nur wenn der PC an ist und Claude ruht.", st, jetzt), lernenOptionen()];
  },
  async gelernt() {
    const g = await invoke("gelernt");
    const t = el("table.tab.gelernt");
    const ARTEN = { neu: ["neu", "Neu"], geaendert: ["geaendert", "Ergänzt"], karte: ["ok", "Karte"] };
    for (const x of g) {
      const [kl, name] = ARTEN[x.art] || ["warte", x.art];
      const zurueck = el("button.btn.klein", { text: x.zurueck ? "Zurückgenommen" : "Zurücknehmen", disabled: !!x.zurueck });
      zurueck.onclick = async () => {
        try { await invoke("dienst", { pfad: "/zuruecknehmen", daten: { id: x.id } }); melde("Zurückgenommen"); zeigeBereich("gelernt"); } catch (e) { melde(String(e), true); }
      };
      t.append(el("tr" + (x.zurueck ? ".zurueck" : ""), {},
        el("td", {}, el("span.tag." + kl, { text: name })),
        el("td", {}, el("details", {}, el("summary", { text: x.titel }), el("pre", { text: x.nachher || "" }))),
        el("td.leise", { text: x.herkunft || "" }),
        el("td.leise", { text: datum(x.zeit), style: "white-space:nowrap" }),
        el("td", {}, zurueck)));
    }
    return [kopf("Gelernt", "Alles, was Neurogram oder Claude selbst eingetragen haben. Zurücknehmen stellt den Stand davor wieder her."),
      g.length ? t : el("div.leer-hinweis", { text: "Noch nichts. Sobald Claude sich etwas merkt oder Lernen an ist, erscheint es hier." })];
  },
  wissen: () => {
    const db = el("div.opt", {}, el("div.ot", {}, el("b", { text: "Wissensdatei" }), el("span.pfad", { text: L.datenbank })), el("div.steuer", {}, el("span.leise", { text: groesse(L.datenbank_mb) }), ordnerKnopf(L.daten)));
    const lesen = el("button.btn.klein", {}, ico("refresh"), "Jetzt einlesen");
    lesen.onclick = () => { invoke("dienst", { pfad: "/import", daten: {} }).catch(e => melde(String(e), true)); melde("Einlesen gestartet"); };
    return [
      kopf("Allgemein", "Woher das Wissen kommt und wie Neurogram läuft.", lesen),
      wissenQuellen(),
      el("div.gruppe-opt", {},
        db,
        opt("Mit Windows starten", "Startet unsichtbar im Infobereich, damit Claude sofort Erinnerungen bekommt.", feldSchalter("autostart")),
        opt("Hintergrund-Dienst", "Sucht, liest neue Notizen ein und hält das Suchmodell bereit.", el("span.leise", { id: "dienst-text", text: S && !S.aus ? "läuft" : "aus" }), dienstKnopf()),
        opt("Version", `Neurogram ${L.version} · installiert ${L.installiert_fuer === "alle" ? "für alle Benutzer" : L.installiert_fuer === "benutzer" ? "für dein Konto" : "als Entwicklungsstand"}`, ordnerKnopf(L.programm))),
    ];
  },
};
/** Bar chart: new notes and chats per month over the last 12 months. */
async function wachstum() {
  const d = await invoke("grafik_daten").catch(() => null);
  if (!d) return null;
  const monate = [], jetzt = new Date();
  for (let i = 11; i >= 0; i--) { const m = new Date(jetzt.getFullYear(), jetzt.getMonth() - i, 1); monate.push(`${m.getFullYear()}-${String(m.getMonth() + 1).padStart(2, "0")}`); }
  const notizen = Object.fromEntries(monate.map(m => [m, 0])), chats = Object.fromEntries(monate.map(m => [m, 0]));
  for (const k of d.knoten) { if (k.art && k.art !== "wissen") continue; const m = (k.datum || "").slice(0, 7); if (m in notizen) notizen[m]++; }
  for (const c of d.chats || []) if (c.monat in chats) chats[c.monat] = c.zahl;
  const max = Math.max(1, ...monate.map(m => notizen[m] + chats[m]));
  const reihe = el("div.saeulen");
  for (const m of monate) {
    const [j, mm] = m.split("-");
    const name = new Date(+j, +mm - 1, 1).toLocaleDateString("de-DE", { month: "short" });
    reihe.append(el("div.saeule", { title: `${name} ${j}: ${notizen[m]} Notizen, ${chats[m]} Chats` },
      el("div.stapel", {}, el("i.chat", { style: `height:${chats[m] / max * 100}%` }), el("i.notiz", { style: `height:${notizen[m] / max * 100}%` })),
      el("span", { text: name })));
  }
  return el("div.karte.wachstum", {},
    el("h3", {}, ico("graph"), "Neu pro Monat", el("span.legende", {}, el("i.notiz"), "Notizen", el("i.chat"), "Chats")),
    reihe);
}
function ordnerKnopf(p) { const b = el("button.icoknopf", { title: "Ordner öffnen" }, ico("folder")); b.onclick = () => invoke("ordner_oeffnen", { pfad: p }); return b; }
function dienstKnopf() { const b = el("button.btn.klein", { text: "Starten" }); b.onclick = () => { invoke("dienst_starten"); melde("Dienst startet …"); }; return b; }

async function statusHolen() {
  S = await invoke("status").catch(() => ({ aus: true }));
  const box = $("#status"), p = $(".punkt", box), b = $("b", box), sp = $("span", box);
  if (S.aus) { p.className = "punkt aus"; b.textContent = "Dienst aus"; sp.textContent = "Claude bekommt nichts"; }
  else if (S.fortschritt && S.fortschritt.laeuft) {
    p.className = "punkt arbeitet"; b.textContent = "Liest ein";
    const f = S.fortschritt;
    sp.textContent = f.gesamt ? `${Math.round(f.fertig / f.gesamt * 100)} % · ${f.text.split(":")[0]}` : f.text;
  } else {
    p.className = "punkt ok"; b.textContent = "Bereit";
    sp.textContent = (S.suchmodell ? (MODELLE[S.suchmodell]?.name || S.suchmodell) + (S.geladen ? " · " + S.geraet : " · entladen") : "nur Stichwörter");
  }
  // the overview may have been built while the service was still starting: keep its numbers live
  if (!S.aus) for (const [k, v] of [["Notizen", S.quellen?.wissen], ["Chats", S.quellen?.chat], ["Abschnitte", S.abschnitte], ["Verbindungen", S.verbindungen]]) {
    const b = $(`.kachel[data-k="${k}"] b`);
    if (b && v != null) b.textContent = zahl(v);
  }
  const z = $("#gelernt-zahl");
  if (z) { z.hidden = !S.gelernt_neu; z.textContent = S.gelernt_neu || ""; }
}

hoeren("fortschritt", p => {
  if (imAssistent) {
    if (p.schritt === "modelle") schrittSetzen("modelle", p.fertig >= p.gesamt && p.text === "Fertig" ? "fertig" : "laeuft", p.gesamt > 1 ? `${groesse(p.fertig / 1e6)} von ${groesse(p.gesamt / 1e6)}` : "", p.gesamt > 1 ? p.fertig / p.gesamt : null);
    else if (p.schritt === "claude" || p.schritt === "dienst") schrittSetzen(p.schritt, p.fertig >= p.gesamt ? "fertig" : "laeuft", p.fertig >= p.gesamt ? "" : p.text);
    return;
  }
  if (p.schritt === "modelle" && laedt) {
    const i = $(`.modell[data-n="${laedt}"] .leistebalken i`) || $(".modell .leistebalken i");
    if (i && p.gesamt) i.style.width = Math.round(p.fertig / p.gesamt * 100) + "%";
  }
  if (p.schritt === "modell_fertig") {
    laedt = null;
    const f = nachLaden; nachLaden = null;
    invoke("lage").then(l => { L = l; if (f) f(); melde(`${MODELLE[p.text]?.name || p.text} ist geladen`); if (aktiv === "modelle") zeigeBereich("modelle"); });
  }
});
hoeren("fehler", t => {
  melde(t, true);
  if (laedt) { laedt = null; nachLaden = null; if (aktiv === "modelle") zeigeBereich("modelle"); }
  if (imAssistent) { const l = $(".ablauf li.laeuft"); if (l) { l.className = ""; $("em", l).textContent = "Fehler"; } $(".seite.an").append(el("div.fehlerzeile", { text: t })); einrichtenLaeuft = false; }
});

(async () => {
  L = await invoke("lage");
  E = L.einstellungen;
  if (E.eingerichtet) haupt(); else assistent();
})();
