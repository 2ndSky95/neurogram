// Reader: read the memory like a notes app, search it like Claude does, see it as a graph.
// Read only: nothing here changes the database.
let liste = [], mitChats = false, aktuell = null, verlauf = [], netz = null, zu = new Set(JSON.parse(localStorage.zu || "[]"));
let sortierung = localStorage.reader_sort || "az";

const ARTEN = { neu: "Neu angelegt", geaendert: "Ergänzt", karte: "Karte neu", zurueck: "Zurückgenommen" };

async function laden() {
  liste = await invoke("dokumente", { chats: mitChats, datei: DATEI });
  farbenVerteilen(liste.filter(d => d.art !== "chat").map(d => bereichVon(d.pfad)));
  baum($("#suche").value);
  bereicheFuellen();
}

function gruppeVon(d) {
  return d.art === "chat" ? (d.pfad.startsWith("Claude-Code-Verlauf/") ? "Claude-Code-Chats" : "Chat-Archiv") : d.pfad.startsWith("neurogram/") ? "Neurogram · " + bereichVon(d.pfad) : bereichVon(d.pfad);
}
function eintrag(d, mitDatum) {
  const a = el("a" + (aktuell && aktuell.id === d.id ? ".an" : ""), { title: d.pfad, "data-id": d.id }, ico(d.art === "chat" ? "chat" : "file"), el("span.ellipse", { text: d.titel }),
    mitDatum ? el("em", { text: datum(d.geaendert) }) : null);
  a.onclick = () => oeffnen({ id: d.id });
  return a;
}
function baum(filter = "") {
  const b = $("#baum");
  b.replaceChildren();
  const f = filter.toLowerCase();
  const passend = liste.filter(d => !f || d.titel.toLowerCase().includes(f) || d.pfad.toLowerCase().includes(f));
  if (!passend.length) {
    if (f && liste.length) { baum(""); b.prepend(el("div.leer-hinweis", { text: "Kein Titel passt. Enter sucht im Inhalt." })); }
    else b.append(el("div.leer-hinweis", { text: "Noch nichts eingelesen." }));
    return;
  }
  if (sortierung === "neu") {
    // newest first, flat: what changed lately
    const e = el("div.eintraege.flach");
    for (const d of passend.filter(d => d.geaendert).sort((x, y) => y.geaendert.localeCompare(x.geaendert)).slice(0, 150)) e.append(eintrag(d, true));
    b.append(e);
    return;
  }
  const gruppen = new Map();
  for (const d of passend) {
    const g = gruppeVon(d);
    if (!gruppen.has(g)) gruppen.set(g, []);
    gruppen.get(g).push(d);
  }
  for (const [g, doks] of [...gruppen].sort((x, y) => x[0].localeCompare(y[0], "de"))) {
    const kopf = el("button", {}, el("i", { style: `background:${farbe(g.replace("Neurogram · ", ""))}` }), g, el("span", { text: doks.length }));
    const box = el("div.gruppe" + (zu.has(g) && !f ? ".zu" : ""), {}, kopf);
    kopf.onclick = () => { box.classList.toggle("zu"); box.classList.contains("zu") ? zu.add(g) : zu.delete(g); localStorage.zu = JSON.stringify([...zu]); };
    const e = el("div.eintraege");
    for (const d of doks.slice(0, 400)) e.append(eintrag(d));
    box.append(e);
    b.append(box);
  }
}

