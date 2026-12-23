// Pages of the settings window that show what the memory does and how much of it reaches the
// assistant: overview, finding, core, learned. Loaded before einstellungen.js and uses its helpers
// (opt, regler, speichern …) only when a page is built.

/** Characters → tokens, the rough measure used everywhere in the window. */
const tok = z => Math.round(z / 4);
const frag = (pfad, daten = {}) => invoke("dienst", { pfad, daten });
/** Delivery value of the whole-note bonus (set from the yardstick). */
const STANDARD_BONUS = 1;

// ============================ overview ============================
let zeitArt = localStorage.uebersicht_zeit === "monat" ? "monat" : "tag";
/** The last 30 days or the last 12 months as keys, oldest first. */
function zeitEimer(art) {
  const aus = [], j = new Date(), zwei = n => String(n).padStart(2, "0");
  if (art === "monat") for (let i = 11; i >= 0; i--) { const m = new Date(j.getFullYear(), j.getMonth() - i, 1); aus.push(`${m.getFullYear()}-${zwei(m.getMonth() + 1)}`); }
  else for (let i = 29; i >= 0; i--) { const t = new Date(j.getFullYear(), j.getMonth(), j.getDate() - i); aus.push(`${t.getFullYear()}-${zwei(t.getMonth() + 1)}-${zwei(t.getDate())}`); }
  return aus;
}
/** Sums the service's daily log into days or months. */
function verlaufSammeln(v, art) {
  const keys = zeitEimer(art), n = art === "monat" ? 7 : 10;
  const w = new Map(keys.map(k => [k, { anfragen: 0, geliefert: 0, gespart: 0, gelernt: 0, notizen: 0, chats: 0 }]));
  const hol = tag => w.get((tag || "").slice(0, n));
  for (const x of v.verbrauch || []) { const e = hol(x.tag); if (!e) continue; e.anfragen += x.anfragen; e.geliefert += tok(x.zeichen); e.gespart += Math.max(0, tok(x.ganz - x.zeichen)); }
  for (const x of v.gelernt || []) { const e = hol(x.tag); if (e) e.gelernt += x.zahl; }
  for (const x of v.quellen || []) { const e = hol(x.tag); if (e) { e.notizen += x.notizen; e.chats += x.chats; } }
  return { keys, w };
}
/** Stacked bars, one per day or month. `reihen`: [field, css class, word for the legend]. */
function saeulenBild(titel, keys, w, reihen, art) {
  const max = Math.max(1, ...keys.map(k => reihen.reduce((s, [f]) => s + w.get(k)[f], 0)));
  const reihe = el("div.saeulen", { style: `grid-template-columns:repeat(${keys.length},minmax(0,1fr));gap:${keys.length > 12 ? 3 : 8}px` });
  keys.forEach((k, i) => {
    const e = w.get(k);
    const d = art === "monat" ? new Date(+k.slice(0, 4), +k.slice(5, 7) - 1, 1) : new Date(k + "T12:00:00");
    // days: a label under every Monday, so the weeks can be told apart
    const name = art === "monat" ? d.toLocaleDateString(SPRACHE, { month: "short" }) : d.getDay() === 1 ? d.toLocaleDateString(SPRACHE, { day: "numeric", month: "numeric" }) : "";
    const lang = art === "monat" ? d.toLocaleDateString(SPRACHE, { month: "long", year: "numeric" }) : d.toLocaleDateString(SPRACHE, { weekday: "long", day: "numeric", month: "long" });
    reihe.append(el("div.saeule" + (i === keys.length - 1 ? ".jetzt" : ""), { title: `${lang}: ` + reihen.map(([f, , n]) => `${zahl(e[f])} ${n}`).join(" · ") },
      el("div.stapel", {}, ...reihen.map(([f, kl]) => el("i." + kl, { style: `height:${e[f] / max * 100}%` }))),
      el("span", { text: name })));
  });
  return el("div.bild", {}, el("div.bildkopf", {}, el("b", { text: titel }), el("span.legende", {}, ...reihen.flatMap(([, kl, n]) => [el("i." + kl), n]))), reihe);
}
function verlaufKarte(v) {
  const box = el("div.karte.verlaufkarte");
  const bauen = () => {
    const { keys, w } = verlaufSammeln(v, zeitArt);
    const sum = f => keys.reduce((s, k) => s + w.get(k)[f], 0);
    const gel = sum("geliefert"), gesp = sum("gespart");
    const feld = (a, b, c) => el("div.zf", {}, el("span", { text: a }), el("b", { text: b }), c ? el("em", { text: c }) : null);
    box.replaceChildren(
      el("h3", {}, ico("kalender"), zeitArt === "monat" ? T("Die letzten 12 Monate") : T("Die letzten 30 Tage"), el("span.wachs"),
        (() => { const b = el("button.btn.klein.leer.mehrknopf" + (uebersichtMehr ? ".an" : ""), { "aria-expanded": String(uebersichtMehr) }, ico("chev"), T("Erweitert"));
          b.onclick = () => { uebersichtMehr = !uebersichtMehr; localStorage.ng_mehr_uebersicht = uebersichtMehr ? "1" : "0"; zeigeBereich("uebersicht"); }; return b; })(),
        segment([["tag", T("Pro Tag")], ["monat", T("Pro Monat")]], zeitArt, a => { zeitArt = a; localStorage.uebersicht_zeit = a; bauen(); })),
      !uebersichtMehr ? "" : el("div.zahlen", {},
        feld(T("Anfragen"), zahl(sum("anfragen")), T("Einblenden, Nachschlagen, Kern")),
        feld(T("Geliefert"), "≈ " + zahl(gel), T("Token an deine KI")),
        feld(T("Gespart"), "≈ " + zahl(gesp), gel + gesp ? T("Token · {0} % weniger als ganze Notizen", Math.round(gesp / (gel + gesp) * 100)) : T("Token gegenüber ganzen Notizen")),
        feld(T("Gelernt"), zahl(sum("gelernt")), T("neue und ergänzte Einträge")),
        feld(T("Notizen"), zahl(sum("notizen")), T("neu oder geändert")),
        feld(T("Chats"), zahl(sum("chats")), T("eingelesen"))),
      el("div.bilder", {},
        saeulenBild(T("Token an deine KI"), keys, w, [["geliefert", "geliefert", T("geliefert")], ["gespart", "gespart", T("gespart")]], zeitArt),
        saeulenBild(T("Neu im Gedächtnis"), keys, w, [["notizen", "notiz", T("Notizen")], ["chats", "chat", T("Chats")], ["gelernt", "gelernt", T("gelernt")]], zeitArt)),
      sum("anfragen") ? "" : el("div.leise.klein", { text: T("Der Verbrauch wird ab dieser Version mitgezählt. Sobald deine KI sucht, füllt sich das linke Bild.") }));
  };
  bauen();
  return box;
}
const SORTE_NAME = { vorliebe: T("Vorliebe"), korrektur: T("Korrektur"), entscheidung: T("Entscheidung"), fakt: T("Fakt"), ablauf: T("Ablauf"), erlebnis: T("Erlebnis"), aufgabe: T("Aufgabe") };
// true while the overview was built without an answer from the service: the next good status rebuilds it
/** What still needs the user, at the top of the overview: a backup, and the switch to the
 *  database. Nobody finds these by browsing the settings, so they stand where everyone looks. */
