// Settings window: first-start wizard, afterwards all settings. The same builders serve both;
// in the wizard changes are collected, afterwards every change is saved at once.
let L = null, E = null, imAssistent = false, uebernehmen = false;

// --- models: texts and sizes come from the program's catalogue (L.modelle) ------------------
/** Display name of the search model (a folder, or the model behind an address). */
function mName(n) {
  if (n === "@schnittstelle") return E.such_anbieter ? E.such_anbieter.modell : "Schnittstelle";
  return (L.modelle.find(m => m.name === n) || {}).titel || n || "Ohne Modell";
}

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
  notiz.append(haken, ico("folder", "gross"), el("div.wt", {}, el("b", { text: "Notizen-Ordner" }), pfad, el("span", { text: E.wissen_ort === "datenbank" ? "Wird nicht mehr abgeglichen: die Datenbank ist das Original." : "Markdown-Dateien, z. B. ein Obsidian-Tresor. Wird nur gelesen." })), zahlNotiz, aendern);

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

// --- where the knowledge lives: notes folder or the knowledge file ---------------------------
/** A small window over the page: title, content, buttons. Returns a function that closes it. */
function fensterchen(titel, inhalt, knoepfe) {
  const zu = () => schleier.remove();
  const schleier = el("div.schleier", {}, el("div.dialog", { role: "dialog", "aria-label": titel },
    el("div.dkopf", {}, el("h2", { text: titel }), (() => { const x = el("button.icoknopf", { title: "Schließen" }, ico("x")); x.onclick = zu; return x; })()),
    el("div.dinhalt", {}, ...inhalt), el("div.dfuss", {}, ...knoepfe)));
  schleier.onmousedown = e => { if (e.target === schleier) zu(); };
  schleier.onkeydown = e => { if (e.key === "Escape") zu(); };
  document.body.append(schleier);
  return zu;
}
function schritt(icon, titel, text) { return el("div.dschritt", {}, ico(icon), el("div", {}, el("b", { text: titel }), el("span", { text }))); }
function ortKarte() {
  const db = E.wissen_ort === "datenbank";
  const knopf = el("button.btn.klein" + (db ? "" : ".pri"), { text: db ? "Zurück zum Notizen-Ordner" : "Auf Datenbank umstellen" });
  knopf.onclick = () => (db ? zurueckDialog() : umstiegDialog());
  const aus = el("button.btn.klein", { title: "Schreibt jede Notiz als Markdown-Datei in einen Ordner deiner Wahl. Die Wissensdatei bleibt, wie sie ist." }, ico("down"), "Als Markdown ausgeben");
  aus.onclick = async () => {
    if (!TAURI) return melde("In der Vorschau nicht möglich");
    const p = await TAURI.dialog.open({ directory: true, title: "Ordner für die Markdown-Dateien" });
    if (!p) return;
    try { const n = await invoke("ausgeben", { ordner: p }); melde(`${zahl(n)} Notizen geschrieben`); } catch (e) { melde(String(e), true); }
  };
  const seite = (an, icon, titel, text) => el("div.ortseite" + (an ? ".an" : ""), {}, ico(icon, "gross"), el("div", {}, el("b", { text: titel }), el("span", { text })), an ? el("span.marke-klein", { text: "Original" }) : null);
  return el("div.ort", {},
    el("div.ortwahl", {},
      seite(!db, "folder", "Notizen-Ordner", "Deine Markdown-Dateien sind das Original. Neurogram liest sie jede Minute und sucht darin."),
      ico("arrow", "pfeil"),
      seite(db, "db", "Datenbank", "Die Wissensdatei ist das Original. Claude liest, schreibt und ändert direkt darin, ohne Dateien.")),
    el("div.zeile", {}, el("span.leise.klein.wachs", { text: db ? "Der Notizen-Ordner wird nicht mehr abgeglichen. Er liegt unverändert da." : "Umstellen kostet nichts und lässt sich zurücknehmen. Vorher wird erklärt, was passiert." }), aus, knopf));
}
async function umstiegDialog() {
  let st;
  try { st = await invoke("umstieg_stand"); } catch (e) { return melde("Der Dienst antwortet nicht: " + e, true); }
  const md = st.claude_md, fremd = md.vorhanden && !md.unsere;
  const mdHaken = el("input", { type: "checkbox", checked: fremd && !md.alt_vorhanden, disabled: !fremd || md.alt_vorhanden });
  const regeln = el("div.regeln");
  const gewaehlt = new Set();
  const zaehler = el("span.leise.klein");
  const zaehlen = () => zaehler.textContent = gewaehlt.size ? `${gewaehlt.size} gewählt · ${token([...gewaehlt].join(" ").length / 4)} zu jedem Sitzungsbeginn` : "nichts gewählt";
  for (const r of md.regeln || []) {
    const h = el("input", { type: "checkbox" });
    h.onchange = () => { h.checked ? gewaehlt.add(r) : gewaehlt.delete(r); zaehlen(); };
    regeln.append(el("label", {}, h, el("span", { text: r })));
  }
  zaehlen();
  const mdBox = el("div.dblock" + (fremd ? "" : ".aus"), {},
    el("label.dhaken", {}, mdHaken, el("div", {}, el("b", { text: "CLAUDE.md ersetzen" }),
      el("span", { text: !md.vorhanden ? "Du hast keine CLAUDE.md. Es wird nichts angelegt." : md.unsere ? "Ist schon die kurze Anweisung von Neurogram."
        : md.alt_vorhanden ? "Es gibt schon eine CLAUDE.md.old. Bitte zuerst wegräumen, dann geht dieser Schritt."
        : "Deine bisherige Anweisung wird zu CLAUDE.md.old umbenannt. An ihre Stelle kommt eine kurze englische, die Claude nur noch sagt, wie es Neurogram benutzt." }))),
    fremd && (md.regeln || []).length ? el("div.regelkopf", {}, el("b", { text: "Was soll Claude weiterhin immer wissen?" }), zaehler) : null,
    fremd && (md.regeln || []).length ? el("span.leise.klein", { text: "Das stand bisher in deiner CLAUDE.md. Angehakte Zeilen kommen in den Kern und gelten weiter in jeder Sitzung. Regeln über den Notizen-Ordner brauchst du nicht mehr." }) : null,
    fremd && (md.regeln || []).length ? regeln : null);
  const los = el("button.btn.pri", { text: "Jetzt umstellen" });
  const ab = el("button.btn", { text: "Abbrechen" });
  const zu = fensterchen("Auf Datenbank umstellen", [
    el("p.dtext", { text: "Bisher sind deine Markdown-Dateien das Original und die Wissensdatei nur ihr Suchregister. Nach dem Umstellen ist es umgekehrt." }),
    schritt("refresh", "1. Letzter Abgleich", `Der Notizen-Ordner wird noch einmal gelesen. Dann stehen alle ${zahl(st.notizen)} Notizen mit vollem Text in der Wissensdatei.`),
    schritt("db", "2. Die Wissensdatei wird das Original", "Der Ordner wird ab dann nicht mehr gelesen. Er bleibt unverändert liegen; was du dort noch änderst, kommt nicht mehr an."),
    schritt("plug", "3. Claude arbeitet direkt in der Datenbank", "Mit den Werkzeugen merken, aendern und loeschen. Das spart Token: Claude muss keine ganzen Dateien mehr lesen und zurückschreiben."),
    schritt("undo", "4. Alles bleibt rücknehmbar", "Jede Änderung steht unter „Gelernt“ und lässt sich einzeln zurücknehmen. „Als Markdown ausgeben“ macht jederzeit wieder Dateien daraus, und der Weg zurück zum Ordner bleibt offen."),
    st.ohne_text ? hinweis("info", `${zahl(st.ohne_text)} ältere Notizen haben noch keinen Volltext. Der letzte Abgleich holt ihn nach.`) : null,
    mdBox,
  ], [ab, los]);
  ab.onclick = zu;
  los.onclick = async () => {
    los.disabled = ab.disabled = true; los.textContent = "Stellt um …";
    try {
      await invoke("umstieg", { wahl: { ziel: "datenbank", claude_md: mdHaken.checked, kern: [...gewaehlt] } });
      E.wissen_ort = "datenbank"; zu(); melde("Umgestellt · Dienst startet neu"); zeigeBereich("quellen");
    } catch (e) { los.disabled = ab.disabled = false; los.textContent = "Jetzt umstellen"; melde(String(e), true); }
  };
}
async function zurueckDialog() {
  let st;
  try { st = await invoke("umstieg_stand"); } catch (e) { return melde("Der Dienst antwortet nicht: " + e, true); }
  const n = st.abweichend;
  const schreiben = el("input", { type: "checkbox", checked: n > 0, disabled: !(n > 0) });
  const md = el("input", { type: "checkbox", checked: st.claude_md.unsere, disabled: !st.claude_md.unsere });
  const los = el("button.btn.pri", { text: "Zurückstellen" });
  const ab = el("button.btn", { text: "Abbrechen" });
  const zu = fensterchen("Zurück zum Notizen-Ordner", [
    el("p.dtext", { text: "Der Notizen-Ordner wird wieder das Original und jede Minute gelesen. Was in einer Datei steht, gilt dann wieder vor der Wissensdatei." }),
    el("div.dblock", {},
      el("label.dhaken", {}, schreiben, el("div", {}, el("b", { text: n == null ? "Der Notizen-Ordner ist nicht erreichbar" : `${zahl(n)} geänderte oder neue Notizen in den Ordner schreiben` }),
        el("span", { text: n == null ? "Ohne Ordner kann nichts zurückgeschrieben werden." : n ? "Diese Notizen wurden in der Datenbank geändert oder angelegt. Ohne Haken gewinnt beim nächsten Einlesen die alte Datei und die Änderung geht verloren. Mit Haken werden die Dateien überschrieben." : "Datenbank und Ordner sind gleich. Es gibt nichts zu schreiben." }))),
      el("label.dhaken", {}, md, el("div", {}, el("b", { text: "Deine frühere CLAUDE.md zurückholen" }), el("span", { text: st.claude_md.unsere ? (st.claude_md.alt_vorhanden ? "CLAUDE.md.old wird wieder zu CLAUDE.md." : "Es gibt keine CLAUDE.md.old. Die kurze Anweisung von Neurogram wird entfernt.") : "Deine CLAUDE.md ist nicht von Neurogram. Sie bleibt, wie sie ist." })))),
    hinweis("info", "Notizen, die Neurogram selbst angelegt hat (Gemerkt, Übersicht), bleiben in der Wissensdatei."),
  ], [ab, los]);
  ab.onclick = zu;
  los.onclick = async () => {
    los.disabled = ab.disabled = true; los.textContent = "Stellt zurück …";
    try {
      const r = await invoke("umstieg", { wahl: { ziel: "notizen", claude_md: md.checked, zurueckschreiben: schreiben.checked } });
      E.wissen_ort = "notizen"; zu(); melde(r.geschrieben ? `Zurückgestellt · ${zahl(r.geschrieben)} Dateien geschrieben` : "Zurückgestellt"); zeigeBereich("quellen");
    } catch (e) { los.disabled = ab.disabled = false; los.textContent = "Zurückstellen"; melde(String(e), true); }
  };
}

