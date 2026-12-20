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
  const reihe = el("div.saeulen", { style: `grid-template-columns:repeat(${keys.length},1fr);gap:${keys.length > 12 ? 3 : 8}px` });
  keys.forEach((k, i) => {
    const e = w.get(k);
    const d = art === "monat" ? new Date(+k.slice(0, 4), +k.slice(5, 7) - 1, 1) : new Date(k + "T12:00:00");
    // days: a label under every Monday, so the weeks can be told apart
    const name = art === "monat" ? d.toLocaleDateString("de-DE", { month: "short" }) : d.getDay() === 1 ? `${d.getDate()}.${d.getMonth() + 1}.` : "";
    const lang = art === "monat" ? d.toLocaleDateString("de-DE", { month: "long", year: "numeric" }) : d.toLocaleDateString("de-DE", { weekday: "long", day: "numeric", month: "long" });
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
      el("h3", {}, ico("kalender"), zeitArt === "monat" ? "Die letzten 12 Monate" : "Die letzten 30 Tage", el("span.wachs"),
        segment([["tag", "Pro Tag"], ["monat", "Pro Monat"]], zeitArt, a => { zeitArt = a; localStorage.uebersicht_zeit = a; bauen(); })),
      el("div.zahlen", {},
        feld("Anfragen", zahl(sum("anfragen")), "Einblenden, Nachschlagen, Kern"),
        feld("Geliefert", "≈ " + zahl(gel), "Token an deine KI"),
        feld("Gespart", "≈ " + zahl(gesp), gel + gesp ? `Token · ${Math.round(gesp / (gel + gesp) * 100)} % weniger als ganze Notizen` : "Token gegenüber ganzen Notizen"),
        feld("Gelernt", zahl(sum("gelernt")), "neue und ergänzte Einträge"),
        feld("Notizen", zahl(sum("notizen")), "neu oder geändert"),
        feld("Chats", zahl(sum("chats")), "eingelesen")),
      el("div.bilder", {},
        saeulenBild("Token an deine KI", keys, w, [["geliefert", "geliefert", "geliefert"], ["gespart", "gespart", "gespart"]], zeitArt),
        saeulenBild("Neu im Gedächtnis", keys, w, [["notizen", "notiz", "Notizen"], ["chats", "chat", "Chats"], ["gelernt", "gelernt", "gelernt"]], zeitArt)),
      sum("anfragen") ? "" : el("div.leise.klein", { text: "Der Verbrauch wird ab dieser Version mitgezählt. Sobald deine KI sucht, füllt sich das linke Bild." }));
  };
  bauen();
  return box;
}
const SORTE_NAME = { vorliebe: "Vorliebe", korrektur: "Korrektur", entscheidung: "Entscheidung", fakt: "Fakt", ablauf: "Ablauf", erlebnis: "Erlebnis", aufgabe: "Aufgabe" };
async function uebersichtSeite() {
  const [g, k, v, kern] = await Promise.all([
    invoke("gelernt").catch(() => []), frag("/karten").catch(() => null), frag("/verlauf", { tage: 400 }).catch(() => null), frag("/kern").catch(() => null)]);
  const s = S || {};
  const kachel = (a, b, c, wohin) => {
    const x = el("div.kachel" + (wohin ? ".klick" : ""), { "data-k": a }, el("span", { text: a }), el("b", { text: b }), el("em", { text: c }));
    if (wohin) x.onclick = () => zeigeBereich(wohin);
    return x;
  };
  const tage = v ? verlaufSammeln(v, "tag") : null, heute = tage ? tage.w.get(tage.keys.at(-1)) : null;
  const offen = g.filter(x => !x.zurueck), kernTok = kern ? tok((kern.text || "").length) : null;
  const lernListe = el("ul.liste");
  if (!offen.length) lernListe.append(el("li.leise", { text: E.merksaetze === false && E.lernen === "aus" ? "Lernen ist aus. Einschalten unter „Lernen“." : "Noch nichts gelernt. Neurogram sichtet deine Chats, sobald die KI ruht." }));
  for (const x of offen.slice(0, 6)) lernListe.append(el("li", {},
    el("span.tag." + (x.art === "neu" ? "neu" : x.art === "karte" ? "ok" : "geaendert"), { text: x.art === "karte" ? "Karte" : SORTE_NAME[x.sorte] || (x.art === "neu" ? "Neu" : "Ergänzt") }),
    el("span.ellipse.wachs", { text: x.titel }), el("em", { text: datum(x.zeit) })));
  const kartenListe = el("ul.liste");
  if (!k) kartenListe.append(el("li.leise", { text: "Dienst nicht erreichbar." }));
  else {
    for (const w of k.wartet.slice(0, 4)) kartenListe.append(el("li", {}, el("span.tag.warte", { text: "Wartet" }), el("span.wachs", { text: w.bereich }), el("em", { text: E.verdichten === "aus" ? "Karten aus" : "wenn die KI ruht" })));
    for (const f of k.fertig.slice(0, 6 - Math.min(4, k.wartet.length))) kartenListe.append(el("li", {}, el("span.tag.ok", { text: "Aktuell" }), el("span.wachs", { text: f.bereich }), el("em", { text: datum(f.stand) })));
    if (!k.wartet.length && !k.fertig.length) kartenListe.append(el("li.leise", { text: "Noch keine Bereiche mit 3 oder mehr Dokumenten." }));
  }
  const oeffner = (wer, i, t, u) => { const b = el("button", {}, ico(i), el("span", {}, el("b", { text: t }), el("em", { text: u }))); b.onclick = () => invoke("fenster_oeffnen", { wer }); return b; };
  return [
    el("div.kacheln", {},
      kachel("Notizen", zahl(s.quellen?.wissen), s.eigene ? `+ ${zahl(s.eigene)} von Neurogram` : "aus deinem Ordner", "quellen"),
      kachel("Chats", zahl(s.quellen?.chat), "eingelesene Gespräche", "quellen"),
      kachel("Abschnitte", zahl(s.abschnitte), E.suchmodell ? mName(E.suchmodell) : "nur Stichwörter", "modelle"),
      kachel("Verbindungen", zahl(s.verbindungen), `${zahl(s.dinge)} Dinge erkannt`),
      kachel("Heute an deine KI", heute ? zahl(heute.anfragen) + "×" : "–", heute && heute.anfragen ? `≈ ${zahl(heute.geliefert)} Token geliefert` : "noch nichts gefragt", "finden"),
      kachel("Kern", kernTok != null ? "≈ " + zahl(kernTok) : "–", E.kern_an ? `von ${zahl(E.kern_token)} Token je Sitzung` : "ausgeschaltet", "kern"),
      kachel("Gelernt", zahl(offen.length), "Einträge von Neurogram und deiner KI", "gelernt"),
      kachel("Wissensdatei", groesse(L.datenbank_mb), "eine Datei, liegt nur bei dir", "quellen")),
    v ? verlaufKarte(v) : hinweis("info", "Der Hintergrund-Dienst antwortet nicht. Starten unter „Allgemein“."),
    el("div.grosse-oeffner", {}, oeffner("reader", "book", "Reader", "Wissen lesen, durchsuchen, verlinkt folgen"), oeffner("grafik", "graph", "Grafik", "Sehen, wie dein Gedächtnis wächst")),
    el("div.zwei", {},
      el("div.karte", {}, el("h3", {}, ico("spark"), "Zuletzt gelernt"), lernListe),
      el("div.karte", {}, el("h3", {}, ico("cards"), "Übersichtskarten"), kartenListe)),
  ];
}