async function aufgaben() {
  const karten = [];
  const karte = (art, icon, titel, text, ...knoepfe) => karten.push(el("div.aufgabe." + art, {}, ico(icon, "gross"),
    el("div.wachs", {}, el("b", { text: titel }), el("span", { text })), el("div.a-knoepfe", {}, ...knoepfe)));
  const knopf = (text, pri, tun) => { const b = el("button.btn.klein" + (pri ? ".pri" : ""), { text }); b.onclick = async () => { b.disabled = true; try { await tun(); } finally { b.disabled = false; } }; return b; };
  const sichernJetzt = async () => {
    melde(T("Sichert …"));
    try { await invoke("sicherung_jetzt"); melde(T("Sicherung geschrieben")); } catch (e) { melde(TF(String(e)), true); }
    zeigeBereich("uebersicht");
  };
  const ordnerWaehlen = async () => {
    if (!TAURI) return melde(T("In der Vorschau nicht möglich"));
    const p = await TAURI.dialog.open({ directory: true, title: T("Ordner für die Sicherung"), defaultPath: E.sicherung_ordner || undefined });
    if (!p) return;
    speichern({ sicherung_ordner: p });
    await sichernJetzt();
  };
  if (!E.sicherung_ordner) {
    karte("warnung", "lock", T("Noch keine Sicherung"),
      T("Dein Wissen liegt nur in einer einzigen Datei auf diesem PC. Wähle einen Ordner, am besten auf einem anderen Laufwerk oder im Netzwerk. Neurogram legt dort jeden Tag eine Kopie ab."),
      knopf(T("Ordner wählen"), true, ordnerWaehlen));
  } else {
    const st = await invoke("sicherung_stand").catch(() => null);
    const tage = st?.letzte ? Math.floor((Date.now() - new Date(st.letzte.tag + "T12:00:00")) / 864e5) : null;
    if (st && st.da === false) {
      karte("warnung", "lock", T("Sicherung kommt nicht an"), T("Der Ordner {0} ist nicht erreichbar. Steck das Laufwerk an oder wähle einen anderen Ordner.", E.sicherung_ordner),
        knopf(T("Anderen Ordner wählen"), false, ordnerWaehlen), knopf(T("Jetzt sichern"), true, sichernJetzt));
    } else if (st && !st.letzte) {
      karte("warnung", "lock", T("Noch keine Kopie"), T("Der Ordner ist gewählt, aber es liegt noch keine Sicherung darin."), knopf(T("Jetzt sichern"), true, sichernJetzt));
    } else if (tage != null && tage > 3) {
      karte("warnung", "lock", T("Letzte Sicherung ist {0} Tage alt", tage), T("Neurogram sichert einmal am Tag, solange es läuft. Sichere jetzt von Hand."), knopf(T("Jetzt sichern"), true, sichernJetzt));
    }
  }
  if (!inDatenbank()) {
    karte("umstieg", "db", T("Dein Wissen liegt noch im Notizen-Ordner"),
      T("Stell auf die Datenbank um. Dann speichert und ändert deine KI ihr Wissen direkt im Gedächtnis, ohne Dateien und mit weniger Token. Der Ordner bleibt unverändert liegen, und der Weg zurück bleibt offen."),
      knopf(T("Auf Datenbank umstellen"), true, umstiegDialog));
  }
  return karten.length ? el("div.aufgaben", {}, ...karten) : null;
}