/** Opens a document. `ziel` (from a search hit): jump to that heading and mark the question words. */
async function oeffnen(was, merken = true, ziel = null) {
  let d;
  if (was.geteilt) {
    // a note of the team's server: fetched from there, it is not in this file
    try {
      const r = await invoke("dienst", { pfad: "/lesen", daten: { nr: was.nr, umfang: "notiz", max_zeichen: 200000 } });
      const text = (r.text || "").replace(/^[^\n]*\n/, "");
      d = { id: 0, titel: was.titel, pfad: was.geteilt + "/" + (was.pfad || was.titel).replace(/^neurogram\//, ""), inhalt: text, geaendert: was.stand, rueck: [], verlauf: [], geteilt: was.geteilt };
    } catch (x) { $("#suchzeit").textContent = "Der Server antwortet nicht: " + x; return; }
  } else
  try { d = await invoke("dokument", { ...was, datei: DATEI }); } catch { return; }
  if (merken && aktuell) verlauf.push({ id: aktuell.id });
  aktuell = d;
  modus("lesen");
  $$("#baum a").forEach(a => a.classList.toggle("an", +a.dataset.id === d.id));
  $("#pfad").textContent = d.pfad.replace(/\.md$/, "").replace(/^neurogram\//, "Neurogram/").split("/").join("  ›  ");
  const dok = $("#dok");
  dok.replaceChildren(mdRender(d.inhalt || "", t => oeffnen({ titel: t })));
  if (!/^#\s/.test(d.inhalt || "")) dok.prepend(el("h1", { text: d.titel }));
  dok.parentElement.scrollTop = 0; dok.scrollTop = 0;
  info(d);
  if (ziel) {
    if (ziel.woerter && ziel.woerter.length) markieren(dok, ziel.woerter);
    // the hit's heading; without one, the first marked word
    const kurz = (ziel.ueberschrift || "").split("›").pop().trim().toLowerCase();
    const h = (kurz && $$("h1,h2,h3,h4,h5,h6", dok).find(x => x.textContent.trim().toLowerCase() === kurz)) || $("mark", dok);
    if (h) zeigen(h);
  }
  if (netz) netz.waehlen(graphId(d));
}
function zeigen(stelle) {
  stelle.scrollIntoView({ block: "start" });
  const kopf = stelle.closest("h1,h2,h3,h4,h5,h6");
  if (kopf) { kopf.classList.remove("ziel"); void kopf.offsetWidth; kopf.classList.add("ziel"); }
}
/** Wraps the question words in <mark>, in text nodes only. */
function markieren(wurzel, woerter) {
  const re = new RegExp("(" + woerter.map(w => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|") + ")", "i");
  const geher = document.createTreeWalker(wurzel, NodeFilter.SHOW_TEXT);
  const knoten = [];
  while (geher.nextNode()) if (!geher.currentNode.parentElement.closest("pre,code,mark") && re.test(geher.currentNode.nodeValue)) knoten.push(geher.currentNode);
  for (const k of knoten.slice(0, 300)) {
    const teile = k.nodeValue.split(re);
    k.replaceWith(...teile.map((t, i) => i % 2 ? el("mark", { text: t }) : document.createTextNode(t)));
  }
}

function info(d) {
  const i = $("#info");
  i.hidden = false;
  i.replaceChildren();
  // outline: the document's headings, a click jumps there
  const koepfe = $$("h2,h3", $("#dok"));
  if (koepfe.length >= 3) {
    i.append(el("h4", { text: "Inhalt" }));
    const nav = el("div.gliederung");
    for (const h of koepfe.slice(0, 60)) { const a = el("a" + (h.tagName === "H3" ? ".tief" : ""), { text: h.textContent, title: h.textContent }); a.onclick = () => zeigen(h); nav.append(a); }
    i.append(nav);
  }
  const dl = el("dl");
  const zeile = (k, v) => v != null && v !== "" && dl.append(el("dt", { text: k }), el("dd", { text: v }));
  if (d.geteilt) zeile("Geteilt von", d.geteilt);
  zeile("Bereich", d.art === "chat" ? "Chat" : bereichVon(d.geteilt ? d.pfad.slice(d.geteilt.length + 1) : d.pfad));
  zeile("Stand", datum(d.geaendert));
  zeile("Eingelesen", datum(d.importiert));
  zeile("Abschnitte", zahl(d.abschnitte));
  zeile("Umfang", d.inhalt ? `${zahl(d.inhalt.length)} Zeichen · ≈ ${zahl(Math.round(d.inhalt.length / 4 / 10) * 10)} Token` : null);
  if (!d.geteilt) zeile("An Claude", d.genutzt ? `${d.genutzt}×` + (d.zuletzt ? `, zuletzt ${datum(d.zuletzt)}` : "") : "noch nie");
  if (d.pfad.startsWith("neurogram/")) zeile("Herkunft", "von Neurogram angelegt");
  i.append(el("h4", { text: "Eigenschaften" }), dl);
  if (d.geteilt) return;
  i.append(el("h4", { text: `Verlinkt von (${d.rueck.length})` }));
  if (!d.rueck.length) i.append(el("span.leise", { text: "Kein Dokument zeigt hierher." }));
  for (const r of d.rueck) { const a = el("a.link", { text: r.titel }); a.onclick = () => oeffnen({ id: r.id }); i.append(a); }
  if (d.verlauf.length) {
    i.append(el("h4", { text: "Verlauf" }));
    const ul = el("ul.verlauf");
    for (const v of d.verlauf) ul.append(el("li", {}, el("b", { text: ARTEN[v.art] || v.art }), v.herkunft ? el("span.leise", { text: v.herkunft }) : null, el("em", { text: datum(v.zeit) })));
    i.append(ul);
  }
}

// --- search: the same search Claude uses, with filters --------------------------------------
const F = Object.assign({ bereich: "", zeit: "", chats: false, art: "gruendlich", n: 8 }, JSON.parse(localStorage.reader_filter || "{}"));
let letzte = null;
function filterMerken() { localStorage.reader_filter = JSON.stringify(F); }
function bereicheFuellen() {
  const sel = $("#f-bereich");
  if (!sel) return;
  const namen = [...new Set(liste.filter(d => d.art !== "chat").map(d => d.pfad.split("/")[0]).filter((b, _, a) => b && !b.endsWith(".md")))].sort((a, b) => a.localeCompare(b, "de"));
  sel.replaceChildren(el("option", { value: "", text: "Alle Bereiche" }), ...namen.map(n => el("option", { value: n, text: n === "neurogram" ? "Neurogram (Gelerntes)" : n, selected: F.bereich === n })));
  if (!namen.includes(F.bereich)) F.bereich = "";
}
function filterBauen() {
  const f = $("#filter");
  if (DATEI) { f.append(el("span.leise.klein", { text: "Fremde Datei: Stichwortsuche ohne Modell." })); return; }
  const neu = () => { filterMerken(); if (letzte) suchen(letzte); };
  const sel = el("select.eingabe.klein", { id: "f-bereich", title: "Nur in diesem Ordner suchen" });
  sel.onchange = () => { F.bereich = sel.value; neu(); };
  const gruppe = (titel, s, tipp) => el("div.fg", { title: tipp }, el("span", { text: titel }), s);
  f.append(
    gruppe("Wo", sel),
    gruppe("Quelle", segment([[false, "Notizen"], [true, "mit Chats"]], F.chats, v => { F.chats = v; neu(); })),
    gruppe("Geändert", segment([["", "egal"], [7, "Woche"], [31, "Monat"], [365, "Jahr"]], F.zeit, v => { F.zeit = v; neu(); }), "Nur Notizen, die in diesem Zeitraum geändert wurden"),
    gruppe("Art", segment([["gruendlich", "Gründlich"], ["schnell", "Schnell"], ["wort", "Wortlaut"]], F.art, v => { F.art = v; neu(); }),
      "Gründlich: mit Nachsortierer, zeigt die Sicherheit. Schnell: ohne Nachsortierer. Wortlaut: nur die genauen Wörter."),
    gruppe("Treffer", segment([[8, "8"], [20, "20"]], F.n, v => { F.n = v; neu(); })));
}
function anfrage(frage, ab) {
  const d = { frage, n: F.n, chats: F.chats, max_zeichen: 500, ab };
  if (F.bereich) d.ordner = F.bereich;
  if (F.zeit) d.seit = new Date(Date.now() - F.zeit * 864e5).toISOString().slice(0, 10);
  if (F.art === "schnell") d.schnell = true;
  if (F.art === "wort") { d.fein = { bedeutung: 0 }; d.schnell = true; }
  return d;
}
async function suchen(frage, ab = 0) {
  modus("suche");
  letzte = frage;
  $("#frage").value = frage;
  $("#suchtext").textContent = "Sucht …";
  $("#suchzeit").textContent = "";
  $("#mehr").hidden = true;
  if (!ab) $("#treffer").replaceChildren();
  let r;
  try { r = DATEI ? await invoke("datei_suche", { datei: DATEI, frage }) : await invoke("dienst", { pfad: "/suche", daten: anfrage(frage, ab) }); }
  catch (e) { $("#suchtext").textContent = "Der Hintergrund-Dienst antwortet nicht. In den Einstellungen starten."; return; }
  const tr = r.treffer || [];
  const alle = $$("#treffer .tr").length + tr.length;
  const zeichen = tr.slice(0, 3).reduce((s, t) => s + t.text.length + t.titel.length + 20, 0);
  const s = $("#suchtext");
  s.replaceChildren(!alle ? "Nichts gefunden. Weniger Filter oder andere Wörter versuchen." : DATEI ? `${alle} Stellen (Stichwortsuche in dieser Datei)`
    : el("span", {}, el("b", { text: `${alle} Stellen` }), ab ? "" : ` · die ersten 3 kosten Claude ≈ ${Math.round(zeichen / 4)} Token`));
  $("#suchzeit").textContent = `${zahl(r.ms)} ms`;
  $("#mehr").hidden = !(r.weitere > 0) || !!DATEI;
  const woerter = frage.toLowerCase().split(/\s+/).map(w => w.replace(/[^\p{L}\p{N}-]/gu, "")).filter(w => w.length > 3);
  for (const t of tr) {
    const p = el("p");
    // Plain text for the snippet: no link brackets, callout markers or emphasis.
    let rest = t.text.replace(/\[\[([^\]|]+\|)?([^\]]+)\]\]/g, "$2").replace(/\[!\w+\][-+]?/g, "").replace(/(\*\*|__|==|`)/g, "").replace(/^#+\s*/gm, "").replace(/\s+/g, " ").trim();
    // Highlight question words.
    const re = woerter.length ? new RegExp("(" + woerter.map(w => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|") + ")", "i") : null;
    // split() with a capture group: odd parts are the matches.
    if (re) rest.split(re).forEach((teil, k) => p.append(k % 2 ? el("mark", { text: teil }) : teil));
    else p.textContent = rest;
    const chat = t.art === "chat", bereich = chat ? "Chat" : bereichVon(t.pfad || "");
    const proz = t.sicher > 0 ? Math.round(t.sicher * 100) : null;
    const box = el("div.tr", { tabindex: 0 },
      el("div.tk", {}, ico(chat ? "chat" : "file"), el("b", { text: t.titel }), t.ueberschrift ? el("span.leise.ellipse", { text: "› " + t.ueberschrift }) : null,
        el("span.wachs"),
        t.geteilt ? el("span.marke-b.geteilt", { title: "Aus dem geteilten Wissen auf dem Team-Server" }, ico("team"), t.geteilt) : null,
        el("span.marke-b", { style: `--f:${chat ? "var(--faint)" : farbe(bereich)}` }, el("i"), bereich),
        t.stand ? el("span.leise", { text: datum(t.stand) }) : null,
        proz != null ? el("span.proz", { title: "So sicher ist der Nachsortierer, dass diese Stelle zur Frage passt." }, el("i.sicher", { style: `--w:${proz}%` }), `${proz} %`) : null),
      p);
    const auf = () => oeffnen(t.geteilt ? { geteilt: t.geteilt, nr: t.id, titel: t.titel, pfad: t.pfad, stand: t.stand } : t.pfad ? { pfad: t.pfad } : { titel: t.titel }, true, { ueberschrift: t.ueberschrift, woerter });
    box.onclick = auf;
    box.onkeydown = e => { if (e.key === "Enter") auf(); if (e.key === "ArrowDown" && box.nextElementSibling) { e.preventDefault(); box.nextElementSibling.focus(); } if (e.key === "ArrowUp") { e.preventDefault(); (box.previousElementSibling || $("#frage")).focus(); } };
    $("#treffer").append(box);
  }
}

let graphKnoten = [];
function graphId(d) { const k = graphKnoten.find(k => k.quelle === d.id); return k ? k.id : null; }

async function modus(m) {
  $$("#modus button").forEach(b => b.classList.toggle("an", b.dataset.m === m));
  $$(".ansicht").forEach(a => a.classList.toggle("an", a.id === "v-" + m));
  if (m === "grafik" && !netz) {
    const daten = netzDaten(await invoke("grafik_daten", { datei: DATEI }));
    graphKnoten = daten.knoten;
    netz = netzZeichnen($("#netz"), daten, { beiKlick: k => oeffnen({ id: k.quelle }) });
    if (aktuell) netz.waehlen(graphId(aktuell));
  }
}

$$("#modus button").forEach(b => b.onclick = () => { modus(b.dataset.m); if (b.dataset.m === "suche") $("#frage").focus(); });
$$("#art button").forEach(b => b.onclick = () => {
  $$("#art button").forEach(x => x.classList.toggle("an", x === b));
  mitChats = b.dataset.a === "1";
  laden();
});
$$("#sort button").forEach(b => {
  b.classList.toggle("an", b.dataset.s === sortierung);
  b.onclick = () => { sortierung = localStorage.reader_sort = b.dataset.s; $$("#sort button").forEach(x => x.classList.toggle("an", x === b)); baum($("#suche").value); };
});
$("#suche").oninput = e => baum(e.target.value);
$("#suche").onkeydown = e => { if (e.key === "Enter" && e.target.value.trim()) suchen(e.target.value.trim()); };
$("#frage").onkeydown = e => {
  if (e.key === "Enter" && e.target.value.trim()) suchen(e.target.value.trim());
  if (e.key === "ArrowDown" && $("#treffer .tr")) { e.preventDefault(); $("#treffer .tr").focus(); }
};
$("#los").onclick = () => { const f = $("#frage").value.trim(); if (f) suchen(f); };
$("#mehr").onclick = () => suchen(letzte, $$("#treffer .tr").length);
$("#zurueck").onclick = () => { const v = verlauf.pop(); if (v) oeffnen(v, false); };
// reading size: three steps, remembered
const GROESSEN = ["14px", "15.5px", "17px"];
let gross = +(localStorage.reader_gross || 0);
const groesseSetzen = () => $("#dok").style.fontSize = GROESSEN[gross];
$("#schrift").onclick = () => { gross = (gross + 1) % GROESSEN.length; localStorage.reader_gross = gross; groesseSetzen(); };
groesseSetzen();
addEventListener("keydown", e => {
  if (e.key === "f" && e.ctrlKey) { e.preventDefault(); $("#suche").focus(); $("#suche").select(); }
  if (e.key === "k" && e.ctrlKey) { e.preventDefault(); modus("suche"); $("#frage").focus(); $("#frage").select(); }
  if (e.key === "Backspace" && e.altKey) $("#zurueck").click();
});
// Opened from the graph window: which document to show.
hoeren("oeffnen", id => oeffnen({ id }));

filterBauen();
laden().then(() => {
  const w = localStorage.reader_oeffnen;
  if (w) { localStorage.removeItem("reader_oeffnen"); oeffnen({ id: +w }); }
  else {
    const start = liste.find(d => /^(start|index|readme|übersicht)$/i.test(d.titel)) || liste.find(d => d.pfad.startsWith("neurogram/Übersicht/"));
    if (start) oeffnen({ id: start.id }, false);
  }
});