// ============================ finding ============================
/** Presets: how much knowledge reaches the assistant, from little to as much as possible. */
const STUFEN = [
  ["sparsam", "Sparsam", "Wenig Token, nur sichere Treffer.",
    { einblenden_anzahl: 2, einblenden_zeichen: 300, einblenden_ab: 0.45, einblenden_sparsam: true, werkzeug_anzahl: 3, werkzeug_zeichen: 400 },
    { titel_mehr: 2, breite: 40, kandidaten: 12, je_notiz: 1, stark: 0.7, vermutet: "aus" }],
  ["ausgewogen", "Ausgewogen", "Der Standard: gute Treffer, wenig Ballast.",
    { einblenden_anzahl: 3, einblenden_zeichen: 600, einblenden_ab: 0.3, einblenden_sparsam: true, werkzeug_anzahl: 3, werkzeug_zeichen: 600 },
    { titel_mehr: 3, breite: 60, kandidaten: 24, je_notiz: 2, stark: 0.6, vermutet: "erster" }],
  ["gruendlich", "Gründlich", "Mehr Stellen, längere Texte.",
    { einblenden_anzahl: 5, einblenden_zeichen: 900, einblenden_ab: 0.2, einblenden_sparsam: false, werkzeug_anzahl: 5, werkzeug_zeichen: 900 },
    { titel_mehr: 5, breite: 120, kandidaten: 48, je_notiz: 2, stark: 0.6, vermutet: "text" }],
  ["maximal", "Maximal", "So viel Wissen wie möglich zu jeder Frage.",
    { einblenden_anzahl: 8, einblenden_zeichen: 1500, einblenden_ab: 0.1, einblenden_sparsam: false, werkzeug_anzahl: 8, werkzeug_zeichen: 1500 },
    { titel_mehr: 8, breite: 200, kandidaten: 64, je_notiz: 3, stark: 0.5, vermutet: "text" }],
];
const stufeAktiv = () => (STUFEN.find(([, , , e, s]) => Object.entries(e).every(([k, w]) => E[k] === w) && Object.entries(s).every(([k, w]) => E.suche[k] === w)) || [])[0];
/** Rough cost of one message with these values, in tokens: texts, their headers, title lines. */
const stufeKosten = (e, s) => tok(e.einblenden_anzahl * (e.einblenden_zeichen * (e.einblenden_sparsam ? 0.7 : 0.85) + 90) + (s.titel_mehr + (s.vermutet === "titel" || s.vermutet === "erster" ? 3 : 0)) * 60);
function stufenWahl() {
  const aktiv = stufeAktiv();
  const box = el("div.stufen");
  for (const [id, name, text, e, s] of STUFEN) {
    const b = el("button.stufe" + (aktiv === id ? ".an" : ""), {}, el("b", { text: name }), el("span", { text }),
      el("em", { text: `bis ${e.einblenden_anzahl} Stellen · höchstens ≈ ${zahl(Math.round(stufeKosten(e, s) / 50) * 50)} Token je Nachricht` }));
    b.onclick = () => { speichern({ ...e, suche: Object.assign({}, E.suche, s) }); zeigeBereich("finden"); };
    box.append(b);
  }
  if (!aktiv) box.append(el("div.stufe.eigen.an", {}, el("b", { text: "Eigene Werte" }), el("span", { text: "Du hast selbst fein eingestellt." }), el("em", { text: `bis ${E.einblenden_anzahl} Stellen · höchstens ≈ ${zahl(Math.round(stufeKosten(E, E.suche) / 50) * 50)} Token je Nachricht` })));
  return box;
}
/** Try a question: what the assistant would get with the values of this page, and what it saves. */
function findenProbe() {
  const feld = el("input", { placeholder: "Ausprobieren: eine Frage stellen, wie du sie deiner KI stellen würdest" });
  const zeit = el("span.leise.klein", { style: "white-space:nowrap" });
  const box = el("div.probeliste"), bilanz = el("div.bilanz", { hidden: true });
  const los = async () => {
    const frage = feld.value.trim();
    if (!frage) return;
    zeit.textContent = "Sucht …";
    try {
      const r = await frag("/suche", { frage, n: Math.max(1, E.einblenden_anzahl), max_zeichen: E.einblenden_zeichen, min_punkte: E.einblenden_ab, titel_mehr: E.suche.titel_mehr, hinweis: true });
      const mitText = r.treffer.filter(t => !t.nur_titel);
      zeit.textContent = `${zahl(r.ms)} ms`;
      box.replaceChildren(...r.treffer.map((t, i) => el("div.pt" + (t.nur_titel ? ".titel" : ""), {}, el("span.nr", { text: t.nur_titel ? "+" : i + 1 }), el("b.ellipse", { text: t.titel }), t.ueberschrift ? el("span.leise.ellipse", { text: "› " + t.ueberschrift }) : null,
        el("span.wachs"), t.vermutet ? tag("vielleicht", "knapp", "Passt dem Sinn nach, die Suche ist sich aber nicht sicher. Die KI bekommt die Stelle als „vielleicht passend“.") : null,
        t.nur_titel ? tag("nur Titel", "", "Die KI sieht nur diese Zeile und kann die Stelle bei Bedarf holen.") : null, t.art === "chat" ? tag("Chat") : null,
        t.geteilt ? tag(t.geteilt, "ok", "Vom Server") : null,
        t.vermutet ? null : t.sicher > 0 ? el("span.proz", {}, el("i.sicher", { style: `--w:${Math.round(t.sicher * 100)}%` }), proz(t.sicher)) : el("span.leise.klein", { text: "ohne Nachsortierer" }))));
      if (!r.treffer.length) box.replaceChildren(el("span.leise.klein", { text: "Nichts sicher genug. Die KI bekäme zu dieser Frage nichts eingeblendet." }));
      const geliefert = tok((r.text || "").length), ganz = tok(r.ganz || 0);
      bilanz.hidden = !mitText.length;
      bilanz.replaceChildren(
        el("div", {}, el("span", { text: "Die KI bekommt" }), el("b", { text: `≈ ${zahl(geliefert)} Token` }), el("em", { text: `${mitText.length} ${mitText.length === 1 ? "Stelle" : "Stellen"} mit Text` + (r.treffer.length > mitText.length ? `, ${r.treffer.length - mitText.length} als Titel` : "") })),
        el("div", {}, el("span", { text: "Die ganzen Notizen wären" }), el("b", { text: `≈ ${zahl(ganz)} Token` }), el("em", { text: "wenn die KI die Dateien selbst läse" })),
        el("div.gut", {}, el("span", { text: "Gespart" }), el("b", { text: ganz > geliefert ? `${Math.round((1 - geliefert / ganz) * 100)} %` : "–" }), el("em", { text: ganz > geliefert ? `≈ ${zahl(ganz - geliefert)} Token bei dieser Frage` : "die Notizen sind kürzer als der Auszug" })));
    } catch (e) { zeit.textContent = "Der Dienst antwortet nicht."; }
  };
  feld.onkeydown = e => { if (e.key === "Enter") los(); };
  probeNeu = () => { if (feld.isConnected) los(); };
  return el("div.probe", {}, el("label.suchfeld", {}, ico("search"), feld, zeit), bilanz, box);
}
function findenSeite() {
  const es = (k, wahlen) => segment(wahlen, E[k], v => { speichern({ [k]: v }); if (probeNeu) setTimeout(probeNeu, 350); });
  const er = (k, min, max, schritt, zeige) => regler(E[k], min, max, schritt, zeige, v => { speichern({ [k]: v }); if (probeNeu) setTimeout(probeNeu, 350); });
  const fs = (k, wahlen) => segment(wahlen, E.suche[k], v => feinSpeichern({ [k]: v }));
  const stellen = v => v === 0 ? "aus" : `${v} ${v === 1 ? "Stelle" : "Stellen"}`;
  const teile = [
    kopf("Finden", "Wie viel Wissen bei deiner KI ankommt und wie gesucht wird. Änderungen gelten sofort.", profiSchalter()),
    stufenWahl(), findenProbe(),
    zwischen("Zu jeder Nachricht (automatisch)"),
    el("div.kompakt", {},
      opt("Stellen je Nachricht", "So viele passende Stellen legt Neurogram vor jede deiner Nachrichten. 0 schaltet das Einblenden aus.", er("einblenden_anzahl", 0, 12, 1, stellen)),
      opt("Länge je Stelle", "Längere Stellen geben mehr Zusammenhang, kosten aber mehr Token.", es("einblenden_zeichen", [[300, "kurz"], [600, "mittel"], [900, "lang"], [1500, "sehr lang"]])),
      opt("Ab welcher Sicherheit", "Treffer darunter bekommt die KI nicht als sicheren Treffer. Höher heißt weniger, aber passendere Erinnerungen.", er("einblenden_ab", 0, 0.9, 0.05, v => v === 0 ? "alles" : "ab " + proz(v))),
      opt("Vermutlich Passendes", "Passt eine Stelle dem Sinn nach, ist sich die Suche aber nicht sicher: weglassen, als Titelzeile nennen oder mit kurzem Text mitgeben. Standard: Text nur für die beste, und nur wenn sonst nichts sicher ist.",
        fs("vermutet", [["aus", "weglassen"], ["titel", "nur Titel"], ["erster", "beste mit Text"], ["text", "alle mit Text"]])),
      opt("Sparsam einblenden", "Nur sichere Treffer kommen als Text, schwächere als Titelzeile. In einer Sitzung kommt nichts doppelt.", feldSchalter("einblenden_sparsam", () => zeigeBereich("finden"))),
      opt("Voller Text ab Sicherheit", "Gilt bei „Sparsam einblenden“: darunter kommt nur die Titelzeile.", feinRegler("stark", 0.3, 0.95, 0.05, v => "ab " + proz(v))),
      opt("Weitere Treffer als Titel", "Zusätzliche gute Treffer als je eine Zeile. Kostet fast nichts, und die KI weiß, was es noch gibt.", feinRegler("titel_mehr", 0, 10, 1, v => v === 0 ? "keine" : `bis ${v} Zeilen`)),
      opt("Bekannte Werte zuerst", "Fragt die Nachricht nach Adresse, Nummer oder Version eines bekannten Dings, steht der Wert als eine Zeile ganz oben.", schalter(E.suche.fakten !== false, v => feinSpeichern({ fakten: v }))),
      opt("Kurze Nachrichten auslassen", "„Ja, mach weiter“ braucht keine Erinnerungen. Erst ab so vielen Wörtern wird gesucht.", er("einblenden_min_woerter", 1, 8, 1, v => v <= 1 ? "immer suchen" : `ab ${v} Wörtern`))),
    zwischen("Wenn die KI selbst nachschlägt"),
    el("div.kompakt", {},
      opt("Treffer je Suche", "So viele Stellen liefert das Werkzeug „erinnern“, wenn die KI keine Zahl nennt.", er("werkzeug_anzahl", 1, 12, 1, stellen)),
      opt("Länge je Treffer", "Die KI kann jede Stelle mit „lesen“ ganz holen. Kurze Auszüge reichen meist.", es("werkzeug_zeichen", [[400, "kurz"], [600, "mittel"], [900, "lang"], [1500, "sehr lang"]]))),
    zwischen("Wie gesucht wird"),
    el("div.kompakt", {},
      opt("Bedeutung oder Wortlaut", "Wortlaut trifft genaue Begriffe wie Namen und Nummern. Bedeutung findet auch andere Formulierungen.",
        feinRegler("bedeutung", 0, 2, 0.1, v => v < 0.05 ? "nur Wortlaut" : v > 1.95 ? "nur Bedeutung" : v < 0.85 ? "mehr Wortlaut" : v > 1.15 ? "mehr Bedeutung" : "ausgewogen")),
      opt("Stellen je Notiz", "Höchstens so viele Stellen aus derselben Notiz. Weniger bringt mehr verschiedene Notizen.", fs("je_notiz", [[1, "1"], [2, "2"], [3, "3"], [5, "5"]])),
      opt("Chats gegenüber Notizen", "Gepflegte Notizen gewinnen gegen alte Chats, wenn beide ähnlich gut passen.", feinRegler("chats", 0.5, 1, 0.05, v => v >= 0.99 ? "gleich viel" : `Chats zählen ${proz(v)}`)),
      opt("Neues bevorzugen", "Notizen, die in den letzten Wochen geändert wurden, rücken etwas nach vorn.", feinRegler("neues", 0, 1, 0.1, v => v === 0 ? "aus" : v <= 0.3 ? "leicht" : v <= 0.6 ? "deutlich" : "stark")),
      opt("Häufig Genutztes nach oben", "Was die KI oft bekommt, rückt bei ähnlich guten Treffern ein paar Plätze vor.", feldSchalter("rang_nutzung")),
      opt("Doppeltes weglassen", "Fast gleiche Stellen (z. B. dieselbe Regel in zwei Notizen) kommen nur einmal.", schalter(E.suche.doppelt > 0, v => feinSpeichern({ doppelt: v ? 0.92 : 0 })))),
  ];
  if (profi) {
    const zurueck = el("button.btn.klein", {}, ico("undo"), "Standardwerte");
    zurueck.onclick = () => {
      const [, , , e, s] = STUFEN[1];
      speichern({ ...e, einblenden_min_woerter: 3, rang_nutzung: true, suche: { ...s, bedeutung: 1, chats: 0.8, neues: 0, karten: 5, nachbarn: 3, stichwort: 0, doppelt: 0.92, fakten: true, karten_bonus: STANDARD_BONUS } });
      zeigeBereich("finden");
    };
    teile.push(zwischen("Profi-Werte"), el("div.kompakt", {},
      opt("Kandidaten je Liste", "So viele Stellen liefern Wort- und Bedeutungssuche jeweils, bevor gemischt wird. Standard 60.", feinRegler("breite", 20, 300, 10, v => `${v} Stellen`)),
      opt("Nachsortierer liest", "So viele der gemischten Kandidaten liest der Nachsortierer genau. Je 8 Stellen etwa 0,1 s auf der Grafikkarte. Standard 24.", feinRegler("kandidaten", 8, 96, 4, v => `${v} Stellen`)),
      opt("Notizen als Ganzes", "Jede Notiz hat eine Karteikarte (Titel, Ordner, Überschriften, Anfang). So viele der passendsten Notizen bringen ihre besten Stellen mit. Standard 5.", feinRegler("karten", 0, 20, 1, v => v === 0 ? "aus" : `${v} Notizen`)),
      opt("Gewicht der ganzen Notiz", "Passt eine Notiz als Ganzes zur Frage, zählen ihre Stellen mehr. Bei 100 % zählt die Stelle der passendsten Notiz doppelt. Standard 100 %.", feinRegler("karten_bonus", 0, 2, 0.1, v => v === 0 ? "aus" : proz(v))),
      opt("Verlinkte Notizen mitnehmen", "Notizen, auf die die besten Treffer verweisen, kommen als Kandidaten dazu. Standard 3.", feinRegler("nachbarn", 0, 12, 1, v => v === 0 ? "aus" : `bis ${v}`)),
      opt("Zurücksetzen", "Alle Werte dieser Seite wieder auf den Auslieferungszustand.", zurueck)));
  }
  return teile;
}