// the short overview, or every number the service counts
let uebersichtMehr = localStorage.ng_mehr_uebersicht === "1";
let uebersichtLuecke = false;
async function uebersichtSeite() {
  const [g, k, v, kern, auf, wz, sich] = await Promise.all([
    invoke("gelernt").catch(() => []), frag("/karten").catch(() => null), frag("/verlauf", { tage: 400 }).catch(() => null), frag("/kern").catch(() => null), aufgaben(),
    invoke("werkzeuge_stand").catch(() => null), E.sicherung_ordner ? invoke("sicherung_stand").catch(() => null) : null]);
  const verbunden = [E.claude ? "Claude Code" : null, ...((wz && wz.liste) || []).filter(w => w.verbunden).map(w => w.name)].filter(Boolean);
  uebersichtLuecke = !k || !v;
  const s = S || {};
  const tage = v ? verlaufSammeln(v, "tag") : null, heute = tage ? tage.w.get(tage.keys.at(-1)) : null;
  const kachel = (a, b, c, wohin, verlauf) => {
    const x = el("div.kachel" + (wohin ? ".klick" : ""), { "data-k": a }, el("span", { text: a }), el("b", { text: b }), el("em", { text: c }),
      tage && verlauf ? verlaufLinie(tage.keys.map(t => tage.w.get(t)[verlauf]), verlauf) : null);
    if (wohin) x.onclick = () => zeigeBereich(wohin);
    return x;
  };
  const offen = g.filter(x => !x.zurueck), kernTok = kern ? tok((kern.text || "").length) : null;
  const lernListe = el("ul.liste");
  if (!offen.length) lernListe.append(el("li.leise", { text: E.merksaetze === false && E.lernen === "aus" ? T("Lernen ist aus. Einschalten unter „Lernen“.") : T("Noch nichts gelernt. Neurogram sichtet deine Chats, sobald die KI ruht.") }));
  for (const x of offen.slice(0, 60)) lernListe.append(el("li", {},
    el("span.tag." + (x.art === "neu" ? "neu" : x.art === "karte" ? "ok" : "geaendert"), { text: x.art === "karte" ? T("Karte") : SORTE_NAME[x.sorte] || (x.art === "neu" ? T("Neu") : T("Ergänzt")) }),
    el("span.ellipse.wachs", { text: x.titel }), el("em", { text: datum(x.zeit) })));
  const kartenListe = el("ul.liste");
  if (!k) kartenListe.append(el("li.leise", { text: T("Dienst nicht erreichbar.") }));
  else {
    for (const w of k.wartet.slice(0, 4)) kartenListe.append(el("li", {}, el("span.tag.warte", { text: T("Wartet") }), el("span.wachs", { text: w.bereich }), el("em", { text: E.verdichten === "aus" ? T("Karten aus") : T("wenn die KI ruht") })));
    for (const f of k.fertig.slice(0, 40)) kartenListe.append(el("li", {}, el("span.tag.ok", { text: T("Aktuell") }), el("span.wachs", { text: f.bereich }), el("em", { text: datum(f.stand) })));
    if (!k.wartet.length && !k.fertig.length) kartenListe.append(el("li.leise", { text: T("Noch keine Bereiche mit 3 oder mehr Dokumenten.") }));
  }
  const oeffner = (wer, i, t, u) => { const b = el("button", {}, ico(i), el("span", {}, el("b", { text: t }), el("em", { text: u }))); b.onclick = () => invoke("fenster_oeffnen", { wer }); return b; };
  const kartenKarte = el("div.karte.uekarten", {}, el("h3", {}, ico("cards"), T("Übersichtskarten")), kartenListe);
  const rechts = el("div.rechts", {},
    el("div.grosse-oeffner", {}, oeffner("reader", "book", T("Reader"), T("Wissen lesen, durchsuchen, verlinkt folgen")), oeffner("grafik", "graph", T("Grafik"), T("Sehen, wie dein Gedächtnis wächst"))),
    el("div.karte.zustandkarte", {}, el("h3", {}, ico("check"), T("So steht es gerade")), el("div.zustandliste")), kartenKarte);
  const lernKarte = el("div.karte.lernkarte", {}, el("h3", {}, ico("spark"), T("Zuletzt gelernt")), lernListe);
  const unten = el("div.unten" + (uebersichtMehr ? ".mehr" : ""), {}, lernKarte, rechts);
  // a list without room for two rows steps back instead of showing a cut-off card
  const beob = new ResizeObserver(() => {
    const seite = unten.parentElement;
    if (!seite) return beob.disconnect();
    lernKarte.classList.toggle("weg", lernKarte.clientHeight < 74);
    // beside the list the room is what the page leaves below the state card; the card's own height would depend on the answer
    const daneben = getComputedStyle(rechts).display !== "contents";
    const platz = daneben ? seite.getBoundingClientRect().bottom - parseFloat(getComputedStyle(seite).paddingBottom) - $(".zustandliste", rechts).getBoundingClientRect().bottom - 24 : kartenKarte.clientHeight;
    kartenKarte.classList.toggle("weg", platz < 100);
  });
  beob.observe(lernKarte); beob.observe(kartenKarte); beob.observe($("#b-uebersicht"));
  zustandMehr = [
    ["werkzeuge", "werkzeuge", T("KI-Werkzeuge"), verbunden.length ? "ok" : "aus", verbunden.length ? verbunden.join(", ") : T("Verbinde deine KI")],
    ["sicherung", "allgemein", T("Sicherung"), !E.sicherung_ordner ? "wartet" : sich && sich.da !== false && sich.letzte ? "ok" : "rot",
      !E.sicherung_ordner ? T("Noch keine Sicherung") : sich && sich.da === false ? T("Ordner nicht erreichbar") : sich && sich.letzte ? T("zuletzt {0} · {1}", new Date(sich.letzte.tag + "T12:00:00").toLocaleDateString(SPRACHE), groesse(sich.letzte.mb)) : T("noch keine Kopie")]];
  zustandZeigen(rechts);
  return [
    auf,
    el("div.kacheln.raster", { "data-min": uebersichtMehr ? 225 : 150, "data-max": uebersichtMehr ? 8 : 4 },
      kachel(T("Notizen"), zahl(s.quellen?.wissen), s.eigene ? T("+ {0} von Neurogram", zahl(s.eigene)) : inDatenbank() ? T("in der Wissensdatei") : T("aus deinem Ordner"), "quellen", "notizen"),
      kachel(T("Chats"), zahl(s.quellen?.chat), T("eingelesene Gespräche"), "quellen", "chats"),
      uebersichtMehr && kachel(T("Abschnitte"), zahl(s.abschnitte), E.suchmodell ? mName(E.suchmodell) : T("nur Stichwörter"), "modelle"),
      uebersichtMehr && kachel(T("Verbindungen"), zahl(s.verbindungen), T("{0} Dinge erkannt", zahl(s.dinge))),
      kachel(T("Heute an deine KI"), heute ? zahl(heute.anfragen) + "×" : "–", heute && heute.anfragen ? T("≈ {0} Token geliefert", zahl(heute.geliefert)) : T("noch nichts gefragt"), "finden", "anfragen"),
      uebersichtMehr && kachel(T("Kern"), kernTok != null ? "≈ " + zahl(kernTok) : "–", E.kern_an ? T("von {0} Token je Sitzung", zahl(E.kern_token)) : T("ausgeschaltet"), "kern"),
      kachel(T("Gelernt"), zahl(offen.length), T("Einträge von Neurogram und deiner KI"), "gelernt", "gelernt"),
      uebersichtMehr && kachel(T("Wissensdatei"), groesse(L.datenbank_mb), T("eine Datei, liegt nur bei dir"), "quellen")),
    v ? verlaufKarte(v) : hinweis("info", T("Der Hintergrund-Dienst antwortet nicht. Starten unter „Allgemein“.")),
    unten,
  ];
}
/** The course of one number over the last 30 days as a small area, for the free half of a tile. */
function verlaufLinie(werte, art) {
  const max = Math.max(1, ...werte), n = werte.length - 1;
  const punkte = werte.map((w, i) => `${(i / n * 100).toFixed(1)},${(30 - w / max * 27).toFixed(1)}`).join(" ");
  const s = svgEl("svg", { class: "linie " + art, viewBox: "0 0 100 32", preserveAspectRatio: "none", "aria-hidden": "true" });
  s.append(svgEl("polygon", { points: `0,32 ${punkte} 100,32` }), svgEl("polyline", { points: punkte }));
  return s;
}
/** How each part of the program is doing, one line each; a click leads to its page. Follows every status. */
let zustandMehr = [];
function zustandZeigen(wo = document) {
  const box = $(".zustandliste", wo);
  if (!box || !S) return;
  const teile = [...teileListe(), ...zustandMehr], neu = JSON.stringify(teile);
  if (box.dataset.k === neu) return;
  box.dataset.k = neu;
  box.replaceChildren(...teile.map(([, wohin, name, art, text]) => {
    const b = el("button", { type: "button", title: text }, el("i.licht." + art), el("b", { text: name }), el("span.ellipse", { text }), ico("chev"));
    b.onclick = () => zeigeBereich(wohin);
    return b;
  }));
}