// --- models --------------------------------------------------------------------------------
const FERN = "@schnittstelle";
const KLASSEN = { klein: "Kleine Rechner", mittel: "Laptop und Büro-PC", gross: "PC mit Grafikkarte" };
const KLASSE_TEXT = { klein: "Raspberry Pi 5, ältere Laptops", mittel: "ab 8 GB Arbeitsspeicher", gross: "ab 4 GB Grafikspeicher oder starker Prozessor" };
const STAERKE = ["", "einfach", "solide", "gut", "sehr gut", "Spitze"];
/** Providers with an OpenAI-compatible address: [name, address, model, input_type, local, note]. */
const ANBIETER = [
  ["Ollama", "http://127.0.0.1:11434/v1", "qwen3-embedding:4b", false, true, "Läuft auf diesem PC. So gehen auch die großen Modelle, z. B. Qwen3 Embedding 4B oder 8B. Vorher in Ollama laden."],
  ["LM Studio", "http://127.0.0.1:1234/v1", "", false, true, "Läuft auf diesem PC. Modell in LM Studio laden und dort den Server starten."],
  ["NVIDIA", "https://integrate.api.nvidia.com/v1", "", true, false, "NVIDIAs eigene Modelle (build.nvidia.com). Lizenz je Modell prüfen: manche sind nur für private Nutzung."],
  ["Mistral", "https://api.mistral.ai/v1", "mistral-embed", false, false, "Anbieter aus Frankreich, Server in Europa."],
  ["OpenAI", "https://api.openai.com/v1", "text-embedding-3-large", false, false, ""],
  ["Google", "https://generativelanguage.googleapis.com/v1beta/openai", "gemini-embedding-001", false, false, ""],
  ["Jina", "https://api.jina.ai/v1", "", false, false, "Anbieter aus Berlin."],
  ["Voyage", "https://api.voyageai.com/v1", "", false, false, ""],
  ["Eigene Adresse", "", "", false, false, "Jede Adresse, die wie OpenAI antwortet (endet meist auf /v1)."],
];
let modellBox = null, modellFilter = "alle";
function modellInfo(name) { return L.modelle.find(m => m.name === name) || { name, da: false }; }
function tag(text, art, tipp) { return el("span.tag2" + (art ? "." + art : ""), { text, title: tipp }); }
/** Does this machine have what the model's class asks for? null = cannot tell. */
function passt(m) {
  const ram = L.arbeitsspeicher_mb, karte = L.grafikkarten.length > 0, vram = L.grafikspeicher_mb;
  if (m.klasse === "klein") return true;
  if (m.klasse === "mittel") return karte || (ram ? ram >= 7500 : null);
  return karte ? (vram ? vram >= 3500 : null) : (ram ? ram >= 15000 : null);
}
function rechnerZeile() {
  const t = [];
  if (L.grafikkarten[0]) t.push(L.grafikkarten[0] + (L.grafikspeicher_mb ? ` · ${Math.round(L.grafikspeicher_mb / 1024)} GB Grafikspeicher` : ""));
  else t.push("Keine Grafikkarte erkannt");
  if (L.arbeitsspeicher_mb) t.push(`${Math.round(L.arbeitsspeicher_mb / 1024)} GB Arbeitsspeicher`);
  return el("div.rechner", {}, ico("chip"), el("b", { text: "Dein Rechner" }), el("span", { text: t.join(" · ") }));
}
function modellFilterLeiste() {
  const suche = L.modelle.filter(m => m.rolle === "suche");
  const wahlen = [["alle", `Alle ${suche.length}`], ...Object.entries(KLASSEN).map(([k, t]) => [k, t])];
  const g = segment(wahlen, modellFilter, v => { modellFilter = v; $$(".mz[data-k]", modellBox).forEach(z => z.hidden = v !== "alle" && z.dataset.k !== v); });
  g.classList.add("filter");
  return g;
}
/** One dense row per model; values and state wrap below the name when the window is narrow. */
function modellZeile(m, gruppe, gewaehlt, beiWahl) {
  const n = m.name;
  const zeile = el("label.mz" + (gewaehlt ? ".an" : ""), { "data-n": n, "data-k": m.klasse, "data-g": gruppe });
  zeile.hidden = gruppe === "suchmodell" && modellFilter !== "alle" && m.klasse !== modellFilter;
  const radio = el("input", { type: "radio", name: gruppe, checked: gewaehlt });
  const wert = (a, w, tipp) => el("div", { title: tipp }, el("span", { text: a }), el("b", {}, w));
  const karte = E.grafikkarte && L.grafikkarten.length > 0;
  let werte, tags = [];
  if (m.bekannt) {
    const laden = karte ? m.laden_mb : m.laden_cpu_mb;
    werte = [
      wert("Trefferqualität", el("span.staerke", {}, el("i.balken5", { style: `--n:${m.findet}` }), STAERKE[m.findet]), `${m.findet} von 5, nach den öffentlichen Ranglisten für viele Sprachen`),
      wert(gruppe === "sortierer" ? "Kostet" : "Antwort", m.antwort),
      wert("Download", laden ? groesse(laden) : "–", laden ? (karte ? "Ausgabe für die Grafikkarte" : "kleinere Ausgabe für den Prozessor") : null),
      wert("Im Betrieb", m.speicher_mb ? groesse(m.speicher_mb) : "–", m.speicher_mb ? (karte ? "Grafikspeicher, solange das Modell geladen ist" : "Arbeitsspeicher, solange das Modell geladen ist") : null),
    ];
    const p = passt(m);
    tags = [
      tag(m.hersteller, "wer", "Hersteller"),
      tag(m.bauweise + (m.parameter_mio ? ` · ${zahl(m.parameter_mio)} Mio.` : ""), "", m.parameter_mio ? `${zahl(m.parameter_mio)} Millionen Parameter${m.zahlen ? `, ${zahl(m.zahlen)} Zahlen je Abschnitt` : ""}` : null),
      tag(m.sprache),
      m.lizenz ? tag(m.lizenz, "", m.firmen ? "Lizenz: auch in Firmen frei nutzbar" : "Lizenz: nur für private Nutzung") : null,
      n ? tag(KLASSEN[m.klasse], p === false ? "knapp" : p ? "ok" : "", `${KLASSE_TEXT[m.klasse]}${p === false ? ". Für diesen Rechner zu groß." : p ? ". Passt zu deinem Rechner." : ""}`) : null,
    ];
  } else {
    werte = [el("div"), el("div"), wert("Größe", groesse(m.mb)), wert("Art", m.art === "statisch" ? "Wort-Tabelle" : "Neuronales Netz")];
    tags = [tag("Eigenes Modell", "wer")];
  }
  const unten = el("div.ms");
  zeile.append(radio,
    el("div.mt", {}, el("div.mk", {}, el("b", { text: m.titel }), m.empfohlen ? el("span.marke-klein", { text: "Empfohlen" }) : null)),
    el("div.mw", {}, ...werte), unten,
    el("div.mu", {}, el("span.mb", { text: m.bekannt ? m.text : "Aus deinem Modelle-Ordner." }), el("div.tags", {}, ...tags)));
  zustand(unten, n, m, gruppe);
  radio.onchange = () => beiWahl(n);
  return zeile;
}
function modellKarten() {
  const box = el("div.mliste");
  modellBox = box;
  for (const m of L.modelle.filter(m => m.rolle === "suche")) box.append(modellZeile(m, "suchmodell", E.suchmodell === m.name, waehleModell));
  if (!imAssistent) box.append(anbieterZeile());
  return imAssistent ? box : el("div.mliste", {}, el("div.zeile.kopfzeile", {}, rechnerZeile(), modellFilterLeiste()), box);
}
function zustand(unten, n, m, gruppe) {
  unten.replaceChildren();
  if (n === "") { unten.append(el("span.zustand.da", { text: "Immer da" })); return; }
  if (imAssistent) { unten.append(el("span.zustand" + (m.da ? ".da" : ""), { text: m.da ? "Schon geladen" : "Wird beim Einrichten geladen" })); return; }
  if (laedt === n) { unten.append(el("span.zustand", { text: "Lädt …" }), el("div.leistebalken.wachs", {}, el("i", { style: "width:0%" }))); return; }
  if (m.da) {
    unten.append(el("span.zustand.da", { text: "Auf der Platte · " + groesse(m.mb) }));
    const benutzt = gruppe === "sortierer" ? E.sortierer === n && E.nachsortieren : E.suchmodell === n;
    if (!benutzt) {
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
  $$('.mz[data-g="suchmodell"]', modellBox).forEach(x => x.classList.toggle("an", x.dataset.n === n));
  if (imAssistent || n === "" || m.da) { speichern({ suchmodell: n }); sortiererZeile(); return; }
  // Not on disk yet: download first, switch afterwards.
  laden(n, () => { speichern({ suchmodell: n }); });
}

// --- a model behind an address (another program on this PC, or a provider) -------------------
let anbieterForm = null;
function anbieterZeile() {
  const an = E.suchmodell === FERN;
  const a = E.such_anbieter;
  const zeile = el("label.mz.fern" + (an ? ".an" : ""), { "data-n": FERN, "data-g": "suchmodell" });
  const radio = el("input", { type: "radio", name: "suchmodell", checked: an });
  const knopf = el("button.btn.klein", {}, ico("plug"), a ? "Ändern" : "Einrichten");
  knopf.onclick = e => { e.preventDefault(); anbieterForm.hidden = !anbieterForm.hidden; };
  // Picking this row only opens the form; the model in use stays marked until the address is tested.
  radio.onchange = () => {
    if (!an) { const alt = $$('.mz[data-g="suchmodell"]', modellBox).find(z => z.dataset.n === E.suchmodell); if (alt) $("input", alt).checked = true; else radio.checked = false; }
    anbieterForm.hidden = false;
  };
  zeile.append(radio,
    el("div.mt", {}, el("div.mk", {}, el("b", { text: "Über eine Schnittstelle" }))),
    el("div.ms", {}, a ? el("span.zustand" + (an ? ".da" : ""), { text: an ? `In Benutzung · ${a.modell}` : `Eingerichtet · ${a.name}` }) : null, knopf),
    el("div.mu", {}, el("span.mb", { text: "Ein anderes Programm auf diesem PC oder ein Anbieter im Netz rechnet. So laufen auch die ganz großen Modelle." }),
      el("div.tags", {}, ...["Ollama", "LM Studio", "NVIDIA", "Mistral", "OpenAI", "Google", "Jina", "Voyage"].map(t => tag(t, a && a.name === t ? "wer" : "")))));
  anbieterForm = anbieterFormular();
  anbieterForm.hidden = true;
  return el("div.fernbox", {}, zeile, anbieterForm);
}
function anbieterFormular() {
  const a = Object.assign({ name: "Ollama", adresse: ANBIETER[0][1], modell: ANBIETER[0][2], schluessel: "", eingabe_typ: false, dim: 0 }, E.such_anbieter || {});
  const f = el("div.fernform");
  const wer = el("select.eingabe");
  for (const [n] of ANBIETER) wer.append(el("option", { value: n, text: n, selected: a.name === n }));
  const adr = el("input.eingabe.breit", { value: a.adresse, spellcheck: false, placeholder: "https://…/v1" });
  const mod = el("input.eingabe", { value: a.modell, spellcheck: false, placeholder: "Modellname", list: "fern-modelle" });
  const liste = el("datalist", { id: "fern-modelle" });
  const key = el("input.eingabe", { type: "password", placeholder: a.schluessel ? "gespeichert · leer lassen behält ihn" : "Zugangsschlüssel", autocomplete: "off" });
  const typ = schalter(a.eingabe_typ, v => a.eingabe_typ = v);
  const notiz = el("span.leise.klein");
  const ergebnis = el("span.zustand");
  const lokal = () => /^https?:\/\/(127\.0\.0\.1|localhost|\[::1\])[:/]/.test(adr.value.trim());
  const warnung = el("div.hinweis.warn");
  const lage = () => {
    const v = ANBIETER.find(x => x[0] === wer.value);
    notiz.textContent = v ? v[5] : "";
    warnung.replaceChildren(ico("info"), el("span", { text: lokal()
      ? "Bleibt auf diesem PC: Texte und Fragen verlassen den Rechner nicht."
      : `Deine Texte verlassen den Rechner: Alle ${S ? zahl(S.abschnitte) : ""} Abschnitte gehen einmal zum Umrechnen an diesen Anbieter (grob ${S ? zahl(Math.round(S.abschnitte * 300 / 1e5) / 10) : "?"} Mio. Token), danach jede Frage. Passwörter und Schlüssel sind vorher entfernt.` }));
    warnung.classList.toggle("warn", !lokal());
  };
  wer.onchange = () => { const v = ANBIETER.find(x => x[0] === wer.value); if (v[1]) adr.value = v[1]; mod.value = v[2]; typ.classList.toggle("an", v[3]); a.eingabe_typ = v[3]; liste.replaceChildren(); ergebnis.textContent = ""; lage(); };
  adr.oninput = lage;
  /** The provider as typed; a newly typed key is protected first, an empty field keeps the stored one. */
  const lesen = async () => {
    const neu = key.value.trim();
    return { name: wer.value, adresse: adr.value.trim(), modell: mod.value.trim(), eingabe_typ: a.eingabe_typ, dim: a.dim || 0,
      schluessel: neu ? await invoke("schluessel_schuetzen", { klar: neu }) : (a.schluessel || "") };
  };
  const holen = el("button.btn.klein", { text: "Liste holen", title: "Fragt die Adresse, welche Modelle sie anbietet." });
  holen.onclick = async () => {
    try {
      const r = await invoke("dienst", { pfad: "/anbieter_modelle", daten: { anbieter: await lesen() } });
      const alle = r.modelle || [], such = alle.filter(m => /embed|bge|e5|arctic|gte|minilm|nomic/i.test(m));
      liste.replaceChildren(...(such.length ? such : alle).map(m => el("option", { value: m })));
      ergebnis.className = "zustand da"; ergebnis.textContent = `${(such.length ? such : alle).length} Modelle zur Auswahl`;
      mod.focus();
    } catch (x) { ergebnis.className = "zustand rot"; ergebnis.textContent = String(x); }
  };
  const pruefen = el("button.btn.klein", {}, ico("check"), "Verbindung prüfen");
  // what was typed when the check passed, and the provider as it was checked (its key protected once)
  const getippt = () => JSON.stringify([wer.value, adr.value.trim(), mod.value.trim(), key.value.trim(), a.eingabe_typ]);
  let geprueft = null, gepruefter = null;
  pruefen.onclick = async () => {
    ergebnis.className = "zustand"; ergebnis.textContent = "Prüft …";
    try {
      const an = await lesen();
      const r = await invoke("dienst", { pfad: "/anbieter_pruefen", daten: { anbieter: an } });
      geprueft = getippt(); gepruefter = an;
      ergebnis.className = "zustand da"; ergebnis.textContent = `Antwortet · ${zahl(r.zahlen)} Zahlen je Abschnitt · ${zahl(r.ms)} ms`;
    } catch (x) { geprueft = null; ergebnis.className = "zustand rot"; ergebnis.textContent = String(x); }
  };
  const nehmen = el("button.btn.klein.pri", { text: "Als Suchmodell nehmen" });
  nehmen.onclick = async () => {
    if (geprueft !== getippt()) { ergebnis.className = "zustand rot"; ergebnis.textContent = "Bitte zuerst die Verbindung prüfen."; return; }
    const an = gepruefter;
    if (!lokal() && !nehmen.dataset.sicher) { nehmen.dataset.sicher = 1; nehmen.textContent = "Texte senden und umstellen?"; return; }
    speichern({ such_anbieter: an, suchmodell: FERN });
    zeigeBereich("modelle");
  };
  const feld = (t, tipp, ...k) => el("div.ff2", { title: tipp }, el("span", { text: t }), el("div.zeile", {}, ...k));
  f.append(
    el("div.fernfelder", {}, feld("Anbieter", null, wer), feld("Adresse", null, adr), feld("Modell", null, mod, liste, holen),
      feld("Zugangsschlüssel", "Wird mit deinem Windows-Konto verschlüsselt gespeichert. Lokale Programme brauchen keinen.", key),
      feld("Frage und Text getrennt melden", "Manche Anbieter (NVIDIA) wollen wissen, ob eine Frage oder ein gespeicherter Text kommt.", typ)),
    notiz, warnung,
    el("div.zeile", {}, ergebnis, el("span.wachs"), pruefen, nehmen));
  lage();
  return f;
}

// --- team server: shared knowledge ------------------------------------------------------------
const ANLEITUNG = "https://github.com/2ndSky95/neurogram#team-server";
/** A line of text with a copy button (commands for setting a server up). */
function befehl(text) {
  const k = el("button.icoknopf", { title: "Kopieren" }, ico("file"));
  k.onclick = () => navigator.clipboard.writeText(text).then(() => melde("Kopiert"));
  return el("div.befehl", {}, el("code", { text }), k);
}
function teamSeite() {
  const a = Object.assign({ name: "", adresse: "", schluessel: "", suchen: true, schreiben: false }, E.server || {});
  const verbunden = !!(E.server && E.server.adresse);
  const adr = el("input.eingabe.breit", { value: a.adresse, spellcheck: false, placeholder: "https://wissen.firma.de  oder  http://192.168.1.20:47800" });
  const key = el("input.eingabe.breit", { type: "password", placeholder: a.schluessel ? "gespeichert · leer lassen behält ihn" : "ng_…  (bekommst du von der Verwaltung)", autocomplete: "off" });
  const ergebnis = el("span.zustand");
  const warnung = el("div.hinweis");
  const offen = () => /^http:\/\//i.test(adr.value.trim()) && !/^http:\/\/(127\.|localhost|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|\[::1\])/i.test(adr.value.trim());
  const lage = () => {
    warnung.classList.toggle("warn", offen());
    warnung.replaceChildren(ico(offen() ? "info" : "lock"), el("span", { text: offen()
      ? "Diese Adresse ist unverschlüsselt und liegt außerhalb deines Netzes: Schlüssel und Fragen könnten mitgelesen werden. Nimm eine https-Adresse."
      : "Zum Server geht nur deine Frage. Dein eigenes Wissen bleibt hier und wird nie hochgeladen." }));
  };
  adr.oninput = lage;
  const lesen = async () => {
    const neu = key.value.trim();
    return { name: a.name, adresse: adr.value.trim().replace(/\/+$/, ""), suchen: a.suchen, schreiben: a.schreiben,
      schluessel: neu ? await invoke("schluessel_schuetzen", { klar: neu }) : (a.schluessel || "") };
  };
  const ROLLE = { lesen: "nur lesen", schreiben: "lesen und schreiben", verwalten: "verwalten" };
  // what was typed when the check passed, and the server as it was checked (its key protected once)
  const getippt = () => JSON.stringify([adr.value.trim(), key.value.trim()]);
  let geprueft = null, gepruefter = null;
  const pruefen = el("button.btn.klein", {}, ico("check"), "Verbindung prüfen");
  const pruefe = async () => {
    ergebnis.className = "zustand"; ergebnis.textContent = "Prüft …";
    try {
      const s = await lesen();
      const r = await invoke("dienst", { pfad: "/server_pruefen", daten: { server: s } });
      a.name = r.name || a.name;
      geprueft = getippt(); gepruefter = { ...s, name: a.name };
      ergebnis.className = "zustand da";
      ergebnis.textContent = `${r.name} antwortet · ${zahl(r.notizen)} Notizen · du darfst ${ROLLE[r.rolle] || r.rolle}`;
      return true;
    } catch (x) { geprueft = null; ergebnis.className = "zustand rot"; ergebnis.textContent = String(x); return false; }
  };
  pruefen.onclick = pruefe;
  const nehmen = el("button.btn.klein.pri", { text: verbunden ? "Speichern" : "Verbinden" });
  nehmen.onclick = async () => {
    if (geprueft !== getippt() && !(await pruefe())) return;
    speichern({ server: { ...gepruefter, suchen: a.suchen, schreiben: a.schreiben } });
    zeigeBereich("team");
  };
  const feld = (t, tipp, ...k) => el("div.ff2", { title: tipp }, el("span", { text: t }), el("div.zeile", {}, ...k));
  const form = el("div.fernform", {},
    el("div.fernfelder.zwei", {}, feld("Adresse", "Die Adresse des Servers, mit Port, falls er nicht 80 oder 443 nutzt.", adr),
      feld("Zugangsschlüssel", "Wird mit deinem Windows-Konto verschlüsselt gespeichert. Jede Person bekommt ihren eigenen.", key)),
    warnung, el("div.zeile", {}, ergebnis, el("span.wachs"), pruefen, nehmen));
  lage();
  const teile = [kopf("Team-Server", "Geteiltes Wissen für mehrere Leute. Jeder behält sein eigenes Gedächtnis und fragt das gemeinsame mit.")];
  if (verbunden) {
    const fehler = S && S.geteilt && S.geteilt.fehler;
    const trennen = el("button.btn.klein", { text: "Trennen" });
    trennen.onclick = () => { if (!trennen.dataset.sicher) { trennen.dataset.sicher = 1; trennen.textContent = "Wirklich trennen?"; return; } speichern({ server: null }); zeigeBereich("team"); };
    const setzen = teil => { Object.assign(a, teil); speichern({ server: { ...E.server, ...teil } }); };
    teile.push(el("div.gruppe-opt", {},
      opt(a.name || "Server", el("span", {}, el("span.pfad", { text: a.adresse }), fehler ? el("span.rot", { text: " · gerade nicht erreichbar" }) : null),
        el("span.zustand" + (fehler ? ".rot" : ".da"), { text: fehler ? "Pause" : "verbunden", title: fehler || "" }), trennen),
      opt("Bei jeder Suche mitfragen", "Bis zu drei Treffer vom Server kommen dazu, klar als geteilt markiert. Fällt der Server aus, geht die eigene Suche normal weiter.", schalter(a.suchen, v => setzen({ suchen: v }))),
      opt("Claude darf dort schreiben", "Nur wenn du es ausdrücklich sagst („für alle merken“) und dein Zugang schreiben darf. Privates bleibt bei dir.", schalter(a.schreiben, v => setzen({ schreiben: v })))));
    teile.push(zwischen("Zugang ändern"));
  }
  teile.push(form);
  teile.push(zwischen("Eigenen Server aufsetzen"),
    el("div.gruppe-opt.aufsetzen", {},
      opt("Mit Docker", "Läuft auf jedem Rechner mit Docker: NAS, Mini-PC, Mietserver, Raspberry Pi 5.", befehl("docker compose up -d")),
      opt("Als Programm", "Ohne Docker: die Datei ngr starten, unter Linux oder Windows.", befehl("ngr server --name Team")),
      opt("Zugang für eine Person", "Zeigt einen neuen Schlüssel genau einmal. Rollen: lesen, schreiben, verwalten.", befehl("ngr zugang neu anna schreiben")),
      opt("Ganze Anleitung", "Mit Vorlage für Docker, https und Sicherung.", (() => { const b = el("button.btn.klein", {}, ico("ext"), "Öffnen"); b.onclick = () => invoke("ordner_oeffnen", { pfad: ANLEITUNG }); return b; })())));
  return teile;
}

// --- reranker and options --------------------------------------------------------------------
let sortBox = null;
function sortiererZeile() {
  if (sortBox) sortBox.classList.toggle("aus", E.suchmodell === "" || !E.nachsortieren);
}
function waehleSortierer(n) {
  $$('.mz[data-g="sortierer"]', sortBox).forEach(x => x.classList.toggle("an", x.dataset.n === n));
  if (imAssistent || modellInfo(n).da) { speichern({ sortierer: n }); return; }
  laden(n, () => { speichern({ sortierer: n }); });
}
function sortiererWahl() {
  const g = el("div.mliste");
  const kopf = opt("Nachsortieren", "Ein zweites Modell liest die besten Treffer noch einmal zusammen mit der Frage und bringt die wirklich passenden nach vorn. Bestimmt auch, wie sicher ein Treffer ist.",
    feldSchalter("nachsortieren", v => { sortiererZeile(); if (v && !imAssistent && !modellInfo(E.sortierer).da) laden(E.sortierer); }));
  sortBox = el("div.mliste.unter");
  for (const m of L.modelle.filter(m => m.rolle === "sortierer")) sortBox.append(modellZeile(m, "sortierer", E.sortierer === m.name, waehleSortierer));
  g.append(kopf, sortBox);
  sortiererZeile();
  return g;
}
function modellOptionen() {
  const g = el("div.kompakt");
  const gk = L.grafikkarten[0];
  if (imAssistent) g.append(opt("Nachsortieren", "Ein zweites Modell liest die besten Treffer noch einmal genau. +0,5 s und 1,1 GB.", feldSchalter("nachsortieren")));
  g.append(opt("Grafikkarte", gk ? `${gk} · etwa 10× schneller` : "Keine passende erkannt. Es rechnet der Prozessor.",
    gk ? feldSchalter("grafikkarte") : el("span.leise", { text: "nicht verfügbar" })));
  if (!imAssistent) {
    const halten = opt("Im Speicher halten", "Danach wird das Modell entladen und der Speicher frei für andere Programme.",
      feldSegment("modell_halten_min", [[0, "Immer"], [5, "5 Min."], [15, "15 Min."], [60, "1 Std."]]));
    halten.title = "Solange das Modell geladen ist, kommt jede Antwort sofort. Nach dem Entladen dauert die nächste Frage ein paar Sekunden länger.";
    const b = el("button.btn.klein", {}, ico("plus"), "Ordner wählen");
    b.onclick = async () => {
      if (!TAURI) return;
      const p = await TAURI.dialog.open({ directory: true, title: "Modell-Ordner wählen" });
      if (!p) return;
      try { const name = await invoke("modell_eigen", { pfad: p }); L = await invoke("lage"); melde(`„${name}“ übernommen`); zeigeBereich("modelle"); }
      catch (e) { melde(String(e), true); }
    };
    const eigen = opt("Eigenes Modell", "Ordner mit tokenizer.json und einem ONNX-Netz, auch so, wie er von Hugging Face kommt.", b);
    g.append(halten, eigen,
      el("div.opt", {}, el("div.ot", {}, el("b", { text: "Modelle-Ordner" }), el("span.pfad.ellipse", { text: L.modelle_ordner, title: L.modelle_ordner })), el("div.steuer", {}, ordnerKnopf(L.modelle_ordner))));
  }
  return g;
}

// --- finding: fine values of the search ------------------------------------------------------
/** Profi values: more options on every page, off by default so the pages stay short. */
let profi = localStorage.profi === "1";
function profiSchalter() {
  return el("label.profi", { title: "Zeigt auf allen Seiten zusätzliche Werte zum Feinstellen. Die Standardwerte passen für die meisten." }, el("span", { text: "Profi-Werte" }),
    schalter(profi, v => { profi = v; localStorage.profi = v ? "1" : "0"; zeigeBereich(aktiv); }));
}
function zwischen(text) { return el("div.zwischen", { text }); }
const GRUENDLICH = { schnell: { breite: 40, kandidaten: 12 }, ausgewogen: { breite: 60, kandidaten: 24 }, gruendlich: { breite: 120, kandidaten: 48 } };
let probeNeu = null;
function feinSpeichern(teil) {
  speichern({ suche: Object.assign({}, E.suche, teil) });
  if (probeNeu) setTimeout(probeNeu, 350);
}
/** Slider for one fine value; `zeige` turns the number into words. */
function regler(wert, min, max, schritt, zeige, beiWechsel) {
  const r = el("input", { type: "range", min, max, step: schritt, value: wert });
  const aus = el("output");
  const neu = () => aus.textContent = zeige(+r.value);
  r.oninput = neu;
  r.onchange = () => beiWechsel(+r.value);
  neu();
  return el("div.regler.kurz", {}, r, aus);
}
const feinRegler = (k, min, max, schritt, zeige) => regler(E.suche[k], min, max, schritt, zeige, v => feinSpeichern({ [k]: v }));
const proz = v => Math.round(v * 100) + " %";
function ausprobieren() {
  const feld = el("input", { placeholder: "Ausprobieren: eine Frage stellen und sehen, was die Suche mit diesen Werten findet" });
  const zeit = el("span.leise.klein", { style: "white-space:nowrap" });
  const box = el("div.probeliste");
  const los = async () => {
    const frage = feld.value.trim();
    if (!frage) return;
    zeit.textContent = "Sucht …";
    try {
      const r = await invoke("dienst", { pfad: "/suche", daten: { frage, n: 5, max_zeichen: 120, chats: true } });
      zeit.textContent = `${r.treffer.length} Treffer · ${zahl(r.ms)} ms`;
      box.replaceChildren(...r.treffer.map((t, i) => el("div.pt", {}, el("span.nr", { text: i + 1 }), el("b.ellipse", { text: t.titel }), t.ueberschrift ? el("span.leise.ellipse", { text: "› " + t.ueberschrift }) : null,
        el("span.wachs"), t.art === "chat" ? tag("Chat") : null, t.geteilt ? tag(t.geteilt, "ok", "Aus dem geteilten Wissen auf dem Team-Server") : null,
        t.sicher > 0 ? el("span.proz", {}, el("i.sicher", { style: `--w:${Math.round(t.sicher * 100)}%` }), proz(t.sicher)) : el("span.leise.klein", { text: "ohne Nachsortierer" }))));
      if (!r.treffer.length) box.replaceChildren(el("span.leise.klein", { text: "Nichts gefunden." }));
    } catch (e) { zeit.textContent = "Der Dienst antwortet nicht."; }
  };
  feld.onkeydown = e => { if (e.key === "Enter") los(); };
  probeNeu = () => { if (feld.isConnected) los(); };
  return el("div.probe", {}, el("label.suchfeld", {}, ico("search"), feld, zeit), box);
}
function findenOptionen() {
  const g = el("div.gruppe-opt");
  const art = Object.keys(GRUENDLICH).find(a => GRUENDLICH[a].breite === E.suche.breite && GRUENDLICH[a].kandidaten === E.suche.kandidaten);
  const a = el("div.kompakt");
  a.append(
    opt("Gründlichkeit", "Wie viele Stellen die Suche prüft. Gründlich findet mehr, braucht aber etwa doppelt so lange.",
      segment([["schnell", "Schnell"], ["ausgewogen", "Ausgewogen"], ["gruendlich", "Gründlich"], ...(art ? [] : [["eigen", "Eigene", true]])], art || "eigen", v => { feinSpeichern(GRUENDLICH[v]); zeigeBereich("finden"); })),
    opt("Bedeutung oder Wortlaut", "Wortlaut trifft genaue Begriffe wie Namen und Nummern. Bedeutung findet auch andere Formulierungen.",
      feinRegler("bedeutung", 0, 2, 0.1, v => v < 0.05 ? "nur Wortlaut" : v > 1.95 ? "nur Bedeutung" : v < 0.85 ? "mehr Wortlaut" : v > 1.15 ? "mehr Bedeutung" : "ausgewogen")),
    opt("Stellen je Notiz", "Höchstens so viele Stellen aus derselben Notiz. Weniger bringt mehr verschiedene Notizen.",
      segment([[1, "1"], [2, "2"], [3, "3"], [5, "5"]], E.suche.je_notiz, v => feinSpeichern({ je_notiz: v }))),
    opt("Chats gegenüber Notizen", "Gepflegte Notizen gewinnen gegen alte Chats, wenn beide ähnlich gut passen.",
      feinRegler("chats", 0.5, 1, 0.05, v => v >= 0.99 ? "gleich viel" : `Chats zählen ${proz(v)}`)),
    opt("Neues bevorzugen", "Notizen, die in den letzten Wochen geändert wurden, rücken etwas nach vorn.",
      feinRegler("neues", 0, 1, 0.1, v => v === 0 ? "aus" : v <= 0.3 ? "leicht" : v <= 0.6 ? "deutlich" : "stark")),
    opt("Häufig Genutztes nach oben", "Was Claude oft bekommt, rückt bei ähnlich guten Treffern ein paar Plätze vor.", feldSchalter("rang_nutzung")));
  g.append(a);
  g.append(zwischen("Was bei Claude ankommt"));
  const b = el("div.kompakt");
  b.append(
    opt("Einblenden ab Sicherheit", "Treffer darunter bekommt Claude gar nicht. Höher heißt weniger, aber passendere Erinnerungen.",
      regler(E.einblenden_ab, 0, 0.9, 0.05, v => v === 0 ? "alles" : "ab " + proz(v), v => speichern({ einblenden_ab: v }))),
    opt("Voller Text ab Sicherheit", "Im sparsamen Modus: sichere Treffer kommen mit Text, schwächere nur als Titelzeile.",
      feinRegler("stark", 0.3, 0.95, 0.05, v => "ab " + proz(v))));
  g.append(b);
  if (profi) {
    g.append(zwischen("Profi-Werte"));
    const c = el("div.kompakt");
    c.append(
      opt("Kandidaten je Liste", "So viele Stellen liefern Wort- und Bedeutungssuche jeweils, bevor gemischt wird. Standard 60.",
        feinRegler("breite", 20, 300, 10, v => `${v} Stellen`)),
      opt("Nachsortierer liest", "So viele der gemischten Kandidaten liest der Nachsortierer genau. Mehr kostet Zeit: je 8 Stellen etwa 0,1 s auf der Grafikkarte. Standard 24.",
        feinRegler("kandidaten", 8, 96, 4, v => `${v} Stellen`)));
    const zurueck = el("button.btn.klein", {}, ico("undo"), "Standardwerte");
    zurueck.onclick = () => { speichern({ suche: { bedeutung: 1, breite: 60, kandidaten: 24, je_notiz: 2, chats: 0.8, neues: 0, stark: 0.6 }, einblenden_ab: 0.3 }); zeigeBereich("finden"); };
    c.append(opt("Zurücksetzen", "Alle Werte dieser Seite wieder auf den Auslieferungszustand.", zurueck));
    g.append(c);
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
  g.append(opt("Sparsam einblenden", "Nur sichere Treffer kommen als Text, schwächere als eine Titelzeile. In einer Sitzung kommt nichts doppelt. Claude holt sich bei Bedarf mehr.", feldSchalter("einblenden_sparsam")));
  g.append(opt("Länge je Stelle", "Längere Stellen geben mehr Zusammenhang, kosten aber mehr Token.",
    feldSegment("einblenden_zeichen", [[300, "kurz"], [600, "mittel"], [1200, "lang"]], neu)));
  g.append(opt("Kern zu Sitzungsbeginn", "Die wichtigsten festen Fakten über dich (Seite „Kern“). Claude bekommt sie einmal, wenn eine Sitzung startet.",
    feldSegment("kern_token", [[500, "500"], [1500, "1.500"], [3000, "3.000"]]), el("span.leise.klein", { text: "Token" }), feldSchalter("kern_an")));
  g.append(opt("Werkzeuge für Claude", el("span", {}, "Claude kann selbst nachschlagen ", el("code", { text: "erinnern" }), ", mehr Text holen ", el("code", { text: "lesen" }), " und sich etwas merken ", el("code", { text: "merken" }), "."), el("span.leise", { text: "immer dabei" })));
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
  wegLernen.replaceWith(wegLernen = weg(["Chat in Claude Code", r, s, `bis zu ${E.schreiber.fakten} neue Fakten`, "Ordner „Neurogram › Gemerkt“"], E.lernen === "aus"));
  const s2 = E.verdichten === "claude" ? "Claude Haiku fasst zusammen" : E.verdichten === "lokal" ? "Lokales Modell fasst zusammen" : "Schreiber fasst zusammen";
  wegKarten.replaceWith(wegKarten = weg(["Bereich geändert", r, s2, `Karte mit max. ${E.schreiber.karte_woerter} Wörtern`, "„Neurogram › Übersicht“"], E.verdichten === "aus"));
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
/** Saves fine values of the writer; the helper reads them fresh, no restart. */
function feinLernen(teil) { speichern({ schreiber: Object.assign({}, E.schreiber, teil) }); wegeNeu(); }
const lernSegment = (k, wahlen) => segment(wahlen, E.schreiber[k], v => feinLernen({ [k]: v }));
function lernText(k, platzhalter) {
  const f = el("input.eingabe.breit", { value: E.schreiber[k], placeholder: platzhalter, maxlength: 300 });
  f.onchange = () => feinLernen({ [k]: f.value.trim() });
  return f;
}
const FAKT_ARTEN = [["entscheidung", "Entscheidungen"], ["einstellung", "Einstellungen und Versionen"], ["pfad", "Pfade, Adressen, Namen"], ["vorliebe", "Vorlieben"], ["korrektur", "Korrekturen"], ["aufgabe", "Offene Aufgaben"]];
function artenWahl() {
  const g = el("div.chips");
  for (const [k, t] of FAKT_ARTEN) {
    const b = el("button.chip" + (E.schreiber.arten.includes(k) ? ".an" : ""), { text: t });
    b.onclick = () => { const an = b.classList.toggle("an"); feinLernen({ arten: an ? [...E.schreiber.arten, k] : E.schreiber.arten.filter(x => x !== k) }); };
    g.append(b);
  }
  return g;
}
function uhrWahl() {
  const wahl = k => { const s = el("select.eingabe"); for (let h = 0; h <= 24; h++) s.append(el("option", { value: h, text: `${h} Uhr`, selected: E.schreiber[k] === h })); s.onchange = () => feinLernen({ [k]: +s.value }); return s; };
  return el("div.zeile", {}, wahl("von_uhr"), el("span.leise", { text: "bis" }), wahl("bis_uhr"));
}
function lernenProfi() {
  const g = el("div.gruppe-opt");
  const a = el("div.kompakt");
  a.append(
    opt("Fakten je Chat", "Mehr als so viele trägt der Schreiber aus einem Gespräch nicht ein.",
      regler(E.schreiber.fakten, 1, 15, 1, v => `höchstens ${v}`, v => feinLernen({ fakten: v }))),
    opt("So viel vom Chat lesen", "Gelesen wird vom Ende her. Mehr erfasst lange Gespräche ganz, kostet aber mehr vom Kontingent.",
      lernSegment("lesen_zeichen", [[20000, "≈ 5.000"], [40000, "≈ 10.000"], [80000, "≈ 20.000"], [160000, "≈ 40.000"]]), el("span.leise.klein", { text: "Token" })),
    opt("Kurze Chats überspringen", "Sehr kurze Gespräche enthalten selten etwas Bleibendes.",
      lernSegment("min_zeichen", [[0, "keine"], [1500, "unter 1.500"], [5000, "unter 5.000"]]), el("span.leise.klein", { text: "Zeichen" })),
    opt("Chats je Tag", "Begrenzt, wie viele Gespräche pro Tag ausgewertet werden. Der Rest wartet bis morgen.",
      lernSegment("je_tag", [[0, "alle"], [5, "5"], [20, "20"], [50, "50"]])),
    opt("Sprache der Einträge", "In welcher Sprache Fakten und Karten geschrieben werden.",
      lernSegment("sprache", [["", "wie die Quelle"], ["de", "Deutsch"], ["en", "Englisch"]])),
    opt("Datum anhängen", "Jeder Eintrag bekommt „(Stand 19.12.2026)“. So sieht Claude, wie alt ein Fakt ist. Gilt auch, wenn Claude sich selbst etwas merkt.",
      schalter(E.schreiber.stempel, v => feinLernen({ stempel: v }))),
    opt("Arbeitszeit", "Der Schreiber arbeitet nur in diesem Zeitfenster. Gleiche Uhrzeit bei beiden heißt: jederzeit.", uhrWahl()),
    opt("Karten: Länge", "Kürzere Karten sparen Token, längere fassen große Bereiche besser.",
      lernSegment("karte_woerter", [[100, "100"], [180, "180"], [300, "300"], [450, "450"]]), el("span.leise.klein", { text: "Wörter" })),
    opt("Karten: Stichpunkte", "So viele Punkte hat eine Übersichtskarte höchstens.", lernSegment("karte_punkte", [[5, "5"], [8, "8"], [12, "12"]])),
    opt("Karten: ab wie vielen Notizen", "Kleinere Bereiche bekommen keine eigene Karte.", lernSegment("karte_ab", [[2, "2"], [3, "3"], [5, "5"], [10, "10"]])));
  if (E.lernen === "lokal" || E.verdichten === "lokal") {
    a.append(opt("Freiheit des lokalen Modells", "Niedrig: nüchtern und jedes Mal gleich. Hoch: freier formuliert, aber weniger verlässlich.",
      regler(E.schreiber.temperatur, 0, 1, 0.1, v => v <= 0.2 ? `nüchtern (${v})` : v <= 0.6 ? `mittel (${v})` : `frei (${v})`, v => feinLernen({ temperatur: v }))));
  }
  g.append(a,
    opt("Das soll sich Neurogram merken", "Welche Arten von Fakten aus Chats übernommen werden.", artenWahl()),
    opt("Eigener Hinweis fürs Lernen", "Ein Satz, der dem Schreiber mitgegeben wird.", lernText("hinweis", "z. B. Kundennamen immer mit Firma nennen")),
    opt("Eigener Hinweis für Karten", "", lernText("karte_hinweis", "z. B. Zuständige Person zuerst nennen")));
  return g;
}
function lernenOptionen() {
  const g = el("div.gruppe-opt");
  wegLernen = el("div"); wegKarten = el("div");
  g.append(opt("Aus Chats lernen", "Liest jedes Gespräch einmal und trägt nur neue, dauerhaft gültige Fakten ein. Startet erst ab dem Einschalten; ältere Chats bleiben unberührt.", schreiberWahl("lernen")));
  g.append(el("div.weg-box", {}, wegLernen));
  g.append(opt("Wie streng", "Streng: nur, was du ausdrücklich entschieden oder korrigiert hast. Großzügig: auch nützliche Erkenntnisse und Zusammenhänge.",
    lernSegment("strenge", [["streng", "Streng"], ["normal", "Normal"], ["grosszuegig", "Großzügig"]])));
  g.append(opt("Übersichtskarten schreiben", `Hat sich in einem Bereich (z. B. „Projekte“) etwas geändert, wird eine kurze Übersicht dazu neu geschrieben. Bereiche mit weniger als ${E.schreiber.karte_ab} Dokumenten bekommen keine.`, schreiberWahl("verdichten")));
  g.append(el("div.weg-box", {}, wegKarten));
  schreiberBox = el("div.gruppe-opt");
  g.append(schreiberBox);
  schreiberFelder();
  wegeNeu();
  if (profi) g.append(zwischen("Profi-Werte"), lernenProfi());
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
  if (E.suchmodell) {
    const mi = modellInfo(E.suchmodell);
    zeile("down", `Suchmodell ${mName(E.suchmodell)} ${mi.da ? "prüfen" : "laden"}`, L.modelle_ordner, mi.da ? "schon da" : groesse(mi.laden_mb));
    if (E.nachsortieren) zeile("down", `Nachsortierer ${modellInfo(E.sortierer).da ? "prüfen" : "laden"}`, L.modelle_ordner, modellInfo(E.sortierer).da ? "schon da" : groesse(modellInfo(E.sortierer).laden_mb));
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
  [null, [["uebersicht", "Übersicht", "home"]]],
  ["Wissen", [["quellen", "Quellen", "folder"], ["team", "Team-Server", "team"], ["kern", "Kern", "core"], ["gelernt", "Gelernt", "spark"]]],
  ["Suche", [["modelle", "Suchmodell", "chip"], ["finden", "Finden", "search"], ["claude", "Claude Code", "plug"], ["lernen", "Lernen", "learn"]]],
  ["Programm", [["grafik", "Live-Hintergrund", "graph"], ["allgemein", "Allgemein", "gear"]]],
];
// pages of earlier versions that were renamed
const UMBENANNT = { wissen: "quellen" };
let aktiv = "uebersicht", S = null;
function haupt() {
  $("#haupt").hidden = false;
  for (const [gruppe, seiten] of BEREICHE) {
    if (gruppe) $("#nav").append(el("div.gruppe", { text: gruppe }));
    for (const [id, t, i] of seiten) {
      const b = el("button", { "data-b": id }, ico(i), el("span", { text: t }));
      if (id === "gelernt") b.append(el("span.zahl", { id: "gelernt-zahl", hidden: true }));
      // the live wallpaper is set in the graph window itself, over the living network
      if (id === "grafik") { b.append(ico("ext", "leise-ico")); b.onclick = () => invoke("fenster_oeffnen", { wer: "grafik-einstellungen" }); }
      else b.onclick = () => zeigeBereich(id);
      $("#nav").append(b);
    }
  }
  $("#o-reader").onclick = () => invoke("fenster_oeffnen", { wer: "reader" });
  $("#o-grafik").onclick = () => invoke("fenster_oeffnen", { wer: "grafik" });
  const start = () => { const h = location.hash.slice(1); return UMBENANNT[h] || h || "uebersicht"; };
  zeigeBereich(start());
  addEventListener("hashchange", () => zeigeBereich(start()));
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
    if (!g.length) lernListe.append(el("li.leise", { text: E.lernen === "aus" ? "Lernen ist aus. Einschalten unter „Lernen“." : "Noch nichts gelernt." }));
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
        kachel("Abschnitte", zahl(s.abschnitte), E.suchmodell ? mName(E.suchmodell) : "nur Stichwörter"),
        kachel("Verbindungen", zahl(s.verbindungen), `${zahl(s.dinge)} Dinge erkannt`)),
      el("div.grosse-oeffner", {}, offen("reader", "book", "Reader", "Wissen lesen, durchsuchen, verlinkt folgen"), offen("grafik", "graph", "Grafik", "Sehen, wie dein Gedächtnis wächst")),
      el("div.zwei", {},
        el("div.karte", {}, el("h3", {}, ico("spark"), "Zuletzt gelernt"), lernListe),
        el("div.karte", {}, el("h3", {}, ico("cards"), "Übersichtskarten"), kartenListe)),
      await wachstum(),
    ];
  },
  modelle: () => [
    kopf("Suchmodell", "Rechnet jeden Abschnitt einmal in Zahlen um, damit die Suche Bedeutung versteht. Geladen wird erst, was du wählst; beim Wechsel wird einmal neu umgerechnet."),
    modellKarten(), sortiererWahl(), modellOptionen(),
  ],
  finden: () => [kopf("Finden", "Wie die Suche gewichtet und was davon bei Claude ankommt. Änderungen gelten sofort, ohne Neustart.", profiSchalter()), ausprobieren(), findenOptionen()],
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
    return [kopf("Lernen", "Neurogram ergänzt sein Wissen selbst, wenn du das willst. Nur wenn der PC an ist und Claude ruht.", st, jetzt, profiSchalter()), lernenOptionen()];
  },
  async gelernt() {
    const g = await invoke("gelernt");
    const t = el("table.tab.gelernt");
    const ARTEN = { neu: ["neu", "Neu"], geaendert: ["geaendert", "Geändert"], karte: ["ok", "Karte"], geloescht: ["warte", "Gelöscht"] };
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
  team: teamSeite,
  quellen: () => {
    const lesen = el("button.btn.klein", {}, ico("refresh"), "Jetzt einlesen");
    lesen.onclick = () => { invoke("dienst", { pfad: "/import", daten: {} }).catch(e => melde(String(e), true)); melde("Einlesen gestartet"); };
    const reader = el("button.btn.klein", {}, ico("book"), "Im Reader öffnen");
    reader.onclick = () => invoke("fenster_oeffnen", { wer: "reader" });
    const datei = el("div.opt", {}, el("div.ot", {}, el("b", { text: "Wissensdatei" }),
      el("span.pfad.ellipse", { text: L.datenbank, title: L.datenbank }),
      el("span", { text: "Eine Datei mit allem Wissen. Ein Doppelklick im Explorer öffnet sie im Reader." })),
      el("div.steuer", {}, el("span.leise", { text: groesse(L.datenbank_mb) }), reader, ordnerKnopf(L.daten)));
    return [
      kopf("Quellen", "Woher das Wissen kommt und wo es lebt. Deine Dateien werden nur gelesen.", lesen),
      wissenQuellen(),
      zwischen("Wo dein Wissen lebt"),
      ortKarte(),
      el("div.gruppe-opt", {}, datei),
    ];
  },
  allgemein: () => [
    kopf("Allgemein", "Wie Neurogram läuft."),
    el("div.kompakt", {},
      opt("Mit Windows starten", "Startet unsichtbar im Infobereich.", feldSchalter("autostart")),
      opt("Hintergrund-Dienst", "Sucht, liest ein und hält das Suchmodell bereit.", el("span.leise", { id: "dienst-text", text: S && !S.aus ? "läuft" : "aus" }), dienstKnopf()),
      opt("Version", `Neurogram ${L.version} · ${L.installiert_fuer === "alle" ? "für alle Benutzer" : L.installiert_fuer === "benutzer" ? "für dein Konto" : "Entwicklungsstand"}`, ordnerKnopf(L.programm))),
  ],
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
    sp.textContent = (S.suchmodell ? mName(S.suchmodell) + (S.geladen ? " · " + S.geraet : " · entladen") : "nur Stichwörter");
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
    const i = $(`.mz[data-n="${laedt}"] .leistebalken i`) || $(".leistebalken.wachs i");
    if (i && p.gesamt) i.style.width = Math.round(p.fertig / p.gesamt * 100) + "%";
  }
  if (p.schritt === "modell_fertig") {
    laedt = null;
    const f = nachLaden; nachLaden = null;
    invoke("lage").then(l => { L = l; if (f) f(); melde(`${mName(p.text)} ist geladen`); if (aktiv === "modelle") zeigeBereich("modelle"); });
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