// ============================ core ============================
async function kernSeite() {
  const liste = await invoke("kern_liste");
  const box = el("div.kernliste");
  const zaehler = el("span.zaehler", { style: "white-space:nowrap" }), balken = el("div.leistebalken", { style: "width:160px" }, el("i"));
  const speichernKnopf = el("button.btn.pri.klein", { text: "Speichern", disabled: true });
  const vorschau = el("div.kernvorschau");
  // what the assistant gets at the start of a session, as the service puts it together right now
  const zeigen = async () => {
    let r;
    try { r = await frag("/kern"); } catch { vorschau.replaceChildren(el("span.leise", { text: "Der Hintergrund-Dienst antwortet nicht." })); return; }
    const t = tok((r.text || "").length);
    zaehler.replaceChildren(el("b", { text: "≈ " + zahl(t) }), ` von ${zahl(E.kern_token)} Token`);
    balken.classList.toggle("voll", t > E.kern_token);
    $("i", balken).style.width = Math.min(100, t / E.kern_token * 100) + "%";
    const teile = (r.teile || []).filter(x => x.zeilen.length);
    vorschau.replaceChildren(...(teile.length ? teile.map(x => el("div.kteil", {},
      el("div.kkopf", {}, el("b", { text: x.titel }), el("span.leise", { text: `${x.zeilen.length} ${x.zeilen.length === 1 ? "Zeile" : "Zeilen"} · ≈ ${zahl(tok(x.zeilen.join("\n").length))} Token` })),
      el("ul", {}, ...x.zeilen.map(z => el("li", { text: z })))))
      : [el("span.leise", { text: "Noch leer. Sobald Neurogram deine Chats gesichtet hat oder du unten eine Zeile einträgst, steht hier, was die KI bekommt." })]));
  };
  const schalterTeil = (k, titel, text) => opt(titel, text, schalter(E[k] !== false, v => { speichern({ [k]: v }); setTimeout(zeigen, 500); }));
  const zeile = text => {
    const i = el("input.eingabe", { value: text, placeholder: "z. B. Antworte auf Deutsch und kurz." });
    i.oninput = () => { speichernKnopf.disabled = false; };
    const weg = el("button.icoknopf", { title: "Zeile entfernen" }, ico("x"));
    weg.onclick = () => { z.remove(); speichernKnopf.disabled = false; };
    const z = el("div.zeile", {}, i, weg);
    box.append(z);
    return i;
  };
  liste.forEach(k => zeile(k.text));
  const neu = el("button.btn.klein", {}, ico("plus"), "Zeile");
  neu.onclick = () => zeile("").focus();
  speichernKnopf.onclick = async () => {
    await invoke("kern_speichern", { texte: $$("input", box).map(i => i.value) });
    speichernKnopf.disabled = true; melde("Kern gespeichert"); zeigen();
  };
  zeigen();
  return [
    kopf("Kern", "Das Wichtigste über dich. Deine KI bekommt es zu Beginn jeder Sitzung, ohne danach zu suchen.", zaehler, balken),
    E.kern_an ? null : hinweis("info", "Der Kern ist ausgeschaltet. Einschalten unter „KI-Werkzeuge“."),
    zwischen("Füllt sich selbst"),
    el("div.kompakt", {},
      schalterTeil("kern_gelernt", "Was du gesagt hast", "Deine dauerhaften Wünsche und Korrekturen aus den Chats, wörtlich. Einzelnes steuerst du unter „Gelernt“."),
      schalterTeil("kern_karte", "Landkarte des Gedächtnisses", "Welche Bereiche es gibt und was darin liegt. So weiß die KI, wonach sie fragen kann."),
      schalterTeil("kern_neu", "Zuletzt geändert", "Die Notizen der letzten zwei Wochen, als eine Zeile."),
      opt("Platz", "Mehr Platz fasst mehr, kostet aber in jeder Sitzung Token.", segment([[500, "500"], [1500, "1.500"], [3000, "3.000"], [6000, "6.000"]], E.kern_token, v => { speichern({ kern_token: v }); setTimeout(zeigen, 500); }), el("span.leise.klein", { text: "Token" }))),
    zwischen("Deine festen Zeilen (stehen immer ganz oben)"),
    box, el("div.zeile", {}, neu, el("span.wachs"), speichernKnopf),
    zwischen("Das bekommt die KI gerade"),
    vorschau,
  ];
}