// ============================ finding ============================
/** Presets: how much knowledge reaches the assistant, from little to as much as possible. */
const STUFEN = [
  ["sparsam", T("Sparsam"), T("Wenig Token, nur sichere Treffer."),
    { einblenden_anzahl: 2, einblenden_zeichen: 300, einblenden_ab: 0.45, einblenden_sparsam: true, werkzeug_anzahl: 3, werkzeug_zeichen: 400 },
    { titel_mehr: 2, breite: 40, kandidaten: 12, je_notiz: 1, stark: 0.7, vermutet: "aus" }],
  ["ausgewogen", T("Ausgewogen"), T("Der Standard: gute Treffer, wenig Ballast."),
    { einblenden_anzahl: 3, einblenden_zeichen: 600, einblenden_ab: 0.3, einblenden_sparsam: true, werkzeug_anzahl: 5, werkzeug_zeichen: 600 },
    { titel_mehr: 3, breite: 60, kandidaten: 24, je_notiz: 2, stark: 0.6, vermutet: "erster" }],
  ["gruendlich", T("Gründlich"), T("Mehr Stellen, längere Texte."),
    { einblenden_anzahl: 5, einblenden_zeichen: 900, einblenden_ab: 0.2, einblenden_sparsam: false, werkzeug_anzahl: 5, werkzeug_zeichen: 900 },
    { titel_mehr: 5, breite: 120, kandidaten: 48, je_notiz: 2, stark: 0.6, vermutet: "text" }],
  ["maximal", T("Maximal"), T("So viel Wissen wie möglich zu jeder Frage."),
    { einblenden_anzahl: 8, einblenden_zeichen: 1500, einblenden_ab: 0.1, einblenden_sparsam: false, werkzeug_anzahl: 8, werkzeug_zeichen: 1500 },
    { titel_mehr: 8, breite: 200, kandidaten: 64, je_notiz: 3, stark: 0.5, vermutet: "text" }],
];
const stufeAktiv = () => (STUFEN.find(([, , , e, s]) => Object.entries(e).every(([k, w]) => E[k] === w) && Object.entries(s).every(([k, w]) => E.suche[k] === w)) || [])[0];
/** What a click on the icon next to the clock opens. On Linux the panel opens the menu and tells the program of no click. */
const symbolWahl = () => L.system === "linux" ? null : opt(T("Klick auf das Symbol neben der Uhr"), T("Das kleine Symbol zeigt, dass Neurogram läuft. Wähle, was sich beim Anklicken öffnet: die Einstellungen, der Reader zum Lesen deines Wissens oder die Grafik mit allen Verbindungen."),
  segment([["haupt", T("Einstellungen")], ["reader", T("Reader")], ["grafik", T("Grafik")]], E.symbol_klick, v => speichern({ symbol_klick: v })));
