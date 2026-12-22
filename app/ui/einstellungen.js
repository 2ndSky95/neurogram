// Settings window: first-start wizard, afterwards all settings. The same builders serve both;
// in the wizard changes are collected, afterwards every change is saved at once.
let L = null, E = null, imAssistent = false, uebernehmen = false;

// --- models: texts and sizes come from the program's catalogue (L.modelle) ------------------
/** Display name of the search model (a folder, or the model behind an address). */
function mName(n) {
  if (n === "@schnittstelle") return E.such_anbieter ? E.such_anbieter.modell : T("Schnittstelle");
  return (L.modelle.find(m => m.name === n) || {}).titel || n || T("Ohne Modell");
}

function speichern(teil) {
  Object.assign(E, teil);
  if (imAssistent) return;
  invoke("einstellungen_speichern", { neu: teil })
    .then(neu => melde(neu ? T("Gespeichert · Dienst startet neu") : T("Gespeichert")))
    .catch(e => melde(T("Nicht gespeichert:") + " " + e, true));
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
function token(n) { return "≈ " + zahl(Math.round(n / 10) * 10) + " " + T("Token"); }

/** The fold "Advanced": what most people never need stays reachable, one click away. `was` names what is
 *  inside. Each fold remembers whether it is open; whoever had the fine values switched on finds them open. */
function erweitert(id, was, ...inhalt) {
  const merk = "ng_mehr_" + id;
  const d = el("details.mehr", { open: (localStorage[merk] ?? localStorage.profi) === "1" },
    el("summary", {}, ico("chev"), el("b", { text: T("Erweitert") }), el("span.ellipse", { text: was.join(" · ") })),
    el("div.mehrinhalt", {}, ...inhalt));
  d.ontoggle = () => { localStorage[merk] = d.open ? "1" : "0"; };
  return d;
}

// --- knowledge sources ---------------------------------------------------------------------
function ordnerWaehlen(beiWahl) {
  if (!TAURI) return;
  TAURI.dialog.open({ directory: true, title: T("Notizen-Ordner wählen"), defaultPath: E.notizen || undefined }).then(async p => {
    if (!p) return;
    const z = await invoke("ordner_zahl", { pfad: p });
    beiWahl(p, z);
  });
}
function wissenQuellen() {
  const box = el("div.wahlen");
  const notiz = el("label.wahl" + (E.notizen ? ".an" : ""));
  const pfad = el("span.pfad", { text: E.notizen || T("Kein Ordner gewählt") });
  const zahlNotiz = el("div.wv", {}, el("b", { text: zahl(L.notizen_zahl ?? 0) }), " " + T("Notizen"), el("br"), el("span", { text: L.notizen_mb != null ? groesse(L.notizen_mb) : "" }));
  const haken = el("input", { type: "checkbox", checked: !!E.notizen });
  haken.onchange = () => { if (!haken.checked) { speichern({ notizen: null }); notiz.classList.remove("an"); pfad.textContent = T("Kein Ordner gewählt"); } else if (!E.notizen) { haken.checked = false; aendern.click(); } };
  const aendern = el("button.btn.klein", { text: E.notizen ? T("Ändern") : T("Wählen") });
  aendern.onclick = e => {
    e.preventDefault();
    ordnerWaehlen((p, z) => {
      speichern({ notizen: p });
      pfad.textContent = p; haken.checked = true; notiz.classList.add("an"); aendern.textContent = T("Ändern");
      zahlNotiz.replaceChildren(el("b", { text: zahl(z.zahl) }), " " + T("Notizen"), el("br"), el("span", { text: groesse(z.mb) }));
    });
  };
  notiz.append(haken, ico("folder", "gross"), el("div.wt", {}, el("b", { text: T("Notizen-Ordner") }), pfad, el("span", { text: inDatenbank() ? T("Wird nicht mehr abgeglichen: die Datenbank ist das Original.") : T("Markdown-Dateien, z. B. ein Obsidian-Tresor. Wird nur gelesen.") })), zahlNotiz, aendern);

  const chat = el("label.wahl" + (E.verlaeufe ? ".an" : ""));
  const h2 = el("input", { type: "checkbox", checked: !!E.verlaeufe });
  h2.onchange = () => { speichern({ verlaeufe: h2.checked }); chat.classList.toggle("an", h2.checked); };
  chat.append(h2, ico("chat", "gross"), el("div.wt", {}, el("b", { text: T("Claude-Code-Gespräche") }), el("span", { text: T("Nur deine Fragen und Claudes Antworten. Passwörter und Schlüssel werden vorher entfernt.") })),
    el("div.wv", {}, el("b", { text: zahl(L.verlaeufe_zahl) }), " " + T("Chats"), el("br"), el("span", { text: groesse(L.verlaeufe_mb) })));
  box.append(notiz, chat);

  if (imAssistent && L.alte_db) {
    const alt = el("label.wahl");
    const h3 = el("input", { type: "checkbox" });
    h3.onchange = () => { uebernehmen = h3.checked; alt.classList.toggle("an", h3.checked); };
    alt.append(h3, ico("db", "gross"), el("div.wt", {}, el("b", { text: T("Altes Gedächtnis übernehmen") }), el("span", { text: T("Spart das erneute Umrechnen. Die alte Datei bleibt unverändert.") })), el("div.wv", { text: T("gefunden") }));
    box.append(alt);
  }
  return box;
}

// --- where the knowledge lives: notes folder or the knowledge file ---------------------------
/** A small window over the page: title, content, buttons. Returns a function that closes it. */
function fensterchen(titel, inhalt, knoepfe) {
  const zu = () => schleier.remove();
  const schleier = el("div.schleier", {}, el("div.dialog", { role: "dialog", "aria-label": titel },
    el("div.dkopf", {}, el("h2", { text: titel }), (() => { const x = el("button.icoknopf", { title: T("Schließen") }, ico("x")); x.onclick = zu; return x; })()),
    el("div.dinhalt", {}, ...inhalt), el("div.dfuss", {}, ...knoepfe)));
  schleier.onmousedown = e => { if (e.target === schleier) zu(); };
  schleier.onkeydown = e => { if (e.key === "Escape") zu(); };
  document.body.append(schleier);
  return zu;
}
function schritt(icon, titel, text) { return el("div.dschritt", {}, ico(icon), el("div", {}, el("b", { text: titel }), el("span", { text }))); }
/** The knowledge file is the original: switched over, or there never was a notes folder. */
const inDatenbank = () => E.wissen_ort === "datenbank" || !E.notizen;
function ortKarte() {
  const db = inDatenbank();
  const knopf = el("button.btn.klein" + (db ? "" : ".pri"), { text: db ? T("Zurück zum Notizen-Ordner") : T("Auf Datenbank umstellen"), hidden: !E.notizen });
  knopf.onclick = () => (db ? zurueckDialog() : umstiegDialog());
  const aus = el("button.btn.klein", { title: T("Schreibt jede Notiz als Markdown-Datei in einen Ordner deiner Wahl. Die Wissensdatei bleibt, wie sie ist.") }, ico("down"), T("Als Markdown ausgeben"));
  aus.onclick = async () => {
    if (!TAURI) return melde(T("In der Vorschau nicht möglich"));
    const p = await TAURI.dialog.open({ directory: true, title: T("Ordner für die Markdown-Dateien") });
    if (!p) return;
    try { const n = await invoke("ausgeben", { ordner: p }); melde(T("{0} Notizen geschrieben", zahl(n))); } catch (e) { melde(TF(String(e)), true); }
  };
  const seite = (an, icon, titel, text) => el("div.ortseite" + (an ? ".an" : ""), {}, ico(icon, "gross"), el("div", {}, el("b", { text: titel }), el("span", { text })), an ? el("span.marke-klein", { text: T("Original") }) : null);
  return el("div.ort", {},
    el("div.ortwahl", {},
      seite(!db, "folder", T("Notizen-Ordner"), T("Deine Markdown-Dateien sind das Original. Neurogram liest sie jede Minute und sucht darin.")),
      ico("arrow", "pfeil"),
      seite(db, "db", T("Datenbank"), T("Die Wissensdatei ist das Original. Claude liest, schreibt und ändert direkt darin, ohne Dateien."))),
    el("div.zeile", {}, el("span.leise.klein.wachs", { text: db ? T("Der Notizen-Ordner wird nicht mehr abgeglichen. Er liegt unverändert da.") : T("Umstellen kostet nichts und lässt sich zurücknehmen. Vorher wird erklärt, was passiert.") }), aus, knopf));
}
async function umstiegDialog() {
  let st;
  try { st = await invoke("umstieg_stand"); } catch (e) { return melde(T("Der Dienst antwortet nicht:") + " " + e, true); }
  const los = el("button.btn.pri", { text: T("Jetzt umstellen") });
  const ab = el("button.btn", { text: T("Abbrechen") });
  const zu = fensterchen(T("Auf Datenbank umstellen"), [
    el("p.dtext", { text: T("Bisher sind deine Markdown-Dateien das Original und die Wissensdatei nur ihr Suchregister. Nach dem Umstellen ist es umgekehrt.") }),
    schritt("refresh", T("1. Letzter Abgleich"), T("Der Notizen-Ordner wird noch einmal gelesen. Dann stehen alle {0} Notizen mit vollem Text in der Wissensdatei.", zahl(st.notizen))),
    schritt("db", T("2. Die Wissensdatei wird das Original"), T("Der Ordner wird ab dann nicht mehr gelesen. Er bleibt unverändert liegen; was du dort noch änderst, kommt nicht mehr an.")),
    schritt("plug", T("3. Claude arbeitet direkt in der Datenbank"), T("Mit den Werkzeugen merken, aendern und loeschen. Das spart Token: Claude muss keine ganzen Dateien mehr lesen und zurückschreiben.")),
    schritt("undo", T("4. Alles bleibt rücknehmbar"), T("Jede Änderung steht unter „Gelernt“ und lässt sich einzeln zurücknehmen. „Als Markdown ausgeben“ macht jederzeit wieder Dateien daraus, und der Weg zurück zum Ordner bleibt offen.")),
    st.ohne_text ? hinweis("info", T("{0} ältere Notizen haben noch keinen Volltext. Der letzte Abgleich holt ihn nach.", zahl(st.ohne_text))) : null,
    E.sicherung_ordner ? null : hinweis("info", T("Neues Wissen liegt danach nur noch in der Wissensdatei. Richte vorher unter „Allgemein“ die Sicherung ein.")),
    hinweis("info", T("Danach bietet Neurogram an, deine Regeldateien (CLAUDE.md und andere) zu übernehmen.")),
  ], [ab, los]);
  ab.onclick = zu;
  los.onclick = async () => {
    los.disabled = ab.disabled = true; los.textContent = T("Stellt um …");
    try {
      await invoke("umstieg", { wahl: { ziel: "datenbank", claude_md: false } });
      E.wissen_ort = "datenbank"; zu(); melde(T("Umgestellt · Dienst startet neu")); zeigeBereich(aktiv === "uebersicht" ? "uebersicht" : "quellen");
      regelnDialog(true);
    } catch (e) { los.disabled = ab.disabled = false; los.textContent = T("Jetzt umstellen"); melde(TF(String(e)), true); }
  };
}
async function zurueckDialog() {
  let st;
  try { st = await invoke("umstieg_stand"); } catch (e) { return melde(T("Der Dienst antwortet nicht:") + " " + e, true); }
  const n = st.abweichend;
  const schreiben = el("input", { type: "checkbox", checked: n > 0, disabled: !(n > 0) });
  const md = el("input", { type: "checkbox", checked: st.claude_md.unsere, disabled: !st.claude_md.unsere });
  const los = el("button.btn.pri", { text: T("Zurückstellen") });
  const ab = el("button.btn", { text: T("Abbrechen") });
  const zu = fensterchen(T("Zurück zum Notizen-Ordner"), [
    el("p.dtext", { text: T("Der Notizen-Ordner wird wieder das Original und jede Minute gelesen. Was in einer Datei steht, gilt dann wieder vor der Wissensdatei.") }),
    el("div.dblock", {},
      el("label.dhaken", {}, schreiben, el("div", {}, el("b", { text: n == null ? T("Der Notizen-Ordner ist nicht erreichbar") : T("{0} geänderte oder neue Notizen in den Ordner schreiben", zahl(n)) }),
        el("span", { text: n == null ? T("Ohne Ordner kann nichts zurückgeschrieben werden.") : n ? T("Diese Notizen wurden in der Datenbank geändert oder angelegt. Ohne Haken gewinnt beim nächsten Einlesen die alte Datei und die Änderung geht verloren. Mit Haken werden die Dateien überschrieben.") : T("Datenbank und Ordner sind gleich. Es gibt nichts zu schreiben.") }))),
      el("label.dhaken", {}, md, el("div", {}, el("b", { text: T("Deine frühere CLAUDE.md zurückholen") }), el("span", { text: st.claude_md.unsere ? (st.claude_md.alt_vorhanden ? T("CLAUDE.md.old wird wieder zu CLAUDE.md.") : T("Es gibt keine CLAUDE.md.old. Die kurze Anweisung von Neurogram wird entfernt.")) : T("Deine CLAUDE.md ist nicht von Neurogram. Sie bleibt, wie sie ist.") })))),
    hinweis("info", T("Notizen, die Neurogram selbst angelegt hat (Gemerkt, Übersicht), bleiben in der Wissensdatei.")),
  ], [ab, los]);
  ab.onclick = zu;
  los.onclick = async () => {
    los.disabled = ab.disabled = true; los.textContent = T("Stellt zurück …");
    try {
      const r = await invoke("umstieg", { wahl: { ziel: "notizen", claude_md: md.checked, zurueckschreiben: schreiben.checked } });
      E.wissen_ort = "notizen"; zu(); melde(r.geschrieben ? T("Zurückgestellt · {0} Dateien geschrieben", zahl(r.geschrieben)) : T("Zurückgestellt")); zeigeBereich("quellen");
    } catch (e) { los.disabled = ab.disabled = false; los.textContent = T("Zurückstellen"); melde(TF(String(e)), true); }
  };
}

// --- the user's instruction files (CLAUDE.md, AGENTS.md, GEMINI.md) -------------------------
/** A row with a button that opens the take-over window; used on the pages "Kern" and "KI-Werkzeuge". */
function regelnZeile() {
  const b = el("button.btn.klein", {}, ico("down"), T("Regeln übernehmen"));
  b.onclick = () => regelnDialog();
  return opt(T("Regeln übernehmen"), T("Aus CLAUDE.md, AGENTS.md und GEMINI.md. Kurze Regeln kommen in den Kern, alles andere wird zur Notiz. Nichts geht verloren."), b);
}
/** Shows every piece of the instruction files with a suggestion and takes them over in one go.
 *  `leise`: opened by the program itself; says nothing when there is nothing to take over. */
async function regelnDialog(leise) {
  let st = null;
  // right after a switch the service is still restarting
  for (let i = 0; i < (leise ? 12 : 1) && !st; i++) {
    try { st = await invoke("regeln_stand"); } catch (e) { if (!leise) return melde(T("Der Dienst antwortet nicht:") + " " + e, true); await new Promise(r => setTimeout(r, 1500)); }
  }
  if (!st) return;
  const da = st.dateien.filter(d => d.vorhanden);
  const offen = da.filter(d => !d.unsere);
  if (leise && !offen.length) return;
  let zu = () => {};
  const ersetzen = new Set(offen.filter(d => !d.alt_vorhanden && d.verbunden).map(d => d.id));
  const dateien = el("div.dblock");
  for (const d of da) {
    const alt = d.datei + ".old";
    if (d.unsere) {
      const b = el("button.btn.klein", { text: T("Zurückholen"), disabled: !d.alt_vorhanden && d.id !== "claude" });
      b.onclick = async () => { b.disabled = true; try { await invoke("regeln_zurueck", { id: d.id }); zu(); melde(T("Zurückgeholt")); regelnDialog(); } catch (e) { b.disabled = false; melde(TF(String(e)), true); } };
      dateien.append(el("div.dhaken.fest", {}, ico("check"), el("div", {}, el("b", { text: d.datei + " · " + d.name }), el("span", { text: T("Schon umgestellt.") })), b));
      continue;
    }
    const h = el("input", { type: "checkbox", checked: ersetzen.has(d.id), disabled: d.alt_vorhanden || !d.verbunden });
    h.onchange = () => h.checked ? ersetzen.add(d.id) : ersetzen.delete(d.id);
    dateien.append(el("label.dhaken", {}, h, el("div", {}, el("b", { text: d.datei + " · " + d.name }),
      el("span", { text: !d.verbunden ? T("{0} ist nicht mit Neurogram verbunden. Die Regeln werden übernommen, die Datei bleibt, wie sie ist.", d.name) : d.alt_vorhanden ? T("Es gibt schon eine {0}. Bitte zuerst wegräumen.", alt) : T("Wird zu {0}. An ihre Stelle kommt eine kurze Anweisung, wie die KI Neurogram benutzt.", alt) }))));
  }
  const stuecke = st.stuecke.map(x => ({ ...x }));
  const zaehler = el("span.leise.klein");
  const zaehlen = () => {
    const k = stuecke.filter(x => x.art === "kern");
    zaehler.textContent = T("{0} in den Kern · {1} als Notiz · {2} je Sitzung", k.length, stuecke.filter(x => x.art === "notiz").length, token(k.reduce((n, x) => n + x.text.length, 0) / 4));
  };
  const liste = el("div.regeln.wahl");
  let kopf = null;
  for (const x of stuecke) {
    if (x.ueberschrift !== kopf && x.ueberschrift) liste.append(el("div.regelgruppe", { text: x.ueberschrift }));
    kopf = x.ueberschrift;
    const text = el("span", { text: x.text.length > 220 ? x.text.slice(0, 220).trimEnd() + " …" : x.text, title: x.text.length > 220 ? x.text : "" });
    liste.append(el("div.regel" + (x.art === "da" ? ".fest" : ""), {}, text,
      x.art === "da" ? el("span.marke-klein", { text: T("schon im Kern") })
        : segment([["kern", T("Kern")], ["notiz", T("Notiz")], ["weg", T("Weg")]], x.art, w => { x.art = w; zaehlen(); })));
  }
  zaehlen();
  const los = el("button.btn.pri", { text: T("Übernehmen"), disabled: !offen.length });
  const ab = el("button.btn", { text: offen.length ? T("Abbrechen") : T("Schließen") });
  zu = fensterchen(T("Regeln übernehmen"), [
    el("p.dtext", { text: T("Neurogram liest deine Regeldateien und gibt ihren Inhalt an alle verbundenen KI-Werkzeuge weiter. Die Originale bleiben als .old-Datei erhalten.") }),
    da.length ? dateien : hinweis("info", T("Keine Regeldatei gefunden. Neurogram kennt CLAUDE.md, AGENTS.md und GEMINI.md.")),
    stuecke.length ? el("div.regelkopf", {}, el("b", { text: T("Was wohin kommt") }), zaehler) : null,
    stuecke.length ? el("span.leise.klein", { text: T("Kurze, allgemeine Regeln kommen in den Kern und gelten in jeder Sitzung. Alles andere wird zur Notiz und taucht auf, wenn das Thema kommt. Du kannst jede Zeile umstellen.") }) : null,
    stuecke.length ? liste : null,
  ], offen.length ? [ab, los] : [ab]);
  ab.onclick = zu;
  los.onclick = async () => {
    los.disabled = ab.disabled = true; los.textContent = T("Übernimmt …");
    try {
      const r = await invoke("regeln_uebernehmen", { wahl: { stuecke, ersetzen: [...ersetzen] } });
      zu(); melde(T("Übernommen: {0} Zeilen im Kern, {1} Notizen", r.kern, r.notizen));
      const offenB = $("#nav button.an"); if (offenB) zeigeBereich(offenB.dataset.b);
    } catch (e) { los.disabled = ab.disabled = false; los.textContent = T("Übernehmen"); melde(TF(String(e)), true); }
  };
}

// --- models --------------------------------------------------------------------------------
const FERN = "@schnittstelle";
const KLASSEN = { klein: T("Kleine Rechner"), mittel: T("Laptop und Büro-PC"), gross: T("PC mit Grafikkarte") };
const KLASSE_TEXT = { klein: T("Raspberry Pi 5, ältere Laptops"), mittel: T("ab 8 GB Arbeitsspeicher"), gross: T("ab 4 GB Grafikspeicher oder starker Prozessor") };
const STAERKE = ["", T("einfach"), T("solide"), T("gut"), T("sehr gut"), T("Spitze")];
/** Providers with an OpenAI-compatible address: [name, address, model, input_type, local, note]. */
const ANBIETER = [
  ["Ollama", "http://127.0.0.1:11434/v1", "qwen3-embedding:4b", false, true, T("Läuft auf diesem PC. So gehen auch die großen Modelle, z. B. Qwen3 Embedding 4B oder 8B. Vorher in Ollama laden.")],
  ["LM Studio", "http://127.0.0.1:1234/v1", "", false, true, T("Läuft auf diesem PC. Modell in LM Studio laden und dort den Server starten.")],
  ["NVIDIA", "https://integrate.api.nvidia.com/v1", "", true, false, T("NVIDIAs eigene Modelle (build.nvidia.com). Lizenz je Modell prüfen: manche sind nur für private Nutzung.")],
  ["Mistral", "https://api.mistral.ai/v1", "mistral-embed", false, false, T("Anbieter aus Frankreich, Server in Europa.")],
  ["OpenAI", "https://api.openai.com/v1", "text-embedding-3-large", false, false, ""],
  ["Google", "https://generativelanguage.googleapis.com/v1beta/openai", "gemini-embedding-001", false, false, ""],
  ["Jina", "https://api.jina.ai/v1", "", false, false, T("Anbieter aus Berlin.")],
  ["Voyage", "https://api.voyageai.com/v1", "", false, false, ""],
  [T("Eigene Adresse"), "", "", false, false, T("Jede Adresse, die wie OpenAI antwortet (endet meist auf /v1).")],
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
  if (L.grafikkarten[0]) t.push(L.grafikkarten[0] + (L.grafikspeicher_mb ? " " + T("· {0} GB Grafikspeicher", Math.round(L.grafikspeicher_mb / 1024)) : ""));
  else t.push(T("Keine Grafikkarte erkannt"));
  if (L.arbeitsspeicher_mb) t.push(T("{0} GB Arbeitsspeicher", Math.round(L.arbeitsspeicher_mb / 1024)));
  return el("div.rechner", {}, ico("chip"), el("b", { text: T("Dein Rechner") }), el("span", { text: t.join(" · ") }));
}
function modellFilterLeiste() {
  const suche = L.modelle.filter(m => m.rolle === "suche");
  const wahlen = [["alle", T("Alle {0}", suche.length)], ...Object.entries(KLASSEN).map(([k, t]) => [k, t])];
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
      wert(T("Trefferqualität"), el("span.staerke", {}, el("i.balken5", { style: `--n:${m.findet}` }), STAERKE[m.findet]), T("{0} von 5, nach den öffentlichen Ranglisten für viele Sprachen", m.findet)),
      wert(gruppe === "sortierer" ? T("Kostet") : T("Antwort"), dauerText(m.antwort)),
      wert(T("Download"), laden ? groesse(laden) : "–", laden ? (karte ? T("Ausgabe für die Grafikkarte") : T("kleinere Ausgabe für den Prozessor")) : null),
      wert(T("Im Betrieb"), m.speicher_mb ? groesse(m.speicher_mb) : "–", m.speicher_mb ? (karte ? T("Grafikspeicher, solange das Modell geladen ist") : T("Arbeitsspeicher, solange das Modell geladen ist")) : null),
    ];
    const p = passt(m);
    tags = [
      tag(m.hersteller, "wer", T("Hersteller")),
      tag(TF(m.bauweise) + (m.parameter_mio ? " " + T("· {0} Mio.", zahl(m.parameter_mio)) : ""), "", m.parameter_mio ? T("{0} Millionen Parameter{1}", zahl(m.parameter_mio), m.zahlen ? T(", {0} Zahlen je Abschnitt", zahl(m.zahlen)) : "") : null),
      tag(TF(m.sprache)),
      m.lizenz ? tag(m.lizenz, "", m.firmen ? T("Lizenz: auch in Firmen frei nutzbar") : T("Lizenz: nur für private Nutzung")) : null,
      n ? tag(KLASSEN[m.klasse], p === false ? "knapp" : p ? "ok" : "", `${KLASSE_TEXT[m.klasse]}${p === false ? ". Für diesen Rechner zu groß." : p ? ". Passt zu deinem Rechner." : ""}`) : null,
    ];
  } else {
    werte = [el("div"), el("div"), wert(T("Größe"), groesse(m.mb)), wert(T("Art"), m.art === "statisch" ? T("Wort-Tabelle") : T("Neuronales Netz"))];
    tags = [tag(T("Eigenes Modell"), "wer")];
  }
  const unten = el("div.ms");
  zeile.append(radio,
    el("div.mt", {}, el("div.mk", {}, el("b", { text: m.titel }), gruppe === "suchmodell" ? el("span.marke-klein.aktiv", { text: T("Aktiv") }) : null, m.empfohlen ? el("span.marke-klein", { text: T("Empfohlen"), title: T("Der beste Ausgleich aus Trefferqualität, Tempo und Speicher.") }) : null)),
    el("div.mw", {}, ...werte), unten,
    el("div.mu", {}, el("span.mb", { text: m.bekannt ? TF(m.text) : T("Aus deinem Modelle-Ordner.") }), el("div.tags", {}, ...tags)));
  zustand(unten, n, m, gruppe);
  radio.onchange = () => beiWahl(n);
  return zeile;
}
function modellKarten() {
  const box = el("div.mliste");
  modellBox = box;
  modellFilter = "alle"; // the filter sits in the fold: never leave rows hidden without showing why
  // best first: by quality, then by size; "without a model" and own folders at the end
  const rang = m => (m.bekannt ? (m.name ? 0 : 2) : 1) * 1e6 - (m.findet || 0) * 1e4 - (m.parameter_mio || 0);
  const alle = L.modelle.filter(m => m.rolle === "suche").sort((a, b) => rang(a) - rang(b));
  if (imAssistent) { box.append(...alle.map(m => modellZeile(m, "suchmodell", E.suchmodell === m.name, waehleModell))); return box; }
  // up front: one suggestion per kind of computer and the model in use; the whole catalogue is in the fold
  const vorn = new Set(alle.filter(m => m.name === E.suchmodell || m.name === laedt));
  for (const k of Object.keys(KLASSEN)) {
    const passend = alle.filter(m => m.bekannt && m.name && m.klasse === k);
    const m = passend.find(m => m.empfohlen) || passend[0];
    if (m) vorn.add(m);
  }
  const zeile = m => modellZeile(m, "suchmodell", E.suchmodell === m.name, waehleModell);
  const mehr = el("div.mliste", {}, ...alle.filter(m => !vorn.has(m)).map(zeile));
  (E.suchmodell === FERN ? box : mehr).append(anbieterZeile());
  box.prepend(el("div.zeile.kopfzeile", {}, rechnerZeile()), ...alle.filter(m => vorn.has(m)).map(zeile));
  box.append(erweitert("modelle", [T("Alle {0}", alle.length), T("Nachsortieren"), T("Grafikkarte"), T("Im Speicher halten")],
    modellFilterLeiste(), mehr, sortiererWahl(), modellOptionen()));
  return box;
}
function zustand(unten, n, m, gruppe) {
  unten.replaceChildren();
  if (n === "") { unten.append(el("span.zustand.da", { text: T("Immer da") })); return; }
  if (imAssistent) { unten.append(el("span.zustand" + (m.da ? ".da" : ""), { text: m.da ? T("Schon geladen") : T("Wird beim Einrichten geladen") })); return; }
  if (laedt === n) { unten.append(el("span.zustand", { text: T("Lädt …") }), el("div.leistebalken.wachs", {}, el("i", { style: "width:0%" }))); return; }
  if (m.da) {
    unten.append(el("span.zustand.da", { text: T("Auf der Platte ·") + " " + groesse(m.mb) }));
    const benutzt = gruppe === "sortierer" ? E.sortierer === n && E.nachsortieren : E.suchmodell === n;
    if (!benutzt) {
      const weg = el("button.btn.klein.leer", { text: T("Entfernen"), title: T("Löscht nur die Modell-Dateien, nicht dein Wissen.") });
      weg.onclick = async e => {
        e.preventDefault();
        if (!weg.dataset.sicher) { weg.dataset.sicher = 1; weg.textContent = T("Wirklich?"); return; }
        try { await invoke("modell_loeschen", { name: n }); L = await invoke("lage"); zeigeBereich("modelle"); } catch (x) { melde(TF(String(x)), true); }
      };
      unten.append(weg);
    }
  } else {
    unten.append(el("span.zustand", { text: T("Nicht geladen") }));
    const b = el("button.btn.klein", {}, ico("down"), T("Laden"));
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
  const knopf = el("button.btn.klein", {}, ico("plug"), a ? T("Ändern") : T("Einrichten"));
  knopf.onclick = e => { e.preventDefault(); anbieterForm.hidden = !anbieterForm.hidden; };
  // Picking this row only opens the form; the model in use stays marked until the address is tested.
  radio.onchange = () => {
    if (!an) { const alt = $$('.mz[data-g="suchmodell"]', modellBox).find(z => z.dataset.n === E.suchmodell); if (alt) $("input", alt).checked = true; else radio.checked = false; }
    anbieterForm.hidden = false;
  };
  zeile.append(radio,
    el("div.mt", {}, el("div.mk", {}, el("b", { text: T("Über eine Schnittstelle") }))),
    el("div.ms", {}, a ? el("span.zustand" + (an ? ".da" : ""), { text: an ? T("In Benutzung · {0}", a.modell) : T("Eingerichtet · {0}", a.name) }) : null, knopf),
    el("div.mu", {}, el("span.mb", { text: T("Ein anderes Programm auf diesem PC oder ein Anbieter im Netz rechnet. So laufen auch die ganz großen Modelle.") }),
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
  const mod = el("input.eingabe", { value: a.modell, spellcheck: false, placeholder: T("Modellname"), list: "fern-modelle" });
  const liste = el("datalist", { id: "fern-modelle" });
  const key = el("input.eingabe", { type: "password", placeholder: a.schluessel ? T("gespeichert · leer lassen behält ihn") : T("Zugangsschlüssel"), autocomplete: "off" });
  const typ = schalter(a.eingabe_typ, v => a.eingabe_typ = v);
  const notiz = el("span.leise.klein");
  const ergebnis = el("span.zustand");
  const lokal = () => /^https?:\/\/(127\.0\.0\.1|localhost|\[::1\])[:/]/.test(adr.value.trim());
  const warnung = el("div.hinweis.warn");
  const lage = () => {
    const v = ANBIETER.find(x => x[0] === wer.value);
    notiz.textContent = v ? v[5] : "";
    warnung.replaceChildren(ico("info"), el("span", { text: lokal()
      ? T("Bleibt auf diesem PC: Texte und Fragen verlassen den Rechner nicht.")
      : T("Deine Texte verlassen den Rechner: Alle {0} Abschnitte gehen einmal zum Umrechnen an diesen Anbieter (grob {1} Mio. Token), danach jede Frage. Passwörter und Schlüssel sind vorher entfernt.", S ? zahl(S.abschnitte) : "", S ? zahl(Math.round(S.abschnitte * 300 / 1e5) / 10) : "?") }));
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
  const holen = el("button.btn.klein", { text: T("Liste holen"), title: T("Fragt die Adresse, welche Modelle sie anbietet.") });
  holen.onclick = async () => {
    try {
      const r = await invoke("dienst", { pfad: "/anbieter_modelle", daten: { anbieter: await lesen() } });
      const alle = r.modelle || [], such = alle.filter(m => /embed|bge|e5|arctic|gte|minilm|nomic/i.test(m));
      liste.replaceChildren(...(such.length ? such : alle).map(m => el("option", { value: m })));
      ergebnis.className = "zustand da"; ergebnis.textContent = T("{0} Modelle zur Auswahl", (such.length ? such : alle).length);
      mod.focus();
    } catch (x) { ergebnis.className = "zustand rot"; ergebnis.textContent = TF(String(x)); }
  };
  const pruefen = el("button.btn.klein", {}, ico("check"), T("Verbindung prüfen"));
  // what was typed when the check passed, and the provider as it was checked (its key protected once)
  const getippt = () => JSON.stringify([wer.value, adr.value.trim(), mod.value.trim(), key.value.trim(), a.eingabe_typ]);
  let geprueft = null, gepruefter = null;
  pruefen.onclick = async () => {
    ergebnis.className = "zustand"; ergebnis.textContent = T("Prüft …");
    try {
      const an = await lesen();
      const r = await invoke("dienst", { pfad: "/anbieter_pruefen", daten: { anbieter: an } });
      geprueft = getippt(); gepruefter = an;
      ergebnis.className = "zustand da"; ergebnis.textContent = T("Antwortet · {0} Zahlen je Abschnitt · {1} ms", zahl(r.zahlen), zahl(r.ms));
    } catch (x) { geprueft = null; ergebnis.className = "zustand rot"; ergebnis.textContent = TF(String(x)); }
  };
  const nehmen = el("button.btn.klein.pri", { text: T("Als Suchmodell nehmen") });
  nehmen.onclick = async () => {
    if (geprueft !== getippt()) { ergebnis.className = "zustand rot"; ergebnis.textContent = T("Bitte zuerst die Verbindung prüfen."); return; }
    const an = gepruefter;
    if (!lokal() && !nehmen.dataset.sicher) { nehmen.dataset.sicher = 1; nehmen.textContent = T("Texte senden und umstellen?"); return; }
    speichern({ such_anbieter: an, suchmodell: FERN });
    zeigeBereich("modelle");
  };
  const feld = (t, tipp, ...k) => el("div.ff2", { title: tipp }, el("span", { text: t }), el("div.zeile", {}, ...k));
  f.append(
    el("div.fernfelder", {}, feld(T("Anbieter"), null, wer), feld(T("Adresse"), null, adr), feld(T("Modell"), null, mod, liste, holen),
      feld(T("Zugangsschlüssel"), T("Wird mit deinem Windows-Konto verschlüsselt gespeichert. Lokale Programme brauchen keinen."), key),
      feld(T("Frage und Text getrennt melden"), T("Manche Anbieter (NVIDIA) wollen wissen, ob eine Frage oder ein gespeicherter Text kommt."), typ)),
    notiz, warnung,
    el("div.zeile", {}, ergebnis, el("span.wachs"), pruefen, nehmen));
  lage();
  return f;
}

// --- server: one memory for all of one's devices, or shared knowledge for a team --------------
const ANLEITUNG = "https://github.com/2ndSky95/neurogram#server";
/** A line of text with a copy button (commands for setting a server up). */
function befehl(text) {
  const k = el("button.icoknopf", { title: T("Kopieren") }, ico("file"));
  k.onclick = () => navigator.clipboard.writeText(text).then(() => melde(T("Kopiert")));
  return el("div.befehl", {}, el("code", { text }), k);
}
function serverSeite() {
  const a = Object.assign({ name: "", adresse: "", schluessel: "", suchen: true, schreiben: false, art: "eigen", anzahl: 3 }, E.server || {});
  const eigen = () => a.art === "eigen";
  const verbunden = !!(E.server && E.server.adresse);
  const adr = el("input.eingabe.breit", { value: a.adresse, spellcheck: false, placeholder: T("http://192.168.1.20:47800  oder  https://wissen.beispiel.de") });
  const key = el("input.eingabe.breit", { type: "password", placeholder: a.schluessel ? T("gespeichert · leer lassen behält ihn") : T("ng_…  (zeigt der Server beim Anlegen des Zugangs)"), autocomplete: "off" });
  const ergebnis = el("span.zustand");
  const warnung = el("div.hinweis");
  const offen = () => /^http:\/\//i.test(adr.value.trim()) && !/^http:\/\/(127\.|localhost|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.|\[::1\])/i.test(adr.value.trim());
  const lage = () => {
    warnung.classList.toggle("warn", offen());
    warnung.replaceChildren(ico(offen() ? "info" : "lock"), el("span", { text: offen()
      ? T("Diese Adresse ist unverschlüsselt und liegt außerhalb deines Netzes: Schlüssel und Fragen könnten mitgelesen werden. Nimm eine https-Adresse.")
      : eigen() ? T("Dein Server, dein Wissen: Fragen gehen dorthin, und was die KI sich merkt, liegt dort für alle deine Geräte.")
        : T("Zum Server geht nur deine Frage. Dein eigenes Wissen bleibt hier und wird nie hochgeladen.") }));
  };
  adr.oninput = lage;
  const lesen = async () => {
    const neu = key.value.trim();
    return { name: a.name, adresse: adr.value.trim().replace(/\/+$/, ""), suchen: a.suchen, schreiben: a.schreiben, art: a.art, anzahl: a.anzahl,
      schluessel: neu ? await invoke("schluessel_schuetzen", { klar: neu }) : (a.schluessel || "") };
  };
  const ROLLE = { lesen: T("nur lesen"), schreiben: T("lesen und schreiben"), verwalten: "verwalten" };
  // what was typed when the check passed, and the server as it was checked (its key protected once)
  const getippt = () => JSON.stringify([adr.value.trim(), key.value.trim()]);
  let geprueft = null, gepruefter = null;
  const pruefen = el("button.btn.klein", {}, ico("check"), T("Verbindung prüfen"));
  const pruefe = async () => {
    ergebnis.className = "zustand"; ergebnis.textContent = T("Prüft …");
    try {
      const s = await lesen();
      const r = await invoke("dienst", { pfad: "/server_pruefen", daten: { server: s } });
      a.name = r.name || a.name;
      geprueft = getippt(); gepruefter = { ...s, name: a.name };
      ergebnis.className = "zustand da";
      ergebnis.textContent = T("{0} antwortet · {1} Notizen · du darfst {2}", r.name, zahl(r.notizen), ROLLE[r.rolle] || r.rolle);
      return true;
    } catch (x) { geprueft = null; ergebnis.className = "zustand rot"; ergebnis.textContent = TF(String(x)); return false; }
  };
  pruefen.onclick = pruefe;
  const nehmen = el("button.btn.klein.pri", { text: verbunden ? T("Speichern") : T("Verbinden") });
  nehmen.onclick = async () => {
    if (geprueft !== getippt() && !(await pruefe())) return;
    // one's own server is there to be written to; in a team that stays a separate decision
    speichern({ server: { ...gepruefter, suchen: a.suchen, schreiben: verbunden ? a.schreiben : eigen(), art: a.art, anzahl: eigen() && !verbunden ? 5 : a.anzahl } });
    zeigeBereich("server");
  };
  const feld = (t, tipp, ...k) => el("div.ff2", { title: tipp }, el("span", { text: t }), el("div.zeile", {}, ...k));
  const form = el("div.fernform", {},
    el("div.fernfelder.zwei", {}, feld(T("Adresse"), T("Die Adresse des Servers, mit Port, falls er nicht 80 oder 443 nutzt."), adr),
      feld(T("Zugangsschlüssel"), T("Wird mit deinem Windows-Konto verschlüsselt gespeichert. Jede Person bekommt ihren eigenen."), key)),
    warnung, el("div.zeile", {}, ergebnis, el("span.wachs"), pruefen, nehmen));
  lage();
  const teile = [kopf(T("Server"), T("Ein Gedächtnis auf einem Server: für all deine Geräte, oder als geteiltes Wissen für ein Team."))];
  // what the server is for decides how it is used
  const artWahl = el("div.stufen.zwei");
  for (const [k, i, name, text] of [["eigen", "geraete", T("Meine Geräte"), T("Ein Wissen für PC, Laptop und Server. Was die KI sich merkt, gilt überall.")],
    ["team", "team", T("Team"), T("Geteiltes Wissen für mehrere Leute. Jeder behält sein eigenes Gedächtnis und fragt das gemeinsame mit.")]]) {
    const b = el("button.stufe" + (a.art === k ? ".an" : ""), {}, el("b", {}, ico(i), name), el("span", { text }));
    b.onclick = () => {
      a.art = k;
      if (verbunden) { speichern({ server: { ...E.server, art: k } }); zeigeBereich("server"); }
      else { $$(".stufe", artWahl).forEach(x => x.classList.toggle("an", x === b)); lage(); }
    };
    artWahl.append(b);
  }
  teile.push(artWahl);
  if (verbunden) {
    const fehler = S && S.geteilt && S.geteilt.fehler;
    const trennen = el("button.btn.klein", { text: T("Trennen") });
    trennen.onclick = () => { if (!trennen.dataset.sicher) { trennen.dataset.sicher = 1; trennen.textContent = T("Wirklich trennen?"); return; } speichern({ server: null }); zeigeBereich("server"); };
    const setzen = teil => { Object.assign(a, teil); speichern({ server: { ...E.server, ...teil } }); };
    teile.push(el("div.gruppe-opt", {},
      opt(a.name || T("Server"), el("span", {}, el("span.pfad", { text: a.adresse }), fehler ? el("span.rot", { text: " " + T("· gerade nicht erreichbar") }) : null),
        el("span.zustand" + (fehler ? ".rot" : ".da"), { text: fehler ? T("Pause") : T("verbunden"), title: fehler || "" }), trennen),
      opt(T("Bei jeder Suche mitfragen"), T("Treffer vom Server kommen dazu, als solche markiert. Fällt der Server aus, geht die eigene Suche normal weiter."),
        segment([[3, "3"], [5, "5"], [8, "8"]], a.anzahl, v => setzen({ anzahl: v })), el("span.leise.klein", { text: T("Treffer") }), schalter(a.suchen, v => setzen({ suchen: v }))),
      eigen()
        ? opt(T("Dort merken"), T("Was die KI sich merkt, landet auf dem Server und gilt auf allen deinen Geräten. Ist der Server nicht erreichbar, merkt es sich dieses Gerät."), schalter(a.schreiben, v => setzen({ schreiben: v })))
        : opt(T("Die KI darf dort schreiben"), T("Nur wenn du es ausdrücklich sagst („für alle merken“) und dein Zugang schreiben darf. Privates bleibt bei dir."), schalter(a.schreiben, v => setzen({ schreiben: v })))));
    if (eigen()) {
      const hoch = el("button.btn.klein", {}, ico("server"), T("Notizen hochladen"));
      const stand = el("span.zustand");
      hoch.onclick = async () => {
        if (!hoch.dataset.sicher) { hoch.dataset.sicher = 1; hoch.lastChild.textContent = T("Wirklich hochladen?"); return; }
        hoch.disabled = true; stand.className = "zustand"; stand.textContent = T("Lädt hoch … das kann einige Minuten dauern");
        try {
          const r = await invoke("dienst", { pfad: "/hochladen", daten: {} });
          stand.className = "zustand da";
          stand.textContent = T("{0} neu oder geändert · {1} schon dort", zahl(r.neu), zahl(r.gleich)) + (r.ausgelassen ? " " + T("· {0} ausgelassen", zahl(r.ausgelassen)) : "");
        } catch (x) { stand.className = "zustand rot"; stand.textContent = TF(String(x)); }
        hoch.disabled = false; delete hoch.dataset.sicher; hoch.lastChild.textContent = T("Notizen hochladen");
      };
      teile.push(el("div.gruppe-opt", {}, opt(T("Dieses Gerät hochladen"), T("Kopiert deine Notizen (keine Chats) auf den Server, damit deine anderen Geräte sie finden. Deine Dateien hier bleiben, wie sie sind. Wiederholen schickt nur Geändertes."), stand, hoch)));
    }
    teile.push(zwischen(T("Zugang ändern")));
  }
  teile.push(form);
  teile.push(erweitert("server", [T("Eigenen Server aufsetzen")],
    el("div.gruppe-opt.aufsetzen", {},
      opt(T("Mit Docker"), T("Läuft auf jedem Rechner mit Docker: NAS, Mini-PC, Mietserver, Raspberry Pi 5."), befehl("docker compose up -d")),
      opt(T("Als Programm"), T("Ohne Docker: die Datei ngr starten, unter Linux, macOS oder Windows."), befehl("ngr server --name Zuhause")),
      opt(T("Zugang für ein Gerät oder eine Person"), T("Zeigt einen neuen Schlüssel genau einmal. Rollen: lesen, schreiben, verwalten."), befehl("ngr zugang neu laptop schreiben")),
      opt(T("Ganze Anleitung"), T("Mit Vorlage für Docker, https und Sicherung."), (() => { const b = el("button.btn.klein", {}, ico("ext"), T("Öffnen")); b.onclick = () => invoke("ordner_oeffnen", { pfad: ANLEITUNG }); return b; })()))));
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
  const kopf = opt(T("Nachsortieren"), T("Ein zweites Modell liest die besten Treffer noch einmal zusammen mit der Frage und bringt die wirklich passenden nach vorn. Bestimmt auch, wie sicher ein Treffer ist."),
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
  if (imAssistent) g.append(opt(T("Nachsortieren"), T("Ein zweites Modell liest die besten Treffer noch einmal genau. +0,5 s und 1,1 GB."), feldSchalter("nachsortieren")));
  g.append(opt(T("Grafikkarte"), gk ? T("{0} · etwa 10× schneller", gk) : T("Keine passende erkannt. Es rechnet der Prozessor."),
    gk ? feldSchalter("grafikkarte") : el("span.leise", { text: T("nicht verfügbar") })));
  if (!imAssistent) {
    const halten = opt(T("Im Speicher halten"), T("Danach wird das Modell entladen und der Speicher frei für andere Programme."),
      feldSegment("modell_halten_min", [[0, T("Immer")], [5, T("5 Min.")], [15, T("15 Min.")], [60, T("1 Std.")]]));
    halten.title = T("Solange das Modell geladen ist, kommt jede Antwort sofort. Nach dem Entladen dauert die nächste Frage ein paar Sekunden länger.");
    // memory: when the model wakes up, when it makes room
    const wecken = opt(T("Aufwecken"), T("Wann das Suchmodell in den Speicher kommt. Mit Coding-Tool: sobald Claude Code, Codex, Cursor und Co. offen sind, sonst bei der ersten Frage."),
      feldSegment("modell_laden", [["start", T("Beim Start")], ["werkzeug", T("Mit Coding-Tool")], ["bedarf", T("Bei erster Frage")]]));
    const wach = opt(T("Wach bleiben, solange ein Coding-Tool offen ist"), T("Die Ruhezeit entlädt dann nicht."), feldSchalter("halten_werkzeug"));
    const prog = el("input.eingabe", { value: E.frei_programme || "", placeholder: T("blender, premiere"), style: "width:230px", spellcheck: false });
    prog.onchange = () => speichern({ frei_programme: prog.value.trim() });
    const auch = opt(T("Auch für diese Programme"), T("Namen der Programme, mit Komma getrennt."), prog);
    const lage = () => (!S ? "" : S.aus ? T("Der Dienst läuft nicht.") : S.geladen ? T("Geladen ({0}).", TF(S.geraet)) : S.ruht ? T("Entladen: {0}.", TF(S.ruht)) : T("Nicht geladen."))
      + (S && !S.aus && S.umfeld && S.umfeld.werkzeuge && S.umfeld.werkzeuge.length ? " " + T("Offen: {0}.", S.umfeld.werkzeuge.join(", ")) : "");
    const fb = el("button.btn.klein", { text: T("Jetzt freigeben"), disabled: !S || !!S.aus || !S.geladen });
    const frei = opt(T("Speicher"), lage(), fb);
    fb.onclick = async () => {
      fb.disabled = true;
      try {
        await invoke("speicher_frei"); melde(T("Der Speicher ist frei. Die nächste Frage lädt das Modell wieder."));
        await statusHolen(); $(".ot span", frei).textContent = lage();
      } catch (e) { melde(TF(String(e)), true); }
    };
    const b = el("button.btn.klein", {}, ico("plus"), T("Ordner wählen"));
    b.onclick = async () => {
      if (!TAURI) return;
      const p = await TAURI.dialog.open({ directory: true, title: T("Modell-Ordner wählen") });
      if (!p) return;
      try { const name = await invoke("modell_eigen", { pfad: p }); L = await invoke("lage"); melde(T("„{0}“ übernommen", name)); zeigeBereich("modelle"); }
      catch (e) { melde(TF(String(e)), true); }
    };
    const eigen = opt(T("Eigenes Modell"), T("Ordner mit tokenizer.json und einem ONNX-Netz, auch so, wie er von Hugging Face kommt."), b);
    g.append(wecken, halten, wach, auch, frei, eigen,
      el("div.opt", {}, el("div.ot", {}, el("b", { text: T("Modelle-Ordner") }), el("span.pfad.ellipse", { text: L.modelle_ordner, title: L.modelle_ordner })), el("div.steuer", {}, ordnerKnopf(L.modelle_ordner))));
  }
  return g;
}

// --- finding: fine values of the search ------------------------------------------------------
function zwischen(text) { return el("div.zwischen", { text }); }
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
// --- Claude Code -----------------------------------------------------------------------------
function claudeOptionen() {
  const g = el("div.gruppe-opt");
  if (!L.claude_da) g.append(hinweis("info", T("Claude Code wurde auf diesem PC nicht gefunden. Die Einstellungen greifen, sobald es installiert ist.")));
  g.append(opt(T("Mit Claude Code verbinden"), T("Trägt Neurogram in die Benutzer-Einstellungen von Claude Code ein. Ausschalten entfernt den Eintrag wieder."), feldSchalter("claude")));
  const ausgabe = el("output");
  const regler = el("input", { type: "range", min: 0, max: 10, value: E.einblenden_anzahl });
  const neu = () => { const n = +regler.value; ausgabe.textContent = n ? `${n} ${n === 1 ? T("Stelle") : T("Stellen")} · ${token(n * (E.einblenden_zeichen + 90) / 4)}` : T("aus"); };
  regler.oninput = neu;
  regler.onchange = () => speichern({ einblenden_anzahl: +regler.value });
  neu();
  g.append(opt(T("Erinnerungen zu jeder Nachricht"), T("Bevor die KI deine Nachricht liest, sucht Neurogram passende Stellen und legt sie dazu."), el("div.regler", {}, regler, ausgabe)));
  g.append(opt(T("Sparsam einblenden"), T("Nur sichere Treffer kommen als Text, schwächere als eine Titelzeile. In einer Sitzung kommt nichts doppelt. Die KI holt sich bei Bedarf mehr."), feldSchalter("einblenden_sparsam")));
  g.append(opt(T("Länge je Stelle"), T("Längere Stellen geben mehr Zusammenhang, kosten aber mehr Token."),
    feldSegment("einblenden_zeichen", [[300, T("kurz")], [600, T("mittel")], [1200, T("lang")]], neu)));
  g.append(opt(T("Kern zu Sitzungsbeginn"), T("Die wichtigsten festen Fakten über dich (Seite „Kern“). Die KI bekommt sie einmal, wenn eine Sitzung startet."),
    feldSegment("kern_token", [[500, "500"], [1500, "1.500"], [3000, "3.000"]]), el("span.leise.klein", { text: T("Token") }), feldSchalter("kern_an")));
  g.append(opt(T("Werkzeuge für die KI"), el("span", {}, T("Die KI kann selbst nachschlagen") + " ", el("code", { text: "erinnern" }), T(", mehr Text holen") + " ", el("code", { text: "lesen" }), " " + T("und sich etwas merken") + " ", el("code", { text: "merken" }), "."), el("span.leise", { text: T("immer dabei") })));
  return g;
}

// --- learning and condensing -----------------------------------------------------------------
function schreiberWahl(k) {
  return feldSegment(k, [["aus", T("Aus")], ["claude", "Claude", !L.claude_da],
    // the old first setup has no place for a download
    ...(imAssistent ? [] : [["eigen", T("Auf diesem PC")]]), ["lokal", T("Eigene Adresse")]], () => { schreiberBox && schreiberFelder(); wegeNeu(); });
}
let schreiberBox = null, wegLernen = null, wegKarten = null;
function wegeNeu() {
  if (!wegLernen) return;
  const r = T("KI {0} Min. ruhig", E.ruhe_min);
  const s = E.lernen === "claude" ? T("Claude Haiku liest den Chat") : ["lokal", "eigen"].includes(E.lernen) ? T("Lokales Modell liest den Chat") : T("Schreiber liest den Chat");
  wegLernen.replaceWith(wegLernen = weg([T("Chat in Claude Code"), r, s, T("bis zu {0} neue Fakten", E.schreiber.fakten), T("Ordner „Neurogram › Gemerkt“")], E.lernen === "aus"));
  const s2 = E.verdichten === "claude" ? T("Claude Haiku fasst zusammen") : ["lokal", "eigen"].includes(E.verdichten) ? T("Lokales Modell fasst zusammen") : T("Schreiber fasst zusammen");
  wegKarten.replaceWith(wegKarten = weg([T("Bereich geändert"), r, s2, T("Karte mit max. {0} Wörtern", E.schreiber.karte_woerter), T("„Neurogram › Übersicht“")], E.verdichten === "aus"));
}
// --- the learning model Neurogram runs itself ---------------------------------------------------
let lernLaedt = null, lernBox = null;
function lernmodellWahl() {
  lernBox = el("div.mliste");
  lernmodellZeilen();
  const karte = E.grafikkarte && (L.grafikkarten.length > 0 || L.system === "macos");
  return el("div.gruppe-opt", {},
    el("div.opt", {}, el("div.ot", {}, el("b", { text: T("Lernmodell") }),
      el("span", { text: T("Läuft auf diesem Rechner, ohne Claude-Token. Deine Chats verlassen ihn dabei nicht. Speicher belegt es nur, während es lernt.") + (karte ? "" : " " + T("Ohne Grafikkarte rechnet der Prozessor, ein langes Gespräch dauert dann viele Minuten.")) }))),
    lernBox);
}
function lernmodellZeilen() {
  if (!lernBox) return;
  const wert = (a, w) => el("div", {}, el("span", { text: a }), el("b", { text: w }));
  lernBox.replaceChildren(...L.lernmodelle.map(m => {
    const an = m.da && E.lern_modell === m.name, unten = el("div.ms");
    const radio = el("input", { type: "radio", name: "lernmodell", checked: an, disabled: !!lernLaedt });
    // not on disk yet: download first, switch afterwards
    radio.onchange = () => m.da ? lernmodellNehmen(m.name) : lernmodellLaden(m.name);
    if (lernLaedt === m.name) unten.append(el("span.zustand", { text: T("Lädt …") }), el("div.leistebalken.wachs", {}, el("i", { style: "width:0%" })));
    else if (!m.da) {
      const b = el("button.btn.klein", { disabled: !!lernLaedt }, ico("down"), T("Laden"));
      b.onclick = e => { e.preventDefault(); lernmodellLaden(m.name); };
      unten.append(b);
    } else if (!an) {
      const weg = el("button.btn.klein.leer", { text: T("Entfernen") });
      weg.onclick = async e => {
        e.preventDefault();
        if (!weg.dataset.sicher) { weg.dataset.sicher = 1; weg.textContent = T("Wirklich?"); return; }
        try { await invoke("lernmodell_loeschen", { name: m.name }); L = await invoke("lage"); lernmodellZeilen(); } catch (x) { melde(TF(String(x)), true); }
      };
      unten.append(weg);
    }
    return el("label.mz" + (an ? ".an" : ""), { "data-n": m.name, "data-g": "lernmodell" }, radio,
      el("div.mt", {}, el("div.mk", {}, el("b", { text: m.titel }), el("span.marke-klein.aktiv", { text: T("Aktiv") }), L.lern_vorschlag === m.name ? el("span.marke-klein", { text: T("Empfohlen") }) : null)),
      el("div.mw.zwei", {}, wert(T("Download"), groesse(m.laden_mb)), wert(T("Im Betrieb"), "≈ " + groesse(m.speicher_mb))), unten,
      el("div.mu", {}, el("span.mb", { text: TF(m.text) }), el("div.tags", {}, tag(m.hersteller, "wer", T("Hersteller")), tag(m.lizenz, "", T("Lizenz: auch in Firmen frei nutzbar")))));
  }));
}
function lernmodellNehmen(n) { speichern({ lern_modell: n }); lernmodellZeilen(); }
function lernmodellLaden(n) {
  if (lernLaedt) return;
  lernLaedt = n;
  invoke("lernmodell_laden", { name: n });
  lernmodellZeilen();
}
function schreiberFelder() {
  const g = schreiberBox;
  g.replaceChildren();
  const braucht = [E.lernen, E.verdichten];
  if (braucht.includes("claude")) {
    const sel = el("select.eingabe");
    for (const [w, t] of [["haiku", T("Haiku (sparsam, empfohlen)")], ["sonnet", T("Sonnet (gründlicher)")]]) sel.append(el("option", { value: w, text: t, selected: E.helfer_claude === w }));
    sel.onchange = () => speichern({ helfer_claude: sel.value });
    g.append(opt(T("Claude-Modell"), T("Läuft über dein Claude-Abo mit Claude Code, ohne Werkzeuge und ohne Zugriff auf Dateien. Verbraucht etwas von deinem Nutzungs-Kontingent."), sel));
  }
  if (braucht.includes("eigen")) g.append(lernmodellWahl());
  if (braucht.includes("lokal")) {
    const adr = el("input.eingabe", { value: E.lokal_adresse, style: "width:230px", spellcheck: false });
    adr.onchange = () => speichern({ lokal_adresse: adr.value.trim() });
    const mod = el("input.eingabe", { value: E.lokal_modell, placeholder: T("z. B. qwen2.5:7b"), style: "width:160px", spellcheck: false });
    mod.onchange = () => speichern({ lokal_modell: mod.value.trim() });
    const key = el("input.eingabe", { type: "password", placeholder: E.lokal_schluessel ? T("Schlüssel gespeichert") : T("Schlüssel, falls nötig"), style: "width:150px", autocomplete: "off", title: T("Nur für Adressen, die einen Schlüssel verlangen. Wird verschlüsselt gespeichert.") });
    key.onchange = async () => speichern({ lokal_schluessel: key.value.trim() ? await invoke("schluessel_schuetzen", { klar: key.value.trim() }) : "" });
    g.append(opt(T("Sprachmodell hinter einer Adresse"), T("Ollama oder LM Studio auf diesem PC, oder jeder Anbieter, der wie OpenAI antwortet. Ollama: 127.0.0.1:11434/v1 · LM Studio: 127.0.0.1:1234/v1"), adr, mod, key));
  }
  if (braucht.some(b => b !== "aus")) {
    g.append(opt(T("Erst arbeiten, wenn die KI ruht"), T("Der Schreiber startet nur, wenn die KI so lange nichts gefragt wurde und kein Einlesen läuft. Was liegen bleibt, holt er beim nächsten Mal nach, egal wann der PC an ist."),
      feldSegment("ruhe_min", [[5, T("5 Min.")], [10, T("10 Min.")], [30, T("30 Min.")]], wegeNeu)));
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
const FAKT_ARTEN = [["entscheidung", T("Entscheidungen")], ["einstellung", T("Einstellungen und Versionen")], ["pfad", T("Pfade, Adressen, Namen")], ["vorliebe", T("Vorlieben")], ["korrektur", T("Korrekturen")], ["ablauf", T("Abläufe")], ["erlebnis", T("Erlebnisse")], ["aufgabe", T("Offene Aufgaben")]];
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
  const wahl = k => { const s = el("select.eingabe"); for (let h = 0; h <= 24; h++) s.append(el("option", { value: h, text: T("{0} Uhr", h), selected: E.schreiber[k] === h })); s.onchange = () => feinLernen({ [k]: +s.value }); return s; };
  return el("div.zeile", {}, wahl("von_uhr"), el("span.leise", { text: T("bis") }), wahl("bis_uhr"));
}
function lernenProfi() {
  const g = el("div.gruppe-opt");
  const a = el("div.kompakt");
  a.append(
    opt(T("Rückblick beim Sichten"), T("So weit zurück sucht Neurogram in deinen Chats nach Wünschen und Korrekturen."),
      lernSegment("rueckblick_tage", [[7, "7"], [30, "30"], [90, "90"], [365, "365"]]), el("span.leise.klein", { text: T("Tage") })),
    opt(T("Fakten je Chat"), T("Mehr als so viele trägt der Schreiber aus einem Gespräch nicht ein."),
      regler(E.schreiber.fakten, 1, 15, 1, v => T("höchstens {0}", v), v => feinLernen({ fakten: v }))),
    opt(T("So viel vom Chat lesen"), T("Gelesen wird vom Ende her. Mehr erfasst lange Gespräche ganz, kostet aber mehr vom Kontingent."),
      lernSegment("lesen_zeichen", [[20000, "≈ 5.000"], [40000, "≈ 10.000"], [80000, "≈ 20.000"], [160000, "≈ 40.000"]]), el("span.leise.klein", { text: T("Token") })),
    opt(T("Kurze Chats überspringen"), T("Sehr kurze Gespräche enthalten selten etwas Bleibendes."),
      lernSegment("min_zeichen", [[0, T("keine")], [1500, T("unter 1.500")], [5000, T("unter 5.000")]]), el("span.leise.klein", { text: T("Zeichen") })),
    opt(T("Chats je Tag"), T("Begrenzt, wie viele Gespräche pro Tag ausgewertet werden. Der Rest wartet bis morgen."),
      lernSegment("je_tag", [[0, T("alle")], [5, "5"], [20, "20"], [50, "50"]])),
    opt(T("Sprache der Einträge"), T("In welcher Sprache Fakten und Karten geschrieben werden."),
      lernSegment("sprache", [["", T("wie die Quelle")], ["de", T("Deutsch")], ["en", T("Englisch")]])),
    opt(T("Datum anhängen"), T("Jeder Eintrag bekommt „(Stand 19.12.2026)“. So sieht die KI, wie alt ein Fakt ist. Gilt auch, wenn die KI sich selbst etwas merkt."),
      schalter(E.schreiber.stempel, v => feinLernen({ stempel: v }))),
    opt(T("Arbeitszeit"), T("Der Schreiber arbeitet nur in diesem Zeitfenster. Gleiche Uhrzeit bei beiden heißt: jederzeit."), uhrWahl()),
    opt(T("Karten: Länge"), T("Kürzere Karten sparen Token, längere fassen große Bereiche besser."),
      lernSegment("karte_woerter", [[100, "100"], [180, "180"], [300, "300"], [450, "450"]]), el("span.leise.klein", { text: T("Wörter") })),
    opt(T("Karten: Stichpunkte"), T("So viele Punkte hat eine Übersichtskarte höchstens."), lernSegment("karte_punkte", [[5, "5"], [8, "8"], [12, "12"]])),
    opt(T("Karten: ab wie vielen Notizen"), T("Kleinere Bereiche bekommen keine eigene Karte."), lernSegment("karte_ab", [[2, "2"], [3, "3"], [5, "5"], [10, "10"]])));
  if ([E.lernen, E.verdichten].some(w => w === "lokal" || w === "eigen")) {
    a.append(opt(T("Freiheit des lokalen Modells"), T("Niedrig: nüchtern und jedes Mal gleich. Hoch: freier formuliert, aber weniger verlässlich."),
      regler(E.schreiber.temperatur, 0, 1, 0.1, v => v <= 0.2 ? T("nüchtern ({0})", v) : v <= 0.6 ? T("mittel ({0})", v) : T("frei ({0})", v), v => feinLernen({ temperatur: v }))));
  }
  g.append(a,
    opt(T("Das soll sich Neurogram merken"), T("Welche Arten von Fakten aus Chats übernommen werden."), artenWahl()),
    opt(T("Eigener Hinweis fürs Lernen"), T("Ein Satz, der dem Schreiber mitgegeben wird."), lernText("hinweis", T("z. B. Kundennamen immer mit Firma nennen"))),
    opt(T("Eigener Hinweis für Karten"), "", lernText("karte_hinweis", T("z. B. Zuständige Person zuerst nennen"))));
  return g;
}
function lernenOptionen() {
  const g = el("div.gruppe-opt");
  wegLernen = el("div"); wegKarten = el("div");
  g.append(opt(T("Wünsche und Korrekturen merken"), T("Sagst du in einem Chat, wie etwas ab jetzt sein soll, oder korrigierst du die KI, übernimmt Neurogram deinen Satz wörtlich. Ohne KI, ohne Konto, ohne Kosten."), feldSchalter("merksaetze")));
  g.append(opt(T("Mit KI aus Chats lernen"), T("Ein Schreiber liest jedes Gespräch einmal und trägt neue, dauerhaft gültige Fakten ein: Entscheidungen, Einstellungen, Abläufe. Startet erst ab dem Einschalten; ältere Chats bleiben unberührt."), schreiberWahl("lernen")));
  const streng = opt(T("Wie streng"), T("Streng: nur, was du ausdrücklich entschieden oder korrigiert hast. Großzügig: auch nützliche Erkenntnisse und Zusammenhänge."),
    lernSegment("strenge", [["streng", T("Streng")], ["normal", T("Normal")], ["grosszuegig", T("Großzügig")]]));
  g.append(opt(T("Übersichtskarten schreiben"), T("Hat sich in einem Bereich (z. B. „Projekte“) etwas geändert, wird eine kurze Übersicht dazu neu geschrieben. Bereiche mit weniger als {0} Dokumenten bekommen keine.", E.schreiber.karte_ab), schreiberWahl("verdichten")));
  schreiberBox = el("div.gruppe-opt");
  g.append(schreiberBox);
  schreiberFelder();
  wegeNeu();
  // the first setup shows these few open; in the settings they fold away with the fine values
  if (imAssistent) {
    const [ab, karten] = [$$(".opt", g)[1], $$(".opt", g)[2]];
    ab.after(el("div.weg-box", {}, wegLernen), streng);
    karten.after(el("div.weg-box", {}, wegKarten));
  } else g.append(erweitert("lernen", [T("Wie streng"), T("Fakten je Chat"), T("Arbeitszeit"), T("Sprache der Einträge")],
    el("div.weg-box", {}, wegLernen, wegKarten), streng, lernenProfi()));
  wegeNeu();
  g.append(hinweis("undo", T("Alles Gelernte steht auf der Seite „Gelernt“ und lässt sich dort einzeln zurücknehmen. Deine eigenen Notizen werden nie verändert.")));
  return g;
}

/** Language picker: every language in its own name, "auto" follows the system. */
function sprachWahl() {
  const s = el("select.eingabe.klein", { "aria-label": T("Sprache") });
  s.append(el("option", { value: "auto", text: T("Wie das System ({0})", SPRACHLISTE[SYSTEMSPRACHE] || SYSTEMSPRACHE), selected: SPRACHWAHL === "auto" }));
  for (const [code, name] of Object.entries(SPRACHLISTE)) s.append(el("option", { value: code, text: name, selected: SPRACHWAHL === code, lang: code }));
  s.onchange = () => spracheSetzen(s.value);
  return s;
}

// ============================ wizard ============================
const SEITEN = [
  [T("Willkommen"), () => [
    el("div.sprachecke", {}, ico("globe"), sprachWahl()),
    el("h1", { text: T("Ein Gedächtnis für deine KI-Werkzeuge") }),
    el("p.unter", { text: T("Neurogram merkt sich dein Wissen und gibt deiner KI bei jeder Frage die passenden Stellen.") }),
    el("div.fluss", {},
      el("div.knoten", {}, ico("folder", "gross"), el("b", { text: T("Dein Wissen") }), el("span", { text: T("Notizen, alte Chats") })), ico("arrow", "pfeil"),
      el("div.knoten.akzent", {}, ico("logo", "gross"), el("b", { text: "Neurogram" }), el("span", { text: T("ordnet, verknüpft, findet") })), ico("arrow", "pfeil"),
      el("div.knoten", {}, ico("chat", "gross"), el("b", { text: T("Claude Code, Codex, Gemini …") }), el("span", { text: T("bekommen nur das Passende") }))),
    el("div.fakten", {},
      el("div", {}, ico("lock"), el("b", { text: T("Lokal") }), el("span", { text: T("Alles bleibt auf diesem PC") })),
      el("div", {}, ico("book"), el("b", { text: T("Reader") }), el("span", { text: T("Wissen lesen wie in Obsidian") })),
      el("div", {}, ico("graph"), el("b", { text: T("Grafik") }), el("span", { text: T("Sehen, wie es wächst") }))),
  ]],
  [T("Wissen"), () => [el("h1", { text: T("Woher kommt das Wissen?") }), el("p.unter", { text: T("Neurogram liest nur. Deine Dateien bleiben unverändert.") }), wissenQuellen(),
    hinweis("info", T("Nichts gewählt? Dann startet Neurogram leer und füllt sich über deine KI."))]],
  [T("Suchmodell"), () => [el("h1", { text: T("Womit soll gesucht werden?") }), el("p.unter", { text: T("Das Suchmodell rechnet jeden Abschnitt einmal in Zahlen um. Später jederzeit wechselbar, auch gegen ein eigenes.") }), modellKarten(), modellOptionen()]],
  ["Claude Code", () => [el("h1", { text: T("Was bekommt die KI?") }), el("p.unter", { text: T("Mehr Erinnerungen geben besseren Überblick, kosten aber Token.") }), claudeOptionen(),
    hinweis("info", T("Codex, Gemini CLI, Cursor, Antigravity, Grok Build und andere verbindest du danach unter „KI-Werkzeuge“. Alle teilen sich dasselbe Gedächtnis."))]],
  [T("Lernen"), () => [el("h1", { text: T("Soll Neurogram selbst dazulernen?") }), el("p.unter", { text: T("Dafür braucht es einen Schreiber, der Text versteht. Ohne Schreiber bleibt alles wie eingelesen.") }), lernenOptionen()]],
  [T("Überblick"), () => [el("h1", { text: T("Das passiert jetzt") }), el("p.unter", { text: T("Mit „Einrichten“ geht es los. Das Fenster darf danach zu, es läuft im Hintergrund weiter.") }), ueberblick()]],
  [T("Einrichten"), () => [el("h1", { text: T("Wird eingerichtet") }), el("p.unter", { text: T("Du kannst das Fenster schließen. Neurogram arbeitet im Infobereich unten rechts weiter.") }), ablauf()]],
];
function ueberblick() {
  const t = el("table.tab");
  const zeile = (i, a, b, c) => t.append(el("tr", {}, el("td", {}, ico(i)), el("td", { text: a }), el("td.leise", { text: b }), el("td.r", { text: c })));
  if (E.suchmodell) {
    const mi = modellInfo(E.suchmodell);
    zeile("down", T("Suchmodell {0} {1}", mName(E.suchmodell), mi.da ? T("prüfen") : T("laden")), L.modelle_ordner, mi.da ? T("schon da") : groesse(mi.laden_mb));
    if (E.nachsortieren) zeile("down", T("Nachsortierer {0}", modellInfo(E.sortierer).da ? T("prüfen") : T("laden")), L.modelle_ordner, modellInfo(E.sortierer).da ? T("schon da") : groesse(modellInfo(E.sortierer).laden_mb));
  }
  zeile("db", T("Wissensdatei anlegen"), L.daten, "");
  const was = [E.notizen && T("{0} Notizen", zahl(L.notizen_zahl)), E.verlaeufe && T("{0} Chats", zahl(L.verlaeufe_zahl))].filter(Boolean).join(" und ");
  if (was) zeile("folder", T("{0} einlesen", was), T("nur lesen"), "");
  if (uebernehmen) zeile("db", T("Altes Gedächtnis übernehmen"), T("alte Datei bleibt"), "");
  if (E.claude) zeile("plug", T("Mit Claude Code verbinden"), T("Benutzer-Einstellungen von Claude Code"), "");
  const auto = schalter(E.autostart, v => (E.autostart = v));
  auto.classList.add("mini");
  t.append(el("tr", {}, el("td", {}, ico("play")), el("td", { text: L.system && L.system !== "windows" ? T("Beim Anmelden starten") : T("Mit Windows starten") }), el("td.leise", { text: T("nur für dein Konto") }), el("td.r", {}, auto)));
  return el("div", {}, t, el("div", { style: "height:10px" }), hinweis("undo", T("Über „Apps“ in Windows lässt sich alles wieder entfernen. Deine Notizen bleiben unberührt.")));
}
const SCHRITTE = [
  ["modelle", T("Suchmodell bereitstellen"), T("Damit Neurogram nach Bedeutung suchen kann, nicht nur nach Wörtern.")],
  ["claude", T("Claude Code verbinden"), T("Claude bekommt ab jetzt passende Erinnerungen.")],
  ["dienst", T("Hintergrund-Dienst starten"), T("Lädt das Suchmodell und hält es bereit.")],
  ["einlesen", T("Wissen einlesen und verstehen"), T("Notizen und Chats werden in Abschnitte zerlegt und einmal umgerechnet. Dauert beim ersten Mal am längsten.")],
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
  $("#a-version").textContent = T("Version") + " " + L.version;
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
  $("#weiter").textContent = [T("Los geht's"), T("Weiter"), T("Weiter"), T("Weiter"), T("Weiter"), T("Einrichten"), T("Im Hintergrund weiter")][seite];
  $("#weiter").disabled = false;
}
let einrichtenLaeuft = false;
function einrichtenStarten() {
  zeige(SEITEN.length - 1);
  einrichtenLaeuft = true;
  if (!E.suchmodell) schrittSetzen("modelle", "fertig", T("ohne Modell"));
  invoke("einrichten", { auswahl: { einstellungen: E, uebernehmen } });
  // After the service started it reads the knowledge; follow its progress.
  const uhr = setInterval(async () => {
    if (!einrichtenLaeuft) return clearInterval(uhr);
    const s = await invoke("status").catch(() => ({ aus: true }));
    if (!$(".ablauf li[data-s=dienst].fertig")) return;
    if (s.aus || !s.fortschritt) return schrittSetzen("einlesen", "laeuft", T("Warte auf den Hintergrund-Dienst …"));
    const f = s.fortschritt;
    if (f.laeuft) schrittSetzen("einlesen", "laeuft", TF(f.text) || T("Läuft …"), f.gesamt ? f.fertig / f.gesamt : null);
    else if (s.letzter_fehler) {
      schrittSetzen("einlesen", "", T("Fehler, neuer Versuch in einer Minute"));
      const z = $(".seite.an .fehlerzeile") || $(".seite.an").appendChild(el("div.fehlerzeile"));
      z.textContent = s.letzter_fehler;
    }
    else if (!s.letzter_abgleich) schrittSetzen("einlesen", "laeuft", T("Startet gleich …"));
    else if (s.letzter_abgleich) {
      $(".seite.an .fehlerzeile")?.remove();
      schrittSetzen("einlesen", "fertig", T("{0} Abschnitte", zahl(s.abschnitte)));
      $("#weiter").textContent = T("Fertig");
      einrichtenLaeuft = false;
    }
  }, 1500);
}
function fertig() { location.reload(); }

// ============================ settings ============================
const BEREICHE = [
  // what everyone needs; the rest works well as delivered and folds away
  [null, [["uebersicht", T("Übersicht"), "home"], ["quellen", T("Quellen"), "folder"], ["gelernt", T("Gelernt"), "spark"], ["werkzeuge", T("KI-Werkzeuge"), "plug"], ["allgemein", T("Allgemein"), "gear"]]],
  [T("Erweitert"), [["finden", T("Finden"), "search"], ["lernen", T("Lernen"), "learn"], ["kern", T("Kern"), "core"], ["modelle", T("Suchmodell"), "chip"], ["server", T("Server"), "server"], ["grafik", T("Live-Hintergrund"), "graph"]]],
];
// pages of earlier versions that were renamed
const UMBENANNT = { wissen: "quellen", team: "server", claude: "werkzeuge" };
let aktiv = "uebersicht", S = null;
function haupt() {
  $("#haupt").hidden = false;
  for (const [gruppe, seiten] of BEREICHE) {
    const box = el("div.ngr");
    $("#nav").append(box);
    if (gruppe) {
      const g = el("button.gruppe", { type: "button", "data-t": gruppe }, el("span", { text: gruppe }), ico("chev"));
      g.onclick = () => { localStorage.ng_nav_mehr = box.classList.contains("zu") ? "1" : "0"; navAnpassen(); };
      box.append(g);
    }
    for (const [id, t, i] of seiten) {
      if (id === "grafik" && L.system && L.system !== "windows") continue; // the live wallpaper needs Windows
      const b = el("button", { "data-b": id, "data-t": t }, ico(i), el("span", { text: t }));
      if (id === "gelernt") b.append(el("span.zahl", { id: "gelernt-zahl", hidden: true }));
      // the live wallpaper is set in the graph window itself, over the living network
      if (id === "grafik") { b.append(ico("ext", "leise-ico")); b.onclick = () => invoke("fenster_oeffnen", { wer: "grafik-einstellungen" }); }
      else b.onclick = () => zeigeBereich(id);
      box.append(b);
    }
  }
  $("#nav-knopf").onclick = () => { localStorage.ng_nav_schmal = $(".leiste").classList.contains("schmal") ? "0" : "1"; navAnpassen(); };
  for (const [id, t] of [["o-reader", T("Reader öffnen")], ["o-grafik", T("Grafik öffnen")]]) $("#" + id).dataset.t = t;
  new ResizeObserver(navAnpassen).observe($("#nav"));
  let breit = innerWidth >= NAV_SCHMAL_AB;
  addEventListener("resize", () => {
    // crossing the width at which the bar folds by itself forgets a manual choice
    const b = innerWidth >= NAV_SCHMAL_AB;
    if (b !== breit) { breit = b; localStorage.removeItem("ng_nav_schmal"); }
    navAnpassen();
  });
  $("#o-reader").onclick = () => invoke("fenster_oeffnen", { wer: "reader" });
  $("#o-grafik").onclick = () => invoke("fenster_oeffnen", { wer: "grafik" });
  const start = () => { const h = location.hash.slice(1); return UMBENANNT[h] || h || "uebersicht"; };
  zeigeBereich(start());
  addEventListener("hashchange", () => zeigeBereich(start()));
  statusHolen();
  setInterval(statusHolen, 3000);
}
// The side bar adapts to the window: a rail of icons when it is slim. The group "Advanced" is folded
// until someone opens it; the current page stays visible either way.
const NAV_SCHMAL_AB = 820;
function navAnpassen() {
  const leiste = $(".leiste"), nav = $("#nav"), wahl = localStorage.ng_nav_schmal;
  const schmal = wahl ? wahl === "1" : innerWidth < NAV_SCHMAL_AB;
  leiste.classList.toggle("schmal", schmal);
  const knopf = $("#nav-knopf");
  knopf.title = schmal ? T("Seitenleiste ausklappen: Namen der Seiten zeigen") : T("Seitenleiste einklappen: nur Symbole zeigen");
  knopf.setAttribute("aria-label", knopf.title);
  for (const b of $$("[data-t]", leiste)) b.title = schmal ? b.dataset.t : "";
  for (const b of $$(".ngr", nav)) b.classList.toggle("zu", !!$(".gruppe", b) && localStorage.ng_nav_mehr !== "1");
}
function kopf(titel, text, ...rechts) {
  return el("div.kopf", {}, el("div", {}, el("h2", { text: titel }), text ? el("span.leise", { text }) : null), rechts.length ? el("div.zeile", {}, ...rechts) : null);
}
async function zeigeBereich(id) {
  aktiv = id;
  $$("#nav button").forEach(b => b.classList.toggle("an", b.dataset.b === id));
  navAnpassen();
  const sek = el("section.bereich.an", { id: "b-" + id });
  $("#bereiche").replaceChildren(sek);
  const bau = BAU[id];
  if (bau) sek.append(...(await bau()).filter(Boolean));
}
const BAU = {
  uebersicht: uebersichtSeite,
  modelle: () => [
    kopf(T("Suchmodell"), T("Rechnet jeden Abschnitt einmal in Zahlen um, damit die Suche Bedeutung versteht. Geladen wird erst, was du wählst; beim Wechsel wird einmal neu umgerechnet.")),
    modellKarten(),
  ],
  finden: findenSeite,
  werkzeuge: werkzeugeSeite,
  kern: kernSeite,
  lernen: async () => {
    const k = await invoke("dienst", { pfad: "/karten", daten: {} }).catch(() => null);
    const jetzt = el("button.btn.klein", {}, ico("play"), T("Jetzt ausführen"));
    jetzt.disabled = E.lernen === "aus" && E.verdichten === "aus";
    jetzt.onclick = async () => {
      jetzt.disabled = true; jetzt.lastChild.textContent = T("Läuft …");
      try { const r = await invoke("dienst", { pfad: "/helfer", daten: {} }); melde(r.text || T("Fertig")); } catch (e) { melde(TF(String(e)), true); }
      zeigeBereich("lernen");
    };
    const roh = k ? k.helfer || "" : "";
    const text = TF(roh);
    const fehler = /^Fehler/i.test(roh);
    const st = el("span.leise.klein.ellipse", { text: fehler ? "" : text, style: "max-width:300px", title: text });
    jetzt.disabled = false;
    return [kopf(T("Lernen"), T("Neurogram ergänzt sein Wissen selbst. Nur wenn der PC an ist und die KI ruht."), st, jetzt),
      fehler ? el("div.hinweis.warn", {}, ico("info"), el("span", { text })) : null, lernenOptionen()];
  },
  gelernt: gelerntSeite,
  server: serverSeite,
  quellen: () => {
    const lesen = el("button.btn.klein", {}, ico("refresh"), T("Jetzt einlesen"));
    lesen.onclick = () => { invoke("dienst", { pfad: "/import", daten: {} }).catch(e => melde(TF(String(e)), true)); melde(T("Einlesen gestartet")); };
    const reader = el("button.btn.klein", {}, ico("book"), T("Im Reader öffnen"));
    reader.onclick = () => invoke("fenster_oeffnen", { wer: "reader" });
    const datei = el("div.opt", {}, el("div.ot", {}, el("b", { text: T("Wissensdatei") }),
      el("span.pfad.ellipse", { text: L.datenbank, title: L.datenbank }),
      el("span", { text: T("Eine Datei mit allem Wissen. Ein Doppelklick im Explorer öffnet sie im Reader.") })),
      el("div.steuer", {}, el("span.leise", { text: groesse(L.datenbank_mb) }), reader, ordnerKnopf(L.daten)));
    return [
      kopf(T("Quellen"), T("Woher das Wissen kommt und wo es lebt. Deine Dateien werden nur gelesen."), lesen),
      wissenQuellen(),
      erweitert("quellen", [T("Wo dein Wissen lebt"), T("Als Markdown ausgeben"), T("Wissensdatei")], ortKarte(), datei),
    ];
  },
  allgemein: () => {
    const dienst = opt(T("Hintergrund-Dienst"), T("Sucht, liest ein und hält das Suchmodell bereit."), el("span.leise", { id: "dienst-text", text: S && !S.aus ? T("läuft") : T("aus") }), dienstKnopf());
    const steht = !!(S && S.aus);
    const [sicherung, behalten] = sicherungZeilen();
    return [
    kopf(T("Allgemein"), T("Wie Neurogram läuft.")),
    el("div.kompakt", {},
      opt(T("Sprache"), T("Die Sprache der Fenster und des Menüs. Was die KI bekommt, bleibt in der Sprache deiner Notizen."), sprachWahl()),
      opt(T("Aussehen"), T("Dunkel, hell oder wie dein System. Gilt für alle Fenster."), segment([["dunkel", T("Dunkel")], ["hell", T("Hell")], ["auto", T("System")]], THEMAWAHL, w => { E.thema = w; themaSetzen(w); })),
      opt(L.system && L.system !== "windows" ? T("Beim Anmelden starten") : T("Mit Windows starten"), T("Startet unsichtbar im Infobereich."), feldSchalter("autostart")),
      // the service only needs attention while it is off
      steht ? dienst : null,
      opt(T("Version"), T("Neurogram {0} · {1}", L.version, L.installiert_fuer === "alle" ? T("für alle Benutzer") : L.installiert_fuer === "benutzer" ? T("für dein Konto") : T("Entwicklungsstand")), ordnerKnopf(L.programm)),
      ...spieleZeilen(),
      ...updateZeilen(),
      sicherung),
    erweitert("allgemein", [steht ? null : T("Hintergrund-Dienst"), E.sicherung_ordner ? T("Kopien behalten") : null].filter(Boolean),
      el("div.kompakt", {}, steht ? null : dienst, behalten)),
    ];
  },
};
/** The daily copy of the knowledge file: folder, how many copies are kept, and "now". */
function sicherungZeilen() {
  const text = el("span.leise");
  const waehlen = el("button.btn.klein", {}, ico("folder"), T("Ordner wählen"));
  const jetzt = el("button.btn.klein", { text: T("Jetzt sichern") });
  const aus = el("button.btn.klein", { text: T("Abschalten") });
  const behalten = opt(T("Kopien behalten"), T("So viele Tage bleiben erhalten. Ältere Kopien löscht Neurogram selbst."),
    segment([[1, "1"], [2, "2"], [3, "3"], [7, "7"]], E.sicherung_behalten || 2, v => speichern({ sicherung_behalten: v })));
  const zeigen = async () => {
    const an = !!E.sicherung_ordner;
    jetzt.hidden = aus.hidden = behalten.hidden = !an;
    if (!an) { text.textContent = T("aus"); text.title = ""; return; }
    let st = null;
    try { st = await invoke("sicherung_stand"); } catch { /* shown as no copy yet */ }
    text.title = E.sicherung_ordner;
    text.textContent = st && st.da === false ? T("Ordner nicht erreichbar") : st && st.letzte ? T("zuletzt {0} · {1}", new Date(st.letzte.tag + "T12:00:00").toLocaleDateString(SPRACHE), groesse(st.letzte.mb)) : T("noch keine Kopie");
  };
  waehlen.onclick = async () => {
    if (!TAURI) return;
    const p = await TAURI.dialog.open({ directory: true, title: T("Ordner für die Sicherung"), defaultPath: E.sicherung_ordner || undefined });
    if (!p) return;
    speichern({ sicherung_ordner: p }); zeigen();
  };
  aus.onclick = () => { speichern({ sicherung_ordner: null }); zeigen(); };
  jetzt.onclick = async () => {
    jetzt.disabled = true; text.textContent = T("Sichert …");
    try { await invoke("sicherung_jetzt"); melde(T("Sicherung geschrieben")); } catch (e) { melde(TF(String(e)), true); }
    jetzt.disabled = false; zeigen();
  };
  zeigen();
  return [
    opt(T("Sicherung"), T("Schreibt einmal am Tag eine vollständige Kopie der Wissensdatei in einen Ordner. Lege ihn dorthin, wo deine eigene Datensicherung ihn mitnimmt."), text, aus, jetzt, waehlen),
    behalten,
  ];
}
/** Updates from GitHub: the daily check as a switch, and what the last look found. */
function updateZeilen() {
  const text = el("span.leise");
  const such = el("button.btn.klein", { text: T("Jetzt suchen") });
  const inst = el("button.btn.klein.pri", { text: T("Jetzt installieren"), hidden: true });
  const neues = el("button.btn.klein", { text: T("Was ist neu?"), hidden: true });
  let kann = true;
  const zeigen = st => {
    if (!st) return;
    text.textContent = st.neu ? T("Version {0} ist da", st.dort) : T("Neurogram ist aktuell");
    neues.hidden = !st.neu;
    inst.hidden = !(st.neu && st.datei && kann);
  };
  such.onclick = async () => {
    such.disabled = true; text.textContent = T("Sucht …");
    try { zeigen(await invoke("update_suchen")); } catch { text.textContent = T("GitHub ist nicht erreichbar."); }
    such.disabled = false;
  };
  inst.onclick = async () => {
    inst.disabled = such.disabled = true; text.textContent = T("Lädt herunter …");
    try { await invoke("update_installieren"); text.textContent = T("Neurogram startet gleich neu …"); }
    catch (e) { inst.disabled = such.disabled = false; text.textContent = TF(String(e)); }
  };
  neues.onclick = () => invoke("update_seite");
  if (TAURI) TAURI.event.listen("update", e => { if (e.payload.gesamt) text.textContent = T("Lädt herunter … {0} %", Math.round(e.payload.da / e.payload.gesamt * 100)); });
  invoke("update_stand").then(r => { kann = r.kann; zeigen(r.stand); }).catch(() => {});
  return [
    opt(T("Nach Updates suchen"), T("Fragt einmal am Tag bei GitHub nach einer neuen Version. Übertragen wird dabei nur die Versionsnummer. Installiert wird erst auf deinen Klick."), feldSchalter("updates")),
    opt(T("Neue Version"), L.system && L.system !== "windows" ? T("Neue Versionen lädst du von der GitHub-Seite.") : T("Neurogram lädt den Installer von GitHub, prüft ihn und startet danach neu."), text, neues, inst, such),
  ];
}
/** "ca. 0,5 s" from the catalogue in the user's language and number format. */
function dauerText(t) {
  const m = /^(ca\. |unter |\+)(\d+(?:,\d+)?) s$/.exec(t || "");
  if (!m) return TF(t);
  const n = zahl(m[2].replace(",", "."));
  return m[1] === "+" ? "+" + T("{0} s", n) : m[1] === "unter " ? T("unter {0} s", n) : T("ca. {0} s", n);
}
function ordnerKnopf(p) { const b = el("button.icoknopf", { title: T("Ordner öffnen") }, ico("folder")); b.onclick = () => invoke("ordner_oeffnen", { pfad: p }); return b; }
// only offered while the service is off: next to "running" it would do nothing
function dienstKnopf() { const b = el("button.btn.klein", { id: "dienst-knopf", text: T("Starten"), hidden: !!(S && !S.aus) }); b.onclick = () => { invoke("dienst_starten"); melde(T("Dienst startet …")); }; return b; }

async function statusHolen() {
  S = await invoke("status").catch(() => ({ aus: true }));
  if (S.aus) lageText = [T("Dienst aus"), T("Die KI bekommt nichts")];
  else if (S.fortschritt && S.fortschritt.laeuft) {
    const f = S.fortschritt;
    lageText = [T("Liest ein"), f.gesamt ? `${Math.round(f.fertig / f.gesamt * 100)} % · ${TF(f.text).split(/[:：]/)[0]}` : TF(f.text)];
  } else lageText = [T("Bereit"), S.suchmodell ? mName(S.suchmodell) + (S.geladen ? " · " + TF(S.geraet) : " " + T("· entladen")) : T("nur Stichwörter")];
  teileZeigen();
  speicherZeigen();
  // the overview may have been built while the service was still starting: keep its numbers live
  if (!S.aus) for (const [k, v] of [[T("Notizen"), S.quellen?.wissen], [T("Chats"), S.quellen?.chat], [T("Abschnitte"), S.abschnitte], [T("Verbindungen"), S.verbindungen]]) {
    const b = $(`.kachel[data-k="${k}"] b`);
    if (b && v != null) b.textContent = zahl(v);
  }
  const z = $("#gelernt-zahl");
  if (z) { z.hidden = !S.gelernt_neu; z.textContent = S.gelernt_neu || ""; }
  if (!S.aus && uebersichtLuecke && aktiv === "uebersicht") { uebersichtLuecke = false; zeigeBereich("uebersicht"); }
  const dt = $("#dienst-text");
  if (dt) dt.textContent = S.aus ? T("aus") : T("läuft");
  const dk = $("#dienst-knopf");
  if (dk) dk.hidden = !S.aus;
}

// The parts of the program as a small living net beside the state line: one neuron each, sized by its
// weight, loosely linked, drifting slowly. Pointing at one names it, a click leads to its page.
const NEURO_ORT = { dienst: [14, 21, 5], modell: [31, 12, 4], sortierer: [46, 8, 2.3], lernen: [35, 30, 3.2], server: [51, 23, 2.7] };
const NEURO_BAND = [["dienst", "modell"], ["dienst", "lernen"], ["modell", "sortierer"], ["modell", "lernen"], ["modell", "server"], ["lernen", "server"]];
const RUHIG = matchMedia("(prefers-reduced-motion: reduce)");
const svgEl = (tag, attr = {}) => { const e = document.createElementNS("http://www.w3.org/2000/svg", tag); for (const [k, v] of Object.entries(attr)) e.setAttribute(k, v); return e; };
let neuro = new Map(), neuroBaender = [], neuroUeber = null, lageText = ["", ""], neuroZuletzt = 0;
function lageZeigen() {
  const box = $("#status .lage"), n = neuroUeber && neuro.get(neuroUeber);
  $("b", box).textContent = n ? n.name : lageText[0];
  $("span", box).textContent = n ? n.text : lageText[1];
  box.title = n ? n.text : "";
}
function teileZeigen() {
  const dauer = s => s >= 86400 ? T("{0} Tagen", Math.floor(s / 86400)) : s >= 3600 ? T("{0} h", Math.floor(s / 3600)) : T("{0} min", Math.max(1, Math.floor(s / 60)));
  const liest = S.fortschritt && S.fortschritt.laeuft;
  const teile = [];
  teile.push(S.aus ? ["dienst", "allgemein", T("Dienst"), "aus", T("Der Hintergrund-Dienst läuft nicht.")]
    : ["dienst", "allgemein", T("Dienst"), liest ? "arbeitet" : "ok", liest ? T("Liest gerade ein.") : T("Läuft seit {0} · Version {1}", dauer(S.laeuft_seit_s || 0), S.version || "")]);
  if (!S.aus) {
    const name = S.suchmodell ? mName(S.suchmodell) : "";
    teile.push(!S.suchmodell ? ["modell", "modelle", T("Modell"), "aus", T("Ohne Modell: nur Stichwortsuche.")]
      : S.modell_fehler ? ["modell", "modelle", T("Modell"), "rot", TF(S.modell_fehler)]
      : S.geladen ? ["modell", "modelle", T("Modell"), "ok", T("{0} ist geladen ({1}).", name, TF(S.geraet))]
      : S.ruht ? ["modell", "modelle", T("Modell"), "aus", T("{0} ist entladen: {1}. Der Speicher ist frei.", name, TF(S.ruht))]
      : ["modell", "modelle", T("Modell"), "aus", T("{0} ist entladen und lädt bei der nächsten Frage.", name)]);
    if (S.suchmodell && E.nachsortieren) teile.push(["sortierer", "modelle", T("Nachsortierer"), S.nachsortierer ? "ok" : "aus", S.nachsortierer ? T("Geladen ({0}).", TF(S.nachsortierer)) : T("Entladen, lädt bei der nächsten Frage.")]);
    const lernt = E.lernen !== "aus" || E.verdichten !== "aus" || E.merksaetze !== false;
    teile.push(["lernen", "lernen", T("Lernen"), !lernt ? "aus" : /^Fehler/i.test(S.helfer || "") ? "rot" : S.helfer_laeuft ? "arbeitet" : "ok", !lernt ? T("Lernen ist aus.") : TF(S.helfer || "Alles aktuell")]);
    if (S.geteilt) teile.push(["server", "server", T("Server"), S.geteilt.fehler ? "rot" : "ok", S.geteilt.fehler ? T("{0} nicht erreichbar: {1}", S.geteilt.name, TF(S.geteilt.fehler)) : T("{0} ist verbunden.", S.geteilt.name)]);
  }
  const netz = $("#teile");
  if (teile.map(t => t[0]).join() !== [...neuro.keys()].join()) {
    neuro = new Map(); neuroBaender = []; neuroUeber = null;
    const linien = svgEl("g"), punkte = svgEl("g");
    netz.replaceChildren(linien, punkte);
    teile.forEach(([id, wohin], i) => {
      const [x, y, r] = NEURO_ORT[id];
      const g = svgEl("g", { tabindex: 0, role: "button" }), titel = svgEl("title"), kreis = svgEl("circle", { class: "k", r });
      g.append(titel, svgEl("circle", { class: "fl", r: r + 4.5 }), kreis);
      const rein = () => { neuroUeber = id; lageZeigen(); }, raus = () => { if (neuroUeber === id) { neuroUeber = null; lageZeigen(); } };
      g.addEventListener("click", () => zeigeBereich(wohin));
      g.addEventListener("keydown", e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); zeigeBereich(wohin); } });
      g.addEventListener("pointerenter", rein); g.addEventListener("focus", rein);
      g.addEventListener("pointerleave", raus); g.addEventListener("blur", raus);
      punkte.append(g);
      neuro.set(id, { g, titel, kreis, x0: x, y0: y, r, x, y, fx: .31 + i * .07, fy: .23 + i * .09, px: i * 1.9, py: i * 2.7 });
    });
    for (const [von, nach] of NEURO_BAND) if (neuro.has(von) && neuro.has(nach)) { const l = svgEl("line"); linien.append(l); neuroBaender.push([neuro.get(von), neuro.get(nach), l]); }
  }
  for (const [id, , name, art, text] of teile) {
    const n = neuro.get(id);
    Object.assign(n, { name, art, text });
    n.g.setAttribute("class", "nz " + art + (neuroUeber === id ? " ueber" : ""));
    n.titel.textContent = name + ": " + text;
    n.g.setAttribute("aria-label", name + ": " + text);
  }
  for (const [von, nach, l] of neuroBaender) l.setAttribute("class", von.art !== "aus" && nach.art !== "aus" ? "an" : "");
  lageZeigen();
}
function neuroLauf(t) {
  requestAnimationFrame(neuroLauf);
  if (t - neuroZuletzt < 45 || !neuro.size) return;
  neuroZuletzt = t;
  const s = t / 1000, still = RUHIG.matches;
  for (const [id, n] of neuro) {
    n.x = n.x0 + (still ? 0 : Math.sin(s * n.fx + n.px) * 1.7);
    n.y = n.y0 + (still ? 0 : Math.cos(s * n.fy + n.py) * 1.5);
    n.g.setAttribute("transform", `translate(${n.x.toFixed(2)} ${n.y.toFixed(2)})`);
    n.kreis.setAttribute("r", n.art === "arbeitet" && !still ? (n.r + Math.sin(s * 2.2) * .5).toFixed(2) : n.r);
    n.g.classList.toggle("ueber", neuroUeber === id);
  }
  for (const [von, nach, l] of neuroBaender) {
    l.setAttribute("x1", von.x.toFixed(2)); l.setAttribute("y1", von.y.toFixed(2));
    l.setAttribute("x2", nach.x.toFixed(2)); l.setAttribute("y2", nach.y.toFixed(2));
  }
}
requestAnimationFrame(neuroLauf);

hoeren("fortschritt", p => {
  if (imAssistent) {
    if (p.schritt === "modelle") schrittSetzen("modelle", p.fertig >= p.gesamt && p.text === "Fertig" ? "fertig" : "laeuft", p.gesamt > 1 ? T("{0} von {1}", groesse(p.fertig / 1e6), groesse(p.gesamt / 1e6)) : "", p.gesamt > 1 ? p.fertig / p.gesamt : null);
    else if (p.schritt === "claude" || p.schritt === "dienst") schrittSetzen(p.schritt, p.fertig >= p.gesamt ? "fertig" : "laeuft", p.fertig >= p.gesamt ? "" : TF(p.text));
    return;
  }
  if (p.schritt === "modelle" && laedt) {
    const i = $(`.mz[data-n="${laedt}"] .leistebalken i`) || $(".leistebalken.wachs i");
    if (i && p.gesamt) i.style.width = Math.round(p.fertig / p.gesamt * 100) + "%";
  }
  if (p.schritt === "lernmodell" && lernBox && p.gesamt) {
    const i = $(".leistebalken i", lernBox);
    if (i) i.style.width = Math.round(p.fertig / p.gesamt * 100) + "%";
  }
  if (p.schritt === "lernmodell_fertig") {
    lernLaedt = null;
    invoke("lage").then(l => { L = l; lernmodellNehmen(p.text); });
  }
  if (p.schritt === "modell_fertig") {
    laedt = null;
    const f = nachLaden; nachLaden = null;
    invoke("lage").then(l => { L = l; if (f) f(); melde(T("{0} ist geladen", mName(p.text))); if (aktiv === "modelle") zeigeBereich("modelle"); });
  }
});
hoeren("fehler", t => {
  melde(TF(t), true);
  if (lernLaedt) { lernLaedt = null; lernmodellZeilen(); }
  if (laedt) { laedt = null; nachLaden = null; if (aktiv === "modelle") zeigeBereich("modelle"); }
  if (imAssistent) { const l = $(".ablauf li.laeuft"); if (l) { l.className = ""; $("em", l).textContent = T("Fehler"); } $(".seite.an").append(el("div.fehlerzeile", { text: t })); einrichtenLaeuft = false; }
});

(async () => {
  L = await invoke("lage");
  E = L.einstellungen;
  // the program's setting wins over what this window remembered (settings file restored, data folder moved)
  if (TAURI && E.sprache && E.sprache !== SPRACHWAHL && !new URLSearchParams(location.search).get("sprache")) {
    try { if (localStorage.getItem("ng_sprache") !== E.sprache) { localStorage.setItem("ng_sprache", E.sprache); location.reload(); return; } } catch { /* stay as we are */ }
  }
  if (TAURI && E.thema && E.thema !== THEMAWAHL) { THEMAWAHL = E.thema; try { localStorage.ng_thema = E.thema; } catch {} themaAnwenden(); }
  if (E.eingerichtet) haupt(); else assistent();
})();