// ============================ learned ============================
let gelerntFilter = "alle", gelerntSuche = "";
async function gelerntSeite() {
  const g = await invoke("gelernt");
  const t = el("table.tab.gelernt");
  const ARTEN = { neu: ["neu", "Neu"], geaendert: ["geaendert", "Geändert"], karte: ["ok", "Karte"], geloescht: ["warte", "Gelöscht"] };
  const gruppe = x => x.art === "karte" ? "karte" : x.sorte || "sonst";
  const zeichnen = () => {
    t.replaceChildren();
    const f = gelerntSuche.toLowerCase();
    const sicht = g.filter(x => (gelerntFilter === "alle" || gruppe(x) === gelerntFilter) && (!f || (x.titel + " " + (x.nachher || "")).toLowerCase().includes(f)));
    for (const x of sicht.slice(0, 300)) {
      const [kl, name] = ARTEN[x.art] || ["warte", x.art];
      const zurueck = el("button.btn.klein", { text: x.zurueck ? "Zurückgenommen" : "Zurücknehmen", disabled: !!x.zurueck });
      zurueck.onclick = async () => {
        try { await frag("/zuruecknehmen", { id: x.id }); melde("Zurückgenommen"); zeigeBereich("gelernt"); } catch (e) { melde(String(e), true); }
      };
      // a remembered sentence: may it stand in the core?
      let kern = null;
      if (x.sorte && !x.zurueck) {
        kern = el("select.eingabe.klein", { title: "Soll dieser Eintrag im Kern stehen, den die KI zu Sitzungsbeginn bekommt?" });
        for (const [w, text] of [[0, "Kern: automatisch"], [1, "Kern: immer"], [-1, "Kern: nie"]]) kern.append(el("option", { value: w, text, selected: (x.kern || 0) === w }));
        kern.onchange = () => frag("/merksatz", { pfad: x.pfad, kern: +kern.value }).then(() => melde("Gespeichert")).catch(e => melde(String(e), true));
      }
      t.append(el("tr" + (x.zurueck ? ".zurueck" : ""), {},
        el("td", {}, el("span.tag." + kl, { text: name })),
        el("td", {}, el("details", {}, el("summary", { text: x.titel }), el("pre", { text: x.nachher || "" })), x.herkunft ? el("span.her", { text: x.herkunft, title: x.herkunft }) : null),
        el("td", {}, x.sorte ? tag(SORTE_NAME[x.sorte] || x.sorte, "wer") : null, x.wie ? tag(x.wie === "woertlich" ? "wörtlich" : "gefolgert", x.wie === "woertlich" ? "ok" : "", x.wie === "woertlich" ? "Dein eigener Satz, unverändert übernommen." : "Von einem Modell aus dem Gespräch abgeleitet.") : null),
        el("td", {}, kern),
        el("td.leise", { text: datum(x.zeit) }),
        el("td", {}, zurueck)));
    }
    if (!sicht.length) t.append(el("tr", {}, el("td.leise", { text: "Nichts in dieser Auswahl." })));
  };
  const zahlVon = k => g.filter(x => gruppe(x) === k).length;
  const wahlen = [["alle", `Alle ${g.length}`], ...[["vorliebe", "Vorlieben"], ["korrektur", "Korrekturen"], ["entscheidung", "Entscheidungen"], ["fakt", "Fakten"], ["ablauf", "Abläufe"], ["erlebnis", "Erlebnisse"], ["aufgabe", "Aufgaben"], ["karte", "Karten"], ["sonst", "Sonstiges"]]
    .filter(([k]) => zahlVon(k)).map(([k, n]) => [k, `${n} ${zahlVon(k)}`])];
  if (!wahlen.some(w => w[0] === gelerntFilter)) gelerntFilter = "alle";
  const chips = el("div.chips.links");
  for (const [k, text] of wahlen) { const b = el("button.chip" + (k === gelerntFilter ? ".an" : ""), { text }); b.onclick = () => { gelerntFilter = k; $$(".chip", chips).forEach(c => c.classList.toggle("an", c === b)); zeichnen(); }; chips.append(b); }
  const feld = el("input", { placeholder: "In Gelerntem suchen", value: gelerntSuche });
  feld.oninput = () => { gelerntSuche = feld.value.trim(); zeichnen(); };
  const jetzt = el("button.btn.klein", {}, ico("play"), "Chats jetzt sichten");
  jetzt.title = "Sucht in deinen letzten Chats nach dauerhaften Wünschen und Korrekturen. Läuft sonst von selbst, wenn die KI ruht.";
  jetzt.onclick = async () => {
    jetzt.disabled = true; jetzt.lastChild.textContent = "Sichtet …";
    try { await frag("/helfer"); } catch (e) { melde(String(e), true); }
    setTimeout(() => zeigeBereich("gelernt"), 4000);
  };
  zeichnen();
  return [kopf("Gelernt", "Alles, was Neurogram oder deine KI selbst eingetragen haben. Zurücknehmen stellt den Stand davor wieder her.", jetzt),
    g.length ? el("div.zeile.breit", {}, chips, el("span.wachs"), el("label.suchfeld.schmal", {}, ico("search"), feld)) : null,
    g.length ? t : el("div.leer-hinweis", { text: "Noch nichts. Neurogram sichtet deine Chats von selbst, sobald die KI eine Weile ruht: dauerhafte Wünsche („ab jetzt immer …“) und Korrekturen übernimmt es wörtlich, ganz ohne KI. Mit „Chats jetzt sichten“ geht es sofort los." })];
}