/** Rough cost of one message with these values, in tokens: texts, their headers, title lines. */
const stufeKosten = (e, s) => tok(e.einblenden_anzahl * (e.einblenden_zeichen * (e.einblenden_sparsam ? 0.7 : 0.85) + 90) + (s.titel_mehr + (s.vermutet === "titel" || s.vermutet === "erster" ? 3 : 0)) * 60);
function stufenWahl(nachher = () => zeigeBereich("finden")) {
  const aktiv = stufeAktiv();
  const box = el("div.stufen.raster", { "data-min": 190, "data-max": 5 });
  for (const [id, name, text, e, s] of STUFEN) {
    const b = el("button.stufe" + (aktiv === id ? ".an" : ""), {}, el("b", { text: name }), el("span", { text }),
      el("em", { text: T("bis {0} Stellen · höchstens ≈ {1} Token je Nachricht", e.einblenden_anzahl, zahl(Math.round(stufeKosten(e, s) / 50) * 50)) }));
    b.onclick = () => { speichern({ ...e, suche: Object.assign({}, E.suche, s) }); nachher(); };
    box.append(b);
  }
  if (!aktiv) box.append(el("div.stufe.eigen.an", {}, el("b", { text: T("Eigene Werte") }), el("span", { text: T("Du hast selbst fein eingestellt.") }), el("em", { text: T("bis {0} Stellen · höchstens ≈ {1} Token je Nachricht", E.einblenden_anzahl, zahl(Math.round(stufeKosten(E, E.suche) / 50) * 50)) })));
  return box;
}
/** Try a question: what the assistant would get with the values of this page, and what it saves. */
function findenProbe() {
  const feld = el("input", { placeholder: T("Ausprobieren: eine Frage stellen, wie du sie deiner KI stellen würdest") });
  const zeit = el("span.leise.klein", { style: "white-space:nowrap" });
  const box = el("div.probeliste"), bilanz = el("div.bilanz", { hidden: true });
  const los = async () => {
    const frage = feld.value.trim();
    if (!frage) return;
    zeit.textContent = T("Sucht …");
    try {
      const r = await frag("/suche", { frage, n: Math.max(1, E.einblenden_anzahl), max_zeichen: E.einblenden_zeichen, min_punkte: E.einblenden_ab, titel_mehr: E.suche.titel_mehr, hinweis: true });
      const mitText = r.treffer.filter(t => !t.nur_titel);
      zeit.textContent = `${zahl(r.ms)} ms`;
      box.replaceChildren(...r.treffer.map((t, i) => el("div.pt" + (t.nur_titel ? ".titel" : ""), {}, el("span.nr", { text: t.nur_titel ? "+" : i + 1 }), el("b.ellipse", { text: t.titel }), t.ueberschrift ? el("span.leise.ellipse", { text: "› " + t.ueberschrift }) : null,
        el("span.wachs"), t.vermutet ? tag(T("vielleicht"), "knapp", T("Passt dem Sinn nach, die Suche ist sich aber nicht sicher. Die KI bekommt die Stelle als „vielleicht passend“.")) : null,
        t.nur_titel ? tag(T("nur Titel"), "", T("Die KI sieht nur diese Zeile und kann die Stelle bei Bedarf holen.")) : null, t.art === "chat" ? tag(T("Chat")) : null,
        t.geteilt ? tag(t.geteilt, "ok", T("Vom Server")) : null,
        t.vermutet ? null : t.sicher > 0 ? el("span.proz", {}, el("i.sicher", { style: `--w:${Math.round(t.sicher * 100)}%` }), proz(t.sicher)) : el("span.leise.klein", { text: T("ohne Nachsortierer") }))));
      if (!r.treffer.length) box.replaceChildren(el("span.leise.klein", { text: T("Nichts sicher genug. Die KI bekäme zu dieser Frage nichts eingeblendet.") }));
      const geliefert = tok((r.text || "").length), ganz = tok(r.ganz || 0);
      bilanz.hidden = !mitText.length;
      bilanz.replaceChildren(
        el("div", {}, el("span", { text: T("Die KI bekommt") }), el("b", { text: T("≈ {0} Token", zahl(geliefert)) }), el("em", { text: T("{0} {1} mit Text", mitText.length, mitText.length === 1 ? T("Stelle") : T("Stellen")) + (r.treffer.length > mitText.length ? T(", {0} als Titel", r.treffer.length - mitText.length) : "") })),
        el("div", {}, el("span", { text: T("Die ganzen Notizen wären") }), el("b", { text: T("≈ {0} Token", zahl(ganz)) }), el("em", { text: T("wenn die KI die Dateien selbst läse") })),
        el("div.gut", {}, el("span", { text: T("Gespart") }), el("b", { text: ganz > geliefert ? `${Math.round((1 - geliefert / ganz) * 100)} %` : "–" }), el("em", { text: ganz > geliefert ? T("≈ {0} Token bei dieser Frage", zahl(ganz - geliefert)) : T("die Notizen sind kürzer als der Auszug") })));
    } catch (e) { zeit.textContent = T("Der Dienst antwortet nicht."); }
  };
  feld.onkeydown = e => { if (e.key === "Enter") los(); };
  probeNeu = () => { if (feld.isConnected) los(); };
  return el("div.probe", {}, el("label.suchfeld", {}, ico("search"), feld, zeit), bilanz, box);
}
function findenSeite() {
  const es = (k, wahlen) => segment(wahlen, E[k], v => { speichern({ [k]: v }); if (probeNeu) setTimeout(probeNeu, 350); });
  const er = (k, min, max, schritt, zeige) => regler(E[k], min, max, schritt, zeige, v => { speichern({ [k]: v }); if (probeNeu) setTimeout(probeNeu, 350); });
  const fs = (k, wahlen) => segment(wahlen, E.suche[k], v => feinSpeichern({ [k]: v }));
  const stellen = v => v === 0 ? T("aus") : `${v} ${v === 1 ? T("Stelle") : T("Stellen")}`;
  const teile = [
    kopf(T("Finden"), T("Wie viel Wissen bei deiner KI ankommt und wie gesucht wird. Änderungen gelten sofort.")),
    stufenWahl(), findenProbe(),
  ];
  const fein = [
    gruppe("chat", T("Zu jeder Nachricht (automatisch)"),
      opt(T("Stellen je Nachricht"), T("So viele passende Stellen legt Neurogram vor jede deiner Nachrichten. 0 schaltet das Einblenden aus."), er("einblenden_anzahl", 0, 12, 1, stellen)),
      opt(T("Länge je Stelle"), T("Längere Stellen geben mehr Zusammenhang, kosten aber mehr Token."), es("einblenden_zeichen", [[300, T("kurz")], [600, T("mittel")], [900, T("lang")], [1500, T("sehr lang")]])),
      opt(T("Ab welcher Sicherheit"), T("Treffer darunter bekommt die KI nicht als sicheren Treffer. Höher heißt weniger, aber passendere Erinnerungen."), er("einblenden_ab", 0, 0.9, 0.05, v => v === 0 ? T("alles") : T("ab {0}", proz(v)))),
      opt(T("Vermutlich Passendes"), T("Passt eine Stelle dem Sinn nach, ist sich die Suche aber nicht sicher: weglassen, als Titelzeile nennen oder mit kurzem Text mitgeben. Standard: Text nur für die beste, und nur wenn sonst nichts sicher ist."),
        fs("vermutet", [["aus", T("weglassen")], ["titel", T("nur Titel")], ["erster", T("beste mit Text")], ["text", T("alle mit Text")]])),
      opt(T("Sparsam einblenden"), T("Nur sichere Treffer kommen als Text, schwächere als Titelzeile. In einer Sitzung kommt nichts doppelt."), feldSchalter("einblenden_sparsam", () => zeigeBereich("finden"))),
      opt(T("Voller Text ab Sicherheit"), T("Gilt bei „Sparsam einblenden“: darunter kommt nur die Titelzeile."), feinRegler("stark", 0.3, 0.95, 0.05, v => T("ab {0}", proz(v)))),
      opt(T("Weitere Treffer als Titel"), T("Zusätzliche gute Treffer als je eine Zeile. Kostet fast nichts, und die KI weiß, was es noch gibt."), feinRegler("titel_mehr", 0, 10, 1, v => v === 0 ? T("keine") : T("bis {0} Zeilen", v))),
      opt(T("Bekannte Werte zuerst"), T("Fragt die Nachricht nach Adresse, Nummer oder Version eines bekannten Dings, steht der Wert als eine Zeile ganz oben."), schalter(E.suche.fakten !== false, v => feinSpeichern({ fakten: v }))),
      opt(T("Kurze Nachrichten auslassen"), T("„Ja, mach weiter“ braucht keine Erinnerungen. Erst ab so vielen Wörtern wird gesucht."), er("einblenden_min_woerter", 1, 8, 1, v => v <= 1 ? T("immer suchen") : T("ab {0} Wörtern", v)))),
    gruppe("search", T("Wenn die KI selbst nachschlägt"),
      opt(T("Treffer je Suche"), T("So viele Stellen liefert das Werkzeug „recall“, wenn die KI keine Zahl nennt."), er("werkzeug_anzahl", 1, 12, 1, stellen)),
      opt(T("Länge je Treffer"), T("Die KI kann jede Stelle mit „read“ ganz holen. Kurze Auszüge reichen meist."), es("werkzeug_zeichen", [[400, T("kurz")], [600, T("mittel")], [900, T("lang")], [1500, T("sehr lang")]]))),
    gruppe("sort", T("Wie gesucht wird"),
      opt(T("Bedeutung oder Wortlaut"), T("Wortlaut trifft genaue Begriffe wie Namen und Nummern. Bedeutung findet auch andere Formulierungen."),
        feinRegler("bedeutung", 0, 2, 0.1, v => v < 0.05 ? T("nur Wortlaut") : v > 1.95 ? T("nur Bedeutung") : v < 0.85 ? T("mehr Wortlaut") : v > 1.15 ? T("mehr Bedeutung") : T("ausgewogen"))),
      opt(T("Stellen je Notiz"), T("Höchstens so viele Stellen aus derselben Notiz. Weniger bringt mehr verschiedene Notizen."), fs("je_notiz", [[1, "1"], [2, "2"], [3, "3"], [5, "5"]])),
      opt(T("Chats gegenüber Notizen"), T("Gepflegte Notizen gewinnen gegen alte Chats, wenn beide ähnlich gut passen."), feinRegler("chats", 0.5, 1, 0.05, v => v >= 0.99 ? T("gleich viel") : T("Chats zählen {0}", proz(v)))),
      opt(T("Neues bevorzugen"), T("Notizen, die in den letzten Wochen geändert wurden, rücken etwas nach vorn."), feinRegler("neues", 0, 1, 0.1, v => v === 0 ? T("aus") : v <= 0.3 ? T("leicht") : v <= 0.6 ? T("deutlich") : T("stark"))),
      opt(T("Häufig Genutztes nach oben"), T("Was die KI oft bekommt, rückt bei ähnlich guten Treffern ein paar Plätze vor."), feldSchalter("rang_nutzung")),
      opt(T("Doppeltes weglassen"), T("Fast gleiche Stellen (z. B. dieselbe Regel in zwei Notizen) kommen nur einmal."), schalter(E.suche.doppelt > 0, v => feinSpeichern({ doppelt: v ? 0.92 : 0 })))),
  ];
  const zurueck = el("button.btn.klein", {}, ico("undo"), T("Standardwerte"));
  zurueck.onclick = () => {
    const [, , , e, s] = STUFEN[1];
    speichern({ ...e, einblenden_min_woerter: 3, rang_nutzung: true, suche: { ...s, bedeutung: 1, chats: 0.8, neues: 0, karten: 5, nachbarn: 3, stichwort: 0, doppelt: 0.92, fakten: true, karten_bonus: STANDARD_BONUS } });
    zeigeBereich("finden");
  };
  fein.push(gruppe("gear", T("Profi-Werte"),
    opt(T("Kandidaten je Liste"), T("So viele Stellen liefern Wort- und Bedeutungssuche jeweils, bevor gemischt wird. Standard 60."), feinRegler("breite", 20, 300, 10, v => T("{0} Stellen", v))),
    opt(T("Nachsortierer liest"), T("So viele der gemischten Kandidaten liest der Nachsortierer genau. Je 8 Stellen etwa 0,1 s auf der Grafikkarte. Standard 24."), feinRegler("kandidaten", 8, 96, 4, v => T("{0} Stellen", v))),
    opt(T("Notizen als Ganzes"), T("Jede Notiz hat eine Karteikarte (Titel, Ordner, Überschriften, Anfang). So viele der passendsten Notizen bringen ihre besten Stellen mit. Standard 5."), feinRegler("karten", 0, 20, 1, v => v === 0 ? T("aus") : T("{0} Notizen", v))),
    opt(T("Gewicht der ganzen Notiz"), T("Passt eine Notiz als Ganzes zur Frage, zählen ihre Stellen mehr. Bei 100 % zählt die Stelle der passendsten Notiz doppelt. Standard 100 %."), feinRegler("karten_bonus", 0, 2, 0.1, v => v === 0 ? T("aus") : proz(v))),
    opt(T("Verlinkte Notizen mitnehmen"), T("Notizen, auf die die besten Treffer verweisen, kommen als Kandidaten dazu. Standard 3."), feinRegler("nachbarn", 0, 12, 1, v => v === 0 ? T("aus") : T("bis {0}", v))),
    opt(T("Zurücksetzen"), T("Alle Werte dieser Seite wieder auf den Auslieferungszustand."), zurueck)));
  teile.push(erweitert("finden", [T("Zu jeder Nachricht (automatisch)"), T("Wenn die KI selbst nachschlägt"), T("Wie gesucht wird")], ...fein));
  return teile;
}

// ============================ core ============================
async function kernSeite() {
  const liste = await invoke("kern_liste");
  const box = el("div.kernliste");
  const zaehler = el("span.zaehler", { style: "white-space:nowrap" }), balken = el("div.leistebalken", { style: "width:160px" }, el("i"));
  const speichernKnopf = el("button.btn.pri.klein", { text: T("Speichern"), disabled: true });
  const vorschau = el("div.kernvorschau");
  // what the assistant gets at the start of a session, as the service puts it together right now
  const zeigen = async () => {
    let r;
    try { r = await frag("/kern"); } catch { vorschau.replaceChildren(el("span.leise", { text: T("Der Hintergrund-Dienst antwortet nicht.") })); return; }
    const t = tok((r.text || "").length);
    zaehler.replaceChildren(el("b", { text: "≈ " + zahl(t) }), " " + T("von {0} Token", zahl(E.kern_token)));
    balken.classList.toggle("voll", t > E.kern_token);
    $("i", balken).style.width = Math.min(100, t / E.kern_token * 100) + "%";
    const teile = (r.teile || []).filter(x => x.zeilen.length);
    vorschau.replaceChildren(...(teile.length ? teile.map(x => el("div.kteil", {},
      el("div.kkopf", {}, el("b", { text: x.titel }), el("span.leise", { text: T("{0} {1} · ≈ {2} Token", x.zeilen.length, x.zeilen.length === 1 ? T("Zeile") : T("Zeilen"), zahl(tok(x.zeilen.join("\n").length))) })),
      el("ul", {}, ...x.zeilen.map(z => el("li", { text: z })))))
      : [el("span.leise", { text: T("Noch leer. Sobald Neurogram deine Chats gesichtet hat oder du unten eine Zeile einträgst, steht hier, was die KI bekommt.") })]));
  };
  const schalterTeil = (k, titel, text) => opt(titel, text, schalter(E[k] !== false, v => { speichern({ [k]: v }); setTimeout(zeigen, 500); }));
  const zeile = text => {
    const i = el("input.eingabe", { value: text, placeholder: T("z. B. Antworte auf Deutsch und kurz.") });
    i.oninput = () => { speichernKnopf.disabled = false; };
    const weg = el("button.icoknopf", { title: T("Zeile entfernen") }, ico("x"));
    weg.onclick = () => { z.remove(); speichernKnopf.disabled = false; };
    const z = el("div.zeile", {}, i, weg);
    box.append(z);
    return i;
  };
  liste.forEach(k => zeile(k.text));
  const neu = el("button.btn.klein", {}, ico("plus"), T("Zeile"));
  neu.onclick = () => zeile("").focus();
  speichernKnopf.onclick = async () => {
    await invoke("kern_speichern", { texte: $$("input", box).map(i => i.value) });
    speichernKnopf.disabled = true; melde(T("Kern gespeichert")); zeigen();
  };
  zeigen();
  // counted each time it was handed over; characters, so the tokens are an estimate
  const v = await frag("/verlauf", { tage: 29 }).catch(() => null);
  const gab = v && v.verbrauch.filter(x => x.art === "kern").reduce((s, x) => ({ n: s.n + x.anfragen, z: s.z + x.zeichen }), { n: 0, z: 0 });
  return [
    kopf(T("Kern"), T("Das Wichtigste über dich. Deine KI bekommt es zu Beginn jeder Sitzung und liest es mit, deshalb verbraucht es dort jedes Mal Token."), zaehler, balken),
    E.kern_an ? null : hinweis("info", T("Der Kern ist ausgeschaltet. Einschalten unter „KI-Werkzeuge“.")),
    el("div.raster", { "data-min": 560, "data-max": 2 },
      el("section.karte.block", {}, el("h3.gkopf", {}, ico("pin"), T("Deine festen Zeilen (stehen immer ganz oben)")), box, el("div.zeile", {}, neu, el("span.wachs"), speichernKnopf),
        el("span.wachs"),
        gab ? hinweis("info", T("In den letzten 30 Tagen {0}-mal mitgegeben, zusammen ungefähr {1} Token.", zahl(gab.n), zahl(tok(gab.z)))) : null,
        seitenHinweis("learn", T("Den Kern stellt dein Rechner selbst zusammen, ohne KI. Neues dafür sammelt „Lernen“."), "lernen", T("Lernen"))),
      el("section.karte.block", {}, el("h3.gkopf", {}, ico("core"), T("Das bekommt die KI gerade")), vorschau)),
    erweitert("kern", [T("Füllt sich selbst"), T("Platz"), T("Regeln übernehmen")], gruppe("core", T("Kern"),
      schalterTeil("kern_gelernt", T("Gemerkte Wünsche und Korrekturen"), T("Gibt deiner KI mit, was „Lernen“ gesammelt hat. Ausgeschaltet bleibt es gespeichert und auffindbar, kommt aber nicht mehr von selbst mit. Einzelnes steuerst du unter „Gelernt“.")),
      schalterTeil("kern_karte", T("Landkarte des Gedächtnisses"), T("Welche Bereiche es gibt und was darin liegt. So weiß die KI, wonach sie fragen kann.")),
      schalterTeil("kern_neu", T("Zuletzt geändert"), T("Die Notizen der letzten zwei Wochen, als eine Zeile.")),
      opt(T("Platz"), T("Mehr Platz fasst mehr, kostet aber in jeder Sitzung Token."), segment([[500, "500"], [1500, "1.500"], [3000, "3.000"], [6000, "6.000"]], E.kern_token, v => { speichern({ kern_token: v }); setTimeout(zeigen, 500); }), el("span.leise.klein", { text: T("Token") })), regelnZeile())),
  ];
}