// ============================ coding assistants ============================
async function werkzeugeSeite() {
  const r = await invoke("werkzeuge_stand").catch(() => ({ liste: [], schnipsel: "" }));
  const box = el("div.wzliste");
  const zeichnen = liste => {
    box.replaceChildren();
    // Claude Code: hooks, tools and the core, all behind one switch
    box.append(el("div.wz" + (E.claude ? ".an" : "") + (L.claude_da ? "" : ".fehlt"), {},
      el("div.wzk", {}, el("b", { text: "Claude Code" }), E.claude ? tag("Verbunden", "ok") : L.claude_da ? tag("Gefunden") : tag("Nicht gefunden")),
      el("span.wzt", { text: "Erinnerungen zu jeder Nachricht, Kern zu Sitzungsbeginn, Werkzeuge zum Nachschlagen und Merken." }),
      el("div.steuer", {}, schalter(E.claude, v => { speichern({ claude: v }); setTimeout(() => zeigeBereich("werkzeuge"), 600); }))));
    // what is on this machine first; the rest folds away so the page stays short
    const fehlt = liste.filter(w => !w.verbunden && !w.da);
    const mehr = el("details.wzmehr", { open: fehlt.length === liste.length }, el("summary", { text: `Weitere Werkzeuge (${fehlt.length}, hier nicht gefunden)` }));
    for (const w of [...liste].sort((a, b) => (b.verbunden - a.verbunden) || (b.da - a.da))) {
      const setzen = async (an, hooks, hinweis) => {
        try { zeichnen(await invoke("werkzeug_setzen", { id: w.id, an, hooks, hinweis })); melde(an ? `${w.name} verbunden. Einmal neu starten.` : `${w.name} getrennt`); }
        catch (x) { melde(String(x), true); zeichnen(liste); }
      };
      const extra = el("div.wzx");
      if (w.verbunden && w.hooks) extra.append(el("label.haken", { title: "Legt passende Erinnerungen von selbst vor jede Nachricht und den Kern an den Anfang jeder Sitzung. Dafür trägt Neurogram zwei Hooks ein." },
        el("input", { type: "checkbox", checked: w.hooks_an, onchange: x => setzen(true, x.target.checked, w.regeln_an) }), "Automatisch einblenden"));
      if (w.verbunden && w.regeln) extra.append(el("label.haken", { title: `Schreibt einen kurzen, markierten Absatz ans Ende von ${w.regeln}: wann das Werkzeug nachschlagen und merken soll. Dein eigener Text bleibt.` },
        el("input", { type: "checkbox", checked: w.regeln_an, onchange: x => setzen(true, w.hooks_an, x.target.checked) }), `Hinweis in ${w.regeln}`));
      (w.verbunden || w.da ? box : mehr).append(el("div.wz" + (w.verbunden ? ".an" : "") + (w.da ? "" : ".fehlt"), {},
        el("div.wzk", {}, el("b", { text: w.name }), w.verbunden ? tag("Verbunden", "ok") : w.da ? tag("Gefunden") : tag("Nicht gefunden")),
        el("span.wzt.ellipse", { text: w.verbunden || w.da ? w.datei : "Verbinden geht trotzdem; der Eintrag wartet dann auf das Programm.", title: w.datei }),
        extra,
        // a new connection starts with everything the assistant can take
        el("div.steuer", {}, schalter(w.verbunden, v => setzen(v, v && w.hooks, false)))));
    }
    if (fehlt.length) box.append(mehr);
  };
  zeichnen(r.liste);
  const kopie = el("button.btn.klein", {}, ico("kopie"), "Kopieren");
  kopie.onclick = () => navigator.clipboard.writeText(r.schnipsel).then(() => melde("Kopiert"));
  return [
    kopf("KI-Werkzeuge", "Welche Programme dein Gedächtnis nutzen. Alle teilen sich dasselbe Wissen."),
    box,
    zwischen("Ein anderes Werkzeug"),
    el("div.karte.wzandere", {}, el("div", {}, el("b", { text: "Jedes Werkzeug mit MCP" }),
      el("span.leise", { text: "Diesen Eintrag in die MCP-Einstellungen des Werkzeugs kopieren. Auf Linux und macOS geht dasselbe mit „ngr verbinden“." })),
      el("pre", { text: r.schnipsel }), kopie),
    zwischen("Was die Werkzeuge bekommen"),
    el("div.kompakt", {},
      opt("Kern zu Sitzungsbeginn", "Das Wichtigste über dich, einmal je Sitzung. Inhalt und Platz unter „Kern“.", feldSchalter("kern_an")),
      opt("Erinnerungen zu jeder Nachricht", "Wie viele Stellen, wie lang und ab welcher Sicherheit: unter „Finden“.",
        (() => { const b = el("button.btn.klein", {}, ico("search"), "Finden öffnen"); b.onclick = () => zeigeBereich("finden"); return b; })())),
  ];
}