// ============================ learned ============================
let gelerntFilter = "alle", gelerntSuche = "";
async function gelerntSeite() {
  const g = await invoke("gelernt");
  const t = el("table.tab.gelernt");
  const ARTEN = { neu: ["neu", T("Neu")], geaendert: ["geaendert", T("Geändert")], karte: ["ok", T("Karte")], geloescht: ["warte", T("Gelöscht")] };
  const gruppe = x => x.art === "karte" ? "karte" : x.sorte || "sonst";
  const zeichnen = () => {
    t.replaceChildren();
    const f = gelerntSuche.toLowerCase();
    const sicht = g.filter(x => (gelerntFilter === "alle" || gruppe(x) === gelerntFilter) && (!f || (x.titel + " " + (x.nachher || "")).toLowerCase().includes(f)));
    for (const x of sicht.slice(0, 300)) {
      const [kl, name] = ARTEN[x.art] || ["warte", x.art];
      const zurueck = el("button.btn.klein", { text: x.zurueck ? T("Zurückgenommen") : T("Zurücknehmen"), disabled: !!x.zurueck });
      zurueck.onclick = async () => {
        try { await frag("/zuruecknehmen", { id: x.id }); melde(T("Zurückgenommen")); zeigeBereich("gelernt"); } catch (e) { melde(TF(String(e)), true); }
      };
      // a remembered sentence: may it stand in the core?
      let kern = null;
      if (x.sorte && !x.zurueck) {
        kern = el("select.eingabe.klein", { title: T("Soll dieser Eintrag im Kern stehen, den die KI zu Sitzungsbeginn bekommt?") });
        for (const [w, text] of [[0, T("Kern: automatisch")], [1, T("Kern: immer")], [-1, T("Kern: nie")]]) kern.append(el("option", { value: w, text, selected: (x.kern || 0) === w }));
        kern.onchange = () => frag("/merksatz", { pfad: x.pfad, kern: +kern.value }).then(() => melde(T("Gespeichert"))).catch(e => melde(TF(String(e)), true));
      }
      t.append(el("tr" + (x.zurueck ? ".zurueck" : ""), {},
        el("td", {}, el("span.tag." + kl, { text: name })),
        el("td", {}, el("details", {}, el("summary", { text: x.titel }), el("pre", { text: x.nachher || "" })), x.herkunft ? el("span.her", { text: x.herkunft, title: x.herkunft }) : null),
        el("td", {}, x.sorte ? tag(SORTE_NAME[x.sorte] || x.sorte, "wer") : null, x.wie ? tag(x.wie === "woertlich" ? T("wörtlich") : T("gefolgert"), x.wie === "woertlich" ? "ok" : "", x.wie === "woertlich" ? T("Dein eigener Satz, unverändert übernommen.") : T("Von einem Modell aus dem Gespräch abgeleitet.")) : null),
        el("td", {}, kern),
        el("td.leise", { text: datum(x.zeit) }),
        el("td", {}, zurueck)));
    }
    if (!sicht.length) t.append(el("tr", {}, el("td.leise", { text: T("Nichts in dieser Auswahl.") })));
  };
  const zahlVon = k => g.filter(x => gruppe(x) === k).length;
  const wahlen = [["alle", T("Alle {0}", g.length)], ...[["vorliebe", T("Vorlieben")], ["korrektur", T("Korrekturen")], ["entscheidung", T("Entscheidungen")], ["fakt", T("Fakten")], ["ablauf", T("Abläufe")], ["erlebnis", T("Erlebnisse")], ["aufgabe", T("Aufgaben")], ["karte", T("Karten")], ["sonst", T("Sonstiges")]]
    .filter(([k]) => zahlVon(k)).map(([k, n]) => [k, `${n} ${zahlVon(k)}`])];
  if (!wahlen.some(w => w[0] === gelerntFilter)) gelerntFilter = "alle";
  const chips = el("div.chips.links");
  for (const [k, text] of wahlen) { const b = el("button.chip" + (k === gelerntFilter ? ".an" : ""), { text }); b.onclick = () => { gelerntFilter = k; $$(".chip", chips).forEach(c => c.classList.toggle("an", c === b)); zeichnen(); }; chips.append(b); }
  const feld = el("input", { placeholder: T("In Gelerntem suchen"), value: gelerntSuche });
  feld.oninput = () => { gelerntSuche = feld.value.trim(); zeichnen(); };
  const jetzt = el("button.btn.klein", {}, ico("play"), T("Chats jetzt sichten"));
  jetzt.title = T("Sucht in deinen letzten Chats nach dauerhaften Wünschen und Korrekturen. Läuft sonst von selbst, wenn die KI ruht.");
  jetzt.onclick = async () => {
    jetzt.disabled = true; jetzt.lastChild.textContent = T("Sichtet …");
    try { await frag("/helfer"); } catch (e) { melde(TF(String(e)), true); }
    setTimeout(() => zeigeBereich("gelernt"), 4000);
  };
  zeichnen();
  return [kopf(T("Gelernt"), T("Alles, was Neurogram oder deine KI selbst eingetragen haben. Zurücknehmen stellt den Stand davor wieder her."), jetzt),
    g.length ? el("div.zeile.breit", {}, chips, el("span.wachs"), el("label.suchfeld.schmal", {}, ico("search"), feld)) : null,
    g.length ? el("div.karte.tafel", {}, t) : el("div.leer-hinweis", { text: T("Noch nichts. Neurogram sichtet deine Chats von selbst, sobald die KI eine Weile ruht: dauerhafte Wünsche („ab jetzt immer …“) und Korrekturen übernimmt es wörtlich, ganz ohne KI. Mit „Chats jetzt sichten“ geht es sofort los.") })];
}

// ============================ coding assistants ============================
async function werkzeugeSeite() {
  const r = await invoke("werkzeuge_stand").catch(() => ({ liste: [], schnipsel: "" }));
  const box = el("div.wzliste.raster", { "data-min": 720, "data-max": 3 });
  const unter = el("div");
  const zeichnen = liste => {
    box.replaceChildren();
    // Claude Code: hooks, tools and the core, all behind one switch
    box.append(el("div.wz" + (E.claude ? ".an" : "") + (L.claude_da ? "" : ".fehlt"), {},
      el("div.wzk", {}, el("b", { text: "Claude Code" }), E.claude ? tag(T("Verbunden"), "ok") : L.claude_da ? tag(T("Gefunden")) : tag(T("Nicht gefunden"))),
      el("span.wzt", { text: T("Erinnerungen zu jeder Nachricht, Kern zu Sitzungsbeginn, Werkzeuge zum Nachschlagen und Merken.") }),
      el("div.steuer", {}, schalter(E.claude, v => { speichern({ claude: v }); setTimeout(() => zeigeBereich("werkzeuge"), 600); }))));
    // what is on this machine first; the rest folds away so the page stays short
    const fehlt = liste.filter(w => !w.verbunden && !w.da);
    const mehr = el("details.wzmehr", { open: fehlt.length === liste.length }, el("summary", { text: T("Weitere Werkzeuge ({0}, hier nicht gefunden)", fehlt.length) }));
    for (const w of [...liste].sort((a, b) => (b.verbunden - a.verbunden) || (b.da - a.da))) {
      const setzen = async (an, hooks, hinweis) => {
        try { zeichnen(await invoke("werkzeug_setzen", { id: w.id, an, hooks, hinweis })); melde(an ? T("{0} verbunden. Einmal neu starten.", w.name) : T("{0} getrennt", w.name)); }
        catch (x) { melde(TF(String(x)), true); zeichnen(liste); }
      };
      const extra = el("div.wzx");
      if (w.verbunden && w.hooks) extra.append(el("label.haken", { title: T("Legt passende Erinnerungen von selbst vor jede Nachricht und den Kern an den Anfang jeder Sitzung. Dafür trägt Neurogram zwei Hooks ein.") },
        el("input", { type: "checkbox", checked: w.hooks_an, onchange: x => setzen(true, x.target.checked, w.regeln_an) }), T("Automatisch einblenden")));
      if (w.verbunden && w.regeln) extra.append(el("label.haken", { title: T("Schreibt einen kurzen, markierten Absatz ans Ende von {0}: wann das Werkzeug nachschlagen und merken soll. Dein eigener Text bleibt.", w.regeln) },
        el("input", { type: "checkbox", checked: w.regeln_an, onchange: x => setzen(true, w.hooks_an, x.target.checked) }), T("Hinweis in {0}", w.regeln)));
      (w.verbunden || w.da ? box : mehr).append(el("div.wz" + (w.verbunden ? ".an" : "") + (w.da ? "" : ".fehlt"), {},
        el("div.wzk", {}, el("b", { text: w.name }), w.verbunden ? tag(T("Verbunden"), "ok") : w.da ? tag(T("Gefunden")) : tag(T("Nicht gefunden"))),
        el("span.wzt.ellipse", { text: w.verbunden || w.da ? w.datei : T("Verbinden geht trotzdem; der Eintrag wartet dann auf das Programm."), title: w.datei }),
        extra,
        // a new connection starts with everything the assistant can take
        el("div.steuer", {}, schalter(w.verbunden, v => setzen(v, v && w.hooks, false))),
        // Codex runs new hooks only after the user approved them there
        w.hooks_warten ? el("div.wzw", {}, ico("info"), el("span", { text: T("Noch ein Schritt: Beim nächsten Start fragt {0}, ob die neuen Hooks laufen dürfen („Hooks need review“). Stimme dort zu, erst dann blendet Neurogram Erinnerungen von selbst ein.", w.name) })) : null));
    }
    unter.replaceChildren(...(fehlt.length ? [mehr] : []));
  };
  zeichnen(r.liste);
  const kopie = el("button.btn.klein", {}, ico("kopie"), T("Kopieren"));
  kopie.onclick = () => navigator.clipboard.writeText(r.schnipsel).then(() => melde(T("Kopiert")));
  return [
    kopf(T("KI-Werkzeuge"), T("Welche Programme dein Gedächtnis nutzen. Alle teilen sich dasselbe Wissen.")),
    box, unter,
    erweitert("werkzeuge", [T("Ein anderes Werkzeug"), T("Kern zu Sitzungsbeginn"), T("Regeln übernehmen")],
    el("div.karte.wzandere", {}, el("div", {}, el("b", { text: T("Jedes Werkzeug mit MCP") }),
      el("span.leise", { text: T("Diesen Eintrag in die MCP-Einstellungen des Werkzeugs kopieren. Auf Linux und macOS geht dasselbe mit „ngr connect“.") })),
      el("pre", { text: r.schnipsel }), kopie),
    gruppe("plug", T("Was die Werkzeuge bekommen"),
      opt(T("Kern zu Sitzungsbeginn"), T("Das Wichtigste über dich, einmal je Sitzung. Inhalt und Platz unter „Kern“."), feldSchalter("kern_an")),
      regelnZeile(),
      opt(T("Erinnerungen zu jeder Nachricht"), T("Wie viele Stellen, wie lang und ab welcher Sicherheit: unter „Finden“."),
        (() => { const b = el("button.btn.klein", {}, ico("search"), T("Finden öffnen")); b.onclick = () => zeigeBereich("finden"); return b; })()))),
  ];
}
