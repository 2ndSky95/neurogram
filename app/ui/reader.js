// Reader: read the memory like a notes app (folder tree, tabs, links both ways), search it the
// way the assistant does, see it as a graph. Read only: nothing here changes the knowledge file.
const app = $("#app");
let liste = [], nachId = new Map();
const merk = (k, v) => v === undefined ? localStorage["reader_" + k] : (localStorage["reader_" + k] = v);
let mitChats = merk("chats") === "1";
let sortierung = merk("sort") || "az";
const offen = new Set(JSON.parse(merk("offen") || "[]"));
let ansicht = "lesen";

// --- widths: drag the handle between the panels -------------------------------------------------
const BREITEN = { links: [270, 170, 560], rechts: [260, 180, 520] };
for (const [k, [std]] of Object.entries(BREITEN)) app.style.setProperty("--" + k, (+merk("b_" + k) || std) + "px");
$$(".griff").forEach(g => {
  const k = g.dataset.g, [std, min, max] = BREITEN[k];
  g.onpointerdown = e => {
    e.preventDefault();
    g.setPointerCapture(e.pointerId);
    g.classList.add("zieht"); document.body.classList.add("zieht");
    const start = e.clientX, vorher = parseFloat(getComputedStyle(app).getPropertyValue("--" + k));
    g.onpointermove = m => {
      const b = Math.round(Math.min(max, Math.max(min, vorher + (m.clientX - start) * (k === "links" ? 1 : -1))));
      app.style.setProperty("--" + k, b + "px");
      merk("b_" + k, b);
    };
    g.onpointerup = () => { g.onpointermove = g.onpointerup = null; g.classList.remove("zieht"); document.body.classList.remove("zieht"); eng(); };
  };
  g.ondblclick = () => { app.style.setProperty("--" + k, std + "px"); merk("b_" + k, std); };
});
function leiste(seite, an) {
  if (an === undefined) an = app.classList.contains("ohne-" + seite);
  app.classList.toggle("ohne-" + seite, !an);
  merk("zeige_" + seite, an ? "1" : "0");
  $(seite === "links" ? "#b-dateien" : "#b-rechts").classList.toggle("an", an);
  if (seite === "links") eng();
}
/** A narrow window: the right panel no longer takes its width from the note. It closes, and when
 *  opened it lies over the note. Wide again: it comes back as the user left it. */
function eng(neu) {
  const links = app.classList.contains("ohne-links") ? 0 : document.querySelector(".links").getBoundingClientRect().width;
  const jetzt = innerWidth - 42 - links - parseFloat(getComputedStyle(app).getPropertyValue("--rechts")) < 400;
  if (!neu && jetzt === app.classList.contains("eng")) return;
  app.classList.toggle("eng", jetzt);
  if (jetzt) { app.classList.add("ohne-rechts"); $("#b-rechts").classList.remove("an"); }
  else leiste("rechts", merk("zeige_rechts") !== "0");
}
leiste("links", merk("zeige_links") !== "0");
leiste("rechts", merk("zeige_rechts") !== "0");
addEventListener("resize", () => eng());
eng(true);
// lying over the note it closes with a click on the note or Esc, without changing what the wide window shows
const engZu = e => {
  if (!app.classList.contains("eng") || app.classList.contains("ohne-rechts") || (e && e.target.closest && e.target.closest("#b-rechts"))) return false;
  app.classList.add("ohne-rechts"); $("#b-rechts").classList.remove("an"); return true;
};
document.querySelector("main").addEventListener("pointerdown", engZu);
addEventListener("keydown", e => { if (e.key === "Escape" && engZu()) e.stopPropagation(); }, true);

// --- file tree ----------------------------------------------------------------------------------
/** Saved conversations, by the folder the service files them under (kern/src/einlesen.rs). */
const VERLAEUFE = { "Claude-Code-Verlauf/": ["Claude Code", T("Claude-Code-Gespräche")], "Codex-Verlauf/": ["Codex", T("{0}-Gespräche", "Codex")] };
const verlauf = pfad => VERLAEUFE[pfad.slice(0, pfad.indexOf("/") + 1)];
/** Folders of a document as shown in the tree; saved conversations are filed by month. */
function wegVon(d) {
  if (verlauf(d.pfad)) return [verlauf(d.pfad)[1], (d.geaendert || "").slice(0, 7) || T("ohne Datum")];
  const t = d.pfad.split("/").slice(0, -1);
  if (t[0] === "neurogram") t[0] = "Neurogram";
  return t;
}
function nameVon(d) {
  if (verlauf(d.pfad)) return d.titel.replace(/^\d{4}-\d{2}-\d{2}\s+/, "") || d.titel;
  return d.pfad.split("/").pop().replace(/\.md$/i, "") || d.titel;
}
function baumDaten() {
  const neu = (name, pfad) => ({ name, pfad, ordner: new Map(), dateien: [], zahl: 0 });
  const wurzel = neu("", "");
  for (const d of liste) {
    let k = wurzel;
    for (const t of wegVon(d)) {
      if (!k.ordner.has(t)) k.ordner.set(t, neu(t, k.pfad + t + "/"));
      k = k.ordner.get(t);
      k.zahl++;
    }
    k.dateien.push(d);
  }
  return wurzel;
}
const MONAT = /^\d{4}-\d{2}$/;
function ordnerName(n) {
  if (!MONAT.test(n)) return n;
  const [j, m] = n.split("-");
  return new Date(+j, +m - 1, 1).toLocaleDateString(SPRACHE, { month: "long", year: "numeric" });
}
function sortiert(dateien) {
  const d = [...dateien];
  if (sortierung === "az") d.sort((a, b) => nameVon(a).localeCompare(nameVon(b), "de", { numeric: true }));
  else if (sortierung === "za") d.sort((a, b) => nameVon(b).localeCompare(nameVon(a), "de", { numeric: true }));
  else if (sortierung === "neu") d.sort((a, b) => (b.geaendert || "").localeCompare(a.geaendert || ""));
  else if (sortierung === "alt") d.sort((a, b) => (a.geaendert || "9").localeCompare(b.geaendert || "9"));
  else d.sort((a, b) => (b.genutzt || 0) - (a.genutzt || 0) || nameVon(a).localeCompare(nameVon(b), "de"));
  return d;
}
/** An area's colour as the style of an element (chats stay grey). */
const farbStil = pfad => verlauf(pfad) ? "" : "--f:" + farbe(bereichVon(pfad));
function dateiEl(d, flach) {
  const chat = d.art !== "wissen";
  const zusatz = sortierung === "neu" || sortierung === "alt" || flach ? datum(d.geaendert) : sortierung === "oft" && d.genutzt ? d.genutzt + "×" : "";
  const a = el("div.kn.datei.farbig" + (chat ? ".chat" : "") + (aktiverTab() && aktiverTab().id === d.id ? ".an" : ""), { title: verlauf(d.pfad) ? d.titel : d.pfad, "data-id": d.id, style: chat ? "" : farbStil(d.pfad) },
    chat ? ico("chat", "art") : el("i.fp"), el("span", { text: nameVon(d) }), zusatz ? el("em", { text: zusatz }) : null);
  a.onclick = e => oeffnen({ id: d.id }, { neuerTab: e.ctrlKey || e.metaKey });
  a.onauxclick = e => { if (e.button === 1) { e.preventDefault(); oeffnen({ id: d.id }, { neuerTab: true, imHintergrund: true }); } };
  return a;
}
/** Fills a folder only when it is opened: thousands of chats cost nothing until then. */
function ordnerFuellen(k, ziel) {
  const ord = [...k.ordner.values()].sort((a, b) => MONAT.test(a.name) && MONAT.test(b.name) ? b.name.localeCompare(a.name) : a.name.localeCompare(b.name, "de", { numeric: true }));
  for (const o of ord) ziel.append(ordnerEl(o));
  const dat = sortiert(k.dateien);
  let gezeigt = 0;
  const weiter = () => {
    for (const d of dat.slice(gezeigt, gezeigt + 250)) ziel.append(dateiEl(d));
    gezeigt = Math.min(dat.length, gezeigt + 250);
    if (gezeigt < dat.length) {
      const m = el("div.kn.mehr", { text: T("{0} weitere zeigen", zahl(dat.length - gezeigt)) });
      m.onclick = () => { m.remove(); weiter(); };
      ziel.append(m);
    }
  };
  weiter();
}
function ordnerEl(k) {
  const auf = offen.has(k.pfad);
  const kinder = el("div.kinder");
  const kopf = el("div.kn", { title: k.pfad.slice(0, -1) }, ico("chev", "chev"), ico("folder", "art fo"), el("span", { text: ordnerName(k.name) }), el("em", { text: zahl(k.zahl) }));
  const box = el("div.ordner.farbig" + (auf ? ".auf" : ""), { style: farbStil(k.pfad) }, kopf, kinder);
  const fuellen = () => { if (!kinder.dataset.voll) { kinder.dataset.voll = 1; ordnerFuellen(k, kinder); } };
  kopf.onclick = () => {
    const an = box.classList.toggle("auf");
    an ? offen.add(k.pfad) : offen.delete(k.pfad);
    merk("offen", JSON.stringify([...offen]));
    if (an) fuellen();
  };
  if (auf) fuellen();
  return box;
}
function baum() {
  const b = $("#baum"), f = $("#filter").value.trim().toLowerCase();
  b.replaceChildren();
  $("#lkopf-text").textContent = liste.length ? T("Dateien · {0}", zahl(liste.length)) : T("Dateien");
  if (!liste.length) return b.append(el("div.leer-hinweis", { text: T("Noch nichts eingelesen.") }));
  if (f) {
    // typing filters by title and path: a flat list, best matches first
    const worte = f.split(/\s+/);
    const passend = liste.filter(d => { const t = (d.titel + " " + d.pfad).toLowerCase(); return worte.every(w => t.includes(w)); })
      .sort((a, c) => (nameVon(a).toLowerCase().startsWith(worte[0]) ? 0 : 1) - (nameVon(c).toLowerCase().startsWith(worte[0]) ? 0 : 1) || (a.art !== "wissen") - (c.art !== "wissen") || nameVon(a).localeCompare(nameVon(c), "de"));
    if (!passend.length) return b.append(el("div.leer-hinweis", { text: T("Kein Titel passt. Enter sucht im Inhalt.") }));
    for (const d of passend.slice(0, 300)) b.append(dateiEl(d, true));
    if (passend.length > 300) b.append(el("div.leer-hinweis", { text: T("{0} weitere. Mehr tippen, um einzugrenzen.", zahl(passend.length - 300)) }));
    return;
  }
  ordnerFuellen(baumDaten(), b);
}
/** Marks the open document in the tree and opens the folders above it. */
function imBaumZeigen(d) {
  let p = "", neu = false;
  for (const t of wegVon(d)) { p += t + "/"; if (!offen.has(p)) { offen.add(p); neu = true; } }
  if (neu) { merk("offen", JSON.stringify([...offen])); if (!$("#filter").value) baum(); }
  $$("#baum .kn.datei").forEach(a => a.classList.toggle("an", +a.dataset.id === d.id));
  const a = $("#baum .kn.datei.an");
  if (a) a.scrollIntoView({ block: "nearest" });
}
async function laden() {
  try { liste = await invoke("dokumente", { chats: mitChats, datei: DATEI }); }
  catch (e) { liste = []; $("#baum").replaceChildren(el("div.leer-hinweis", { text: T("Die Wissensdatei lässt sich nicht lesen:") + " " + e })); return; }
  nachId = new Map(liste.map(d => [d.id, d]));
  farbenVerteilen(liste.filter(d => d.art === "wissen").map(d => bereichVon(d.pfad)));
  baum();
  bereicheFuellen();
}

// small menus ---------------------------------------------------------------------------------
function menue(anker, punkte) {
  $(".kmenue")?.remove();
  const m = el("div.kmenue");
  for (const [text, an, wenn] of punkte) { const b = el("button" + (an ? ".an" : ""), {}, el("i"), text); b.onclick = () => { m.remove(); wenn(); }; m.append(b); }
  document.body.append(m);
  const r = anker.getBoundingClientRect(), g = m.getBoundingClientRect();
  m.style.left = Math.max(6, Math.min(r.left, innerWidth - g.width - 6)) + "px";
  m.style.top = Math.min(r.bottom + 4, innerHeight - g.height - 6) + "px";
  setTimeout(() => addEventListener("mousedown", function zu(e) { if (!m.contains(e.target)) { m.remove(); removeEventListener("mousedown", zu); } }));
}
$("#k-sort").onclick = e => menue(e.currentTarget, [[T("Name (A bis Z)"), "az"], [T("Name (Z bis A)"), "za"], [T("Geändert (neu zuerst)"), "neu"], [T("Geändert (alt zuerst)"), "alt"], [T("Oft an die KI gegeben"), "oft"]]
  .map(([t, w]) => [t, sortierung === w, () => { sortierung = w; merk("sort", w); baum(); }]));
$("#k-zu").onclick = () => { offen.clear(); merk("offen", "[]"); baum(); };
function chatsSetzen(an) {
  mitChats = an; merk("chats", an ? "1" : "0");
  $("#k-chats").classList.toggle("an", an);
  $("#k-chats").title = an ? T("Chats im Baum ausblenden") : T("Chats im Baum zeigen");
  return laden();
}
$("#k-chats").onclick = () => chatsSetzen(!mitChats);
$("#k-chats").classList.toggle("an", mitChats);
$("#filter").oninput = () => baum();
$("#filter").onkeydown = e => {
  if (e.key === "Enter" && e.target.value.trim()) suchen(e.target.value.trim());
  if (e.key === "Escape") { e.target.value = ""; baum(); }
};

// --- tabs ---------------------------------------------------------------------------------------
let tabs = [], aktiv = 0, tabZaehler = 0;
const aktiverTab = () => tabs[aktiv];
function tabsMerken() { merk("tabs", JSON.stringify({ ids: tabs.map(t => t.id).filter(Boolean), aktiv })); }
function tabsZeichnen() {
  const leisteEl = $("#tabs");
  leisteEl.replaceChildren();
  tabs.forEach((t, i) => {
    const x = el("button.x", { title: T("Tab schließen (Strg+W)") }, ico("x"));
    x.onclick = e => { e.stopPropagation(); tabZu(i); };
    const b = el("div.reiter.farbig" + (i === aktiv && ansicht === "lesen" ? ".an" : ""), { title: t.dok ? t.dok.pfad : "", style: t.dok && !t.dok.geteilt ? farbStil(t.dok.pfad) : "" }, t.dok ? el("i.fp") : null, el("span", { text: t.titel }), x);
    b.onclick = () => tabWaehlen(i);
    b.onauxclick = e => { if (e.button === 1) tabZu(i); };
    leisteEl.append(b);
  });
  const plus = el("button.kb.tabplus", { title: T("Neuer Tab (Strg+T)") }, ico("plus"));
  plus.onclick = () => { tabNeu(); schnellwahl(); };
  leisteEl.append(plus);
}
function tabNeu() {
  tabs.push({ nr: ++tabZaehler, id: null, titel: T("Neuer Tab"), dok: null, zurueck: [], vor: [], oben: 0 });
  aktiv = tabs.length - 1;
  zeigeTab();
  return aktiverTab();
}
function tabZu(i) {
  tabs.splice(i, 1);
  if (!tabs.length) tabNeu();
  aktiv = Math.min(i <= aktiv ? Math.max(0, aktiv - (i < aktiv ? 1 : 0)) : aktiv, tabs.length - 1);
  zeigeTab();
}
function tabWaehlen(i) {
  if (aktiverTab()) aktiverTab().oben = $("#v-lesen").scrollTop;
  aktiv = i;
  zeigeTab();
}
/** Shows the active tab's document (or the empty page) in the reading view. */
function zeigeTab(ziel) {
  const t = aktiverTab();
  modus("lesen");
  tabsZeichnen(); tabsMerken();
  $("#zurueck").disabled = !t.zurueck.length;
  $("#vor").disabled = !t.vor.length;
  const dok = $("#dok");
  if (!t.dok) {
    dok.replaceChildren(el("div.leer-gross", { style: "min-height:50vh" }, ico("book"), T("Links eine Notiz wählen"), el("span", {}, el("kbd", { text: T("Strg+O") }), " " + T("öffnet schnell nach Titel ·") + " ", el("kbd", { text: T("Strg+K") }), " " + T("sucht im Inhalt"))));
    $("#pfad").textContent = ""; info(null); fuss(null);
    $$("#baum .kn.datei.an").forEach(a => a.classList.remove("an"));
    return;
  }
  const d = t.dok;
  const teile = d.pfad.replace(/\.md$/i, "").replace(/^neurogram\//, "Neurogram/").split("/");
  $("#pfad").replaceChildren(...teile.flatMap((x, i) => i === teile.length - 1 ? [el("b", { text: verlauf(d.pfad) ? d.titel : x })] : [i ? x : el("span.farbig", { text: x, style: d.geteilt ? "" : farbStil(d.pfad) }), "  ›  "]));
  dok.replaceChildren(mdRender(d.inhalt || "", (titel, e) => oeffnen({ titel }, { neuerTab: e && (e.ctrlKey || e.metaKey) })));
  // a link carries the colour of the area it leads to; one without a target is marked as such
  const nachTitel = new Map(liste.filter(x => x.art === "wissen").map(x => [nameVon(x).toLowerCase(), x]));
  for (const a of $$("a.link:not(.fehlt)", dok)) {
    if (/^[a-z][a-z0-9+.-]*:/i.test(a.title)) continue;
    const q = nachTitel.get(a.title.split("/").pop().toLowerCase());
    if (q) { a.classList.add("farbig"); a.style.setProperty("--f", farbe(bereichVon(q.pfad))); } else if (!d.geteilt) a.classList.add("leer");
  }
  if (!/^#\s/.test(d.inhalt || "")) dok.prepend(el("h1", { text: d.titel }));
  $("#v-lesen").scrollTop = ziel ? 0 : t.oben || 0;
  info(d); fuss(d);
  if (ziel) {
    if (ziel.woerter && ziel.woerter.length) markieren(dok, ziel.woerter);
    // the hit's heading; without one, the first marked word
    const kurz = (ziel.ueberschrift || "").split("›").pop().trim().toLowerCase();
    const h = (kurz && $$("h1,h2,h3,h4,h5,h6", dok).find(x => x.textContent.trim().toLowerCase() === kurz)) || $("mark", dok);
    if (h) zeigen(h);
  }
  if (!d.geteilt) imBaumZeigen(d);
}
/** Opens a document. `ziel` (from a search hit): jump to that heading and mark the question words. */
async function oeffnen(was, opt = {}) {
  let d;
  if (was.geteilt) {
    // a note from the server: fetched from there, it is not in this file
    try {
      const r = await invoke("dienst", { pfad: "/lesen", daten: { nr: was.nr, umfang: "notiz", max_zeichen: 200000 } });
      const text = (r.text || "").replace(/^[^\n]*\n/, "");
      d = { id: 0, titel: was.titel, pfad: was.geteilt + "/" + (was.pfad || was.titel).replace(/^neurogram\//, ""), inhalt: text, geaendert: was.stand, rueck: [], verlauf: [], geteilt: was.geteilt };
    } catch (x) { $("#suchzeit").textContent = T("Der Server antwortet nicht:") + " " + x; return; }
  } else {
    try { d = await invoke("dokument", { ...was, datei: DATEI }); } catch { return opt.still ? null : melden(was.titel ? T("„{0}“ gibt es im Gedächtnis nicht.", was.titel) : T("Diese Notiz gibt es nicht mehr.")); }
  }
  // a chat that is not in the tree yet: show chats, so the open document can be found there
  if (d.art && d.art !== "wissen" && !mitChats && !DATEI) await chatsSetzen(true);
  const vorher = aktiv;
  let t = aktiverTab();
  if (opt.neuerTab || !t) { if (t) t.oben = $("#v-lesen").scrollTop; t = tabNeu(); }
  else if (t.dok && opt.merken !== false && t.dok.id !== d.id) { t.zurueck.push({ id: t.dok.id, oben: $("#v-lesen").scrollTop }); t.vor = []; }
  t.id = d.id || null; t.dok = d; t.titel = verlauf(d.pfad) ? d.titel.replace(/^\d{4}-\d{2}-\d{2}\s+/, "") : d.titel; t.oben = opt.oben || 0;
  if (opt.imHintergrund) { aktiv = vorher; tabsZeichnen(); tabsMerken(); return d; }
  zeigeTab(opt.ziel || (opt.oben ? null : { }));
  return d;
}
async function schritt(von, nach) {
  const t = aktiverTab(), z = t[von].pop();
  if (!z) return;
  if (t.dok) t[nach].push({ id: t.dok.id, oben: $("#v-lesen").scrollTop });
  await oeffnen({ id: z.id }, { merken: false, oben: z.oben || 1 });
}
$("#zurueck").onclick = () => schritt("zurueck", "vor");
$("#vor").onclick = () => schritt("vor", "zurueck");
let meldeUhr;
function melden(text) {
  const f = $("#f-links");
  f.textContent = text; f.style.color = "var(--amb)";
  clearTimeout(meldeUhr);
  meldeUhr = setTimeout(() => { f.style.color = ""; fuss(aktiverTab() && aktiverTab().dok); }, 3500);
}
function zeigen(stelle) {
  stelle.scrollIntoView({ block: "start" });
  $("#v-lesen").scrollTop -= 14;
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

// --- right panel: this note ---------------------------------------------------------------------
const ARTEN = { neu: T("Neu angelegt"), geaendert: T("Ergänzt"), karte: T("Karte neu"), zurueck: T("Zurückgenommen"), geloescht: T("Gelöscht") };
let nahNetz = null;
/** Titles this note links to, in the order they appear. */
function ausgehend(text) {
  const aus = [], da = new Set();
  for (const m of (text || "").matchAll(/\[\[([^\]|#]+)(?:#[^\]|]*)?(?:\|[^\]]*)?\]\]/g)) {
    const t = m[1].trim().split("/").pop();
    if (t && !da.has(t.toLowerCase())) { da.add(t.toLowerCase()); aus.push(t); }
  }
  return aus;
}
function info(d) {
  const i = $("#info");
  if (nahNetz) { nahNetz.ende(); nahNetz = null; }
  i.replaceChildren();
  if (!d) return i.append(el("span.leise", { style: "padding-top:8px", text: T("Keine Notiz geöffnet.") }));
  const titelZuDok = new Map(liste.filter(x => x.art === "wissen").map(x => [nameVon(x).toLowerCase(), x]));
  const hin = d.geteilt ? [] : ausgehend(d.inhalt);
  // the neighbourhood as a small graph: what links here, what this links to
  if (!d.geteilt && (d.rueck.length || hin.length)) {
    const knoten = [{ id: "m", name: d.titel, bereich: bereichVon(d.pfad), quelle: d.id, genutzt: 6 }], kanten = [];
    const dabei = new Set([d.id]);
    for (const r of d.rueck.slice(0, 24)) if (!dabei.has(r.id)) { dabei.add(r.id); const q = nachId.get(r.id); knoten.push({ id: "q" + r.id, name: r.titel, bereich: q ? bereichVon(q.pfad) : "", quelle: r.id }); kanten.push(["q" + r.id, "m"]); }
    for (const t of hin.slice(0, 24)) { const q = titelZuDok.get(t.toLowerCase()); if (q && !dabei.has(q.id)) { dabei.add(q.id); knoten.push({ id: "q" + q.id, name: nameVon(q), bereich: bereichVon(q.pfad), quelle: q.id }); kanten.push(["m", "q" + q.id]); } }
    if (knoten.length > 1) {
      const cv = el("canvas", { id: "nahnetz" });
      i.append(el("h4", {}, T("Umfeld"), el("span", { text: T("{0} Nachbarn", knoten.length - 1) })), cv);
      requestAnimationFrame(() => { if (cv.isConnected) nahNetz = netzZeichnen(cv, { knoten, kanten }, { gewaehlt: "m", klein: true, beiKlick: k => k.quelle !== d.id && oeffnen({ id: k.quelle }) }); });
    }
  }
  const koepfe = $$("h2,h3,h4", $("#dok"));
  if (koepfe.length >= 2) {
    i.append(el("h4", {}, T("Gliederung"), el("span", { text: koepfe.length })));
    const nav = el("div.gliederung");
    for (const h of koepfe.slice(0, 120)) { const a = el("a.t" + h.tagName[1], { text: h.textContent, title: h.textContent }); a.onclick = () => zeigen(h); nav.append(a); }
    i.append(nav);
  }
  if (!d.geteilt) {
    i.append(el("h4", {}, T("Verlinkt von"), el("span", { text: d.rueck.length })));
    if (!d.rueck.length) i.append(el("span.leise", { text: T("Keine Notiz zeigt hierher.") }));
    for (const r of d.rueck) { const q = nachId.get(r.id); const a = el("a.link.farbig", { text: r.titel, title: r.titel, style: q ? farbStil(q.pfad) : "" }); a.onclick = e => oeffnen({ id: r.id }, { neuerTab: e.ctrlKey }); i.append(a); }
    if (hin.length) {
      i.append(el("h4", {}, T("Verlinkt nach"), el("span", { text: hin.length })));
      for (const t of hin.slice(0, 80)) {
        const q = titelZuDok.get(t.toLowerCase());
        const a = el("a.link.farbig" + (q ? "" : ".tot"), { text: t, title: q ? q.pfad : T("Diese Notiz gibt es nicht im Gedächtnis"), style: q ? farbStil(q.pfad) : "" });
        if (q) a.onclick = e => oeffnen({ id: q.id }, { neuerTab: e.ctrlKey });
        i.append(a);
      }
    }
  }
  const dl = el("dl");
  const zeile = (k, v) => v != null && v !== "" && dl.append(el("dt", { text: k }), el("dd", { text: v, title: v }));
  if (d.geteilt) zeile(T("Geteilt von"), d.geteilt);
  zeile(T("Bereich"), d.art && d.art !== "wissen" ? T("Chat") : bereichVon(d.geteilt ? d.pfad.slice(d.geteilt.length + 1) : d.pfad));
  if (!d.geteilt && !(d.art && d.art !== "wissen") && dl.lastChild) { dl.lastChild.classList.add("farbig"); dl.lastChild.style.setProperty("--f", farbe(bereichVon(d.pfad))); }
  zeile(T("Stand"), datum(d.geaendert));
  zeile(T("Eingelesen"), datum(d.importiert));
  zeile(T("Abschnitte"), zahl(d.abschnitte));
  if (!d.geteilt) zeile(T("An die KI"), d.genutzt ? `${d.genutzt}×` + (d.zuletzt ? T(", zuletzt {0}", datum(d.zuletzt)) : "") : T("noch nie"));
  if (d.pfad.startsWith("neurogram/")) zeile(T("Herkunft"), T("von Neurogram angelegt"));
  i.append(el("h4", { text: T("Eigenschaften") }), dl);
  if (!d.geteilt && d.verlauf.length) {
    i.append(el("h4", { text: T("Verlauf") }));
    const ul = el("ul.verlauf");
    for (const v of d.verlauf) ul.append(el("li", {}, el("b", { text: ARTEN[v.art] || v.art }), v.herkunft ? el("span.leise", { text: v.herkunft }) : null, el("em", { text: datum(v.zeit) })));
    i.append(ul);
  }
}
function fuss(d) {
  $("#f-links").style.color = "";
  if (!d) { $("#f-links").textContent = DATEI ? T("Fremde Wissensdatei, nur lesen") : ""; $("#f-woerter").textContent = $("#f-token").textContent = $("#f-claude").textContent = ""; return; }
  const text = d.inhalt || "";
  $("#f-links").textContent = d.geteilt ? T("Vom Server „{0}“", d.geteilt) : verlauf(d.pfad) ? T("Gespräch mit {0}", verlauf(d.pfad)[0]) : d.pfad;
  $("#f-woerter").textContent = T("{0} Wörter · {1} Zeichen", zahl((text.match(/\S+/g) || []).length), zahl(text.length));
  $("#f-token").textContent = T("≈ {0} Token", zahl(Math.round(text.length / 4 / 10) * 10));
  $("#f-claude").textContent = d.geteilt ? "" : T("{0} Rückverweise", d.rueck.length);
}

// --- search: the same search the assistant uses, with filters -----------------------------------
const F = Object.assign({ bereich: "", zeit: "", chats: false, art: "gruendlich", n: 8 }, JSON.parse(merk("filter") || "{}"));
let letzte = null;
function filterMerken() { merk("filter", JSON.stringify(F)); }
function bereicheFuellen() {
  const sel = $("#f-bereich");
  if (!sel) return;
  const namen = [...new Set(liste.filter(d => d.art === "wissen").map(d => d.pfad.split("/")[0]).filter(b => b && !b.endsWith(".md")))].sort((a, b) => a.localeCompare(b, "de"));
  sel.replaceChildren(el("option", { value: "", text: T("Alle Bereiche") }), ...namen.map(n => el("option", { value: n, text: n === "neurogram" ? T("Neurogram (Gelerntes)") : n, selected: F.bereich === n })));
  if (!namen.includes(F.bereich)) F.bereich = "";
}
function filterBauen() {
  const f = $("#filterzeile");
  if (DATEI) { f.append(el("span.leise.klein", { text: T("Fremde Datei: Stichwortsuche ohne Modell.") })); return; }
  const neu = () => { filterMerken(); if (letzte) suchen(letzte); };
  const sel = el("select.eingabe.klein", { id: "f-bereich", title: T("Nur in diesem Ordner suchen") });
  sel.onchange = () => { F.bereich = sel.value; neu(); };
  const gruppe = (titel, s, tipp) => el("div.fg", { title: tipp }, el("span", { text: titel }), s);
  f.append(
    gruppe(T("Wo"), sel),
    gruppe(T("Quelle"), segment([[false, T("Notizen")], [true, T("mit Chats")]], F.chats, v => { F.chats = v; neu(); })),
    gruppe(T("Geändert"), segment([["", T("egal")], [7, T("Woche")], [31, T("Monat")], [365, T("Jahr")]], F.zeit, v => { F.zeit = v; neu(); }), T("Nur Notizen, die in diesem Zeitraum geändert wurden")),
    gruppe(T("Art"), segment([["gruendlich", T("Gründlich")], ["schnell", T("Schnell")], ["wort", T("Wortlaut")]], F.art, v => { F.art = v; neu(); }),
      T("Gründlich: mit Nachsortierer, zeigt die Sicherheit. Schnell: ohne Nachsortierer. Wortlaut: nur die genauen Wörter.")),
    gruppe(T("Treffer"), segment([[8, "8"], [20, "20"]], F.n, v => { F.n = v; neu(); })));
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
  $("#suchtext").textContent = T("Sucht …");
  $("#suchzeit").textContent = "";
  $("#mehr").hidden = true;
  if (!ab) $("#treffer").replaceChildren();
  let r;
  try { r = DATEI ? await invoke("datei_suche", { datei: DATEI, frage }) : await invoke("dienst", { pfad: "/suche", daten: anfrage(frage, ab) }); }
  catch (e) { $("#suchtext").textContent = T("Der Hintergrund-Dienst antwortet nicht. In den Neurogram-Einstellungen starten."); return; }
  const tr = (r.treffer || []).filter(t => !t.nur_titel);
  const alle = $$("#treffer .tr").length + tr.length;
  const zeichen = tr.slice(0, 3).reduce((s, t) => s + t.text.length + t.titel.length + 20, 0);
  const ganz = new Map(tr.slice(0, 3).map(t => [t.pfad, t.notiz_zeichen || 0]));
  const ganzT = Math.round([...ganz.values()].reduce((a, b) => a + b, 0) / 4);
  const s = $("#suchtext");
  s.replaceChildren(!alle ? T("Nichts gefunden. Weniger Filter oder andere Wörter versuchen.") : DATEI ? T("{0} Stellen (Stichwortsuche in dieser Datei)", alle)
    : el("span", {}, el("b", { text: T("{0} Stellen", alle) }), ab ? "" : " " + T("· die ersten 3 kosten die KI ≈ {0} Token", zahl(Math.round(zeichen / 4))) + (ganzT > zeichen / 4 * 1.5 ? T(", die ganzen Notizen wären ≈ {0}", zahl(ganzT)) : "")));
  $("#suchzeit").textContent = `${zahl(r.ms)} ms`;
  $("#mehr").hidden = !(r.weitere > 0) || !!DATEI;
  const woerter = frage.toLowerCase().split(/\s+/).map(w => w.replace(/[^\p{L}\p{N}-]/gu, "")).filter(w => w.length > 3);
  for (const t of tr) {
    const p = el("p");
    // Plain text for the snippet: no link brackets, callout markers or emphasis.
    const rest = t.text.replace(/\[\[([^\]|]+\|)?([^\]]+)\]\]/g, "$2").replace(/\[!\w+\][-+]?/g, "").replace(/(\*\*|__|==|`)/g, "").replace(/^#+\s*/gm, "").replace(/\s+/g, " ").trim();
    const re = woerter.length ? new RegExp("(" + woerter.map(w => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|") + ")", "i") : null;
    // split() with a capture group: odd parts are the matches.
    if (re) rest.split(re).forEach((teil, k) => p.append(k % 2 ? el("mark", { text: teil }) : teil));
    else p.textContent = rest;
    const chat = t.art === "chat", bereich = chat ? T("Chat") : bereichVon(t.pfad || "");
    const proz = t.sicher > 0 ? Math.round(t.sicher * 100) : null;
    const box = el("div.tr", { tabindex: 0 },
      el("div.tk", {}, ico(chat ? "chat" : "file"), el("b", { text: t.titel }), t.ueberschrift ? el("span.leise.ellipse", { text: "› " + t.ueberschrift }) : null,
        el("span.wachs"),
        t.geteilt ? el("span.marke-b.geteilt", { title: T("Aus dem Wissen auf dem Server") }, ico("server"), t.geteilt) : null,
        el("span.marke-b", { style: `--f:${chat ? "var(--faint)" : farbe(bereich)}` }, el("i"), bereich),
        t.stand ? el("span.leise", { text: datum(t.stand) }) : null,
        proz != null ? el("span.proz", { title: T("So sicher ist der Nachsortierer, dass diese Stelle zur Frage passt.") }, el("i.sicher", { style: `--w:${proz}%` }), `${proz} %`) : null),
      p);
    const auf = e => oeffnen(t.geteilt ? { geteilt: t.geteilt, nr: t.id, titel: t.titel, pfad: t.pfad, stand: t.stand } : t.pfad ? { pfad: t.pfad } : { titel: t.titel },
      { ziel: { ueberschrift: t.ueberschrift, woerter }, neuerTab: e && (e.ctrlKey || e.metaKey) });
    box.onclick = auf;
    box.onkeydown = e => { if (e.key === "Enter") auf(e); if (e.key === "ArrowDown" && box.nextElementSibling) { e.preventDefault(); box.nextElementSibling.focus(); } if (e.key === "ArrowUp") { e.preventDefault(); (box.previousElementSibling || $("#frage")).focus(); } };
    $("#treffer").append(box);
  }
}

// --- views --------------------------------------------------------------------------------------
function modus(m) {
  ansicht = m;
  $$(".ansicht").forEach(a => a.classList.toggle("an", a.id === "v-" + m));
  $("#b-suche").classList.toggle("an", m === "suche");
  $("#b-grafik").classList.toggle("an", m === "grafik");
  $$("#tabs .reiter").forEach((b, i) => b.classList.toggle("an", m === "lesen" && i === aktiv));
  if (m === "grafik" && !$("#grafikrahmen")) {
    // the graph window itself, shown inside: one graph, the same everywhere
    $("#v-grafik").prepend(el("iframe", { id: "grafikrahmen", src: "grafik.html?drin=1" + (DATEI ? "&datei=" + encodeURIComponent(DATEI) : ""), title: T("Grafik") }));
  }
  $("#grafikrahmen")?.contentWindow?.postMessage({ neurogram: "ruhe", an: m !== "grafik" }, location.origin);
  if (m !== "lesen") $("#pfad").textContent = m === "suche" ? T("Suche") : T("Grafik");
}
addEventListener("message", e => {
  if (e.origin !== location.origin || !e.data || e.data.neurogram !== "oeffnen") return;
  oeffnen({ id: e.data.id });
});
$("#b-dateien").onclick = () => leiste("links");
$("#b-rechts").onclick = () => leiste("rechts");
$("#b-suche").onclick = () => { if (ansicht === "suche") return zeigeTab(); modus("suche"); $("#frage").focus(); };
$("#b-grafik").onclick = () => ansicht === "grafik" ? zeigeTab() : modus("grafik");
$("#b-wahl").onclick = () => schnellwahl();
$("#b-haupt").onclick = () => invoke("fenster_oeffnen", { wer: "haupt" });
$("#frage").onkeydown = e => {
  if (e.key === "Enter" && e.target.value.trim()) suchen(e.target.value.trim());
  if (e.key === "ArrowDown" && $("#treffer .tr")) { e.preventDefault(); $("#treffer .tr").focus(); }
};
$("#los").onclick = () => { const f = $("#frage").value.trim(); if (f) suchen(f); };
$("#mehr").onclick = () => suchen(letzte, $$("#treffer .tr").length);

// reading size (three steps) and reading width (narrow, normal, wide, whole window), remembered
const GROESSEN = ["14px", "15.5px", "17px"];
let gross = +(merk("gross") || 0);
const groesseSetzen = () => $("#dok").style.fontSize = GROESSEN[gross];
$("#schrift").onclick = () => { gross = (gross + 1) % GROESSEN.length; merk("gross", gross); groesseSetzen(); };
groesseSetzen();
const LESE = [[T("Schmal"), 640], [T("Normal"), 780], [T("Breit"), 980], [T("Ganze Breite"), 0]];
let lese = +(merk("lese") ?? 1);
const leseSetzen = () => { app.classList.toggle("voll", !LESE[lese][1]); if (LESE[lese][1]) app.style.setProperty("--lesebreite", LESE[lese][1] + "px"); };
$("#breite").onclick = e => menue(e.currentTarget, LESE.map(([t], i) => [t, lese === i, () => { lese = i; merk("lese", i); leseSetzen(); }]));
if (!LESE[lese]) lese = 1;
leseSetzen();

// --- quick switcher: open by title --------------------------------------------------------------
function schnellwahl() {
  if ($(".schleier")) return;
  const feld = el("input", { placeholder: T("Notiz öffnen: Titel tippen"), spellcheck: false });
  const box = el("div.liste");
  let wahl = 0, treffer = [];
  const zu = () => schleier.remove();
  const nehmen = (i, neuerTab) => { const d = treffer[i]; zu(); if (d) oeffnen({ id: d.id }, { neuerTab }); else if (feld.value.trim()) suchen(feld.value.trim()); };
  const zeichnen = () => {
    const f = feld.value.trim().toLowerCase(), worte = f.split(/\s+/).filter(Boolean);
    const punkte = d => {
      const n = nameVon(d).toLowerCase(), p = d.pfad.toLowerCase();
      if (!worte.every(w => n.includes(w) || p.includes(w))) return -1;
      return (n === f ? 1000 : n.startsWith(f) ? 500 : n.includes(f) ? 200 : 50) + (d.art === "wissen" ? 30 : 0) + Math.min(20, d.genutzt || 0);
    };
    treffer = f ? liste.map(d => [punkte(d), d]).filter(x => x[0] >= 0).sort((a, b) => b[0] - a[0] || nameVon(a[1]).localeCompare(nameVon(b[1]), "de")).slice(0, 40).map(x => x[1])
      : [...liste].filter(d => d.art === "wissen").sort((a, b) => (b.geaendert || "").localeCompare(a.geaendert || "")).slice(0, 12);
    wahl = Math.min(wahl, Math.max(0, treffer.length - 1));
    box.replaceChildren(...treffer.map((d, i) => { const z = el("div.z" + (i === wahl ? ".an" : ""), {}, ico(d.art === "wissen" ? "file" : "chat"), el("b", { text: nameVon(d) }), el("span", { text: wegVon(d).map(ordnerName).join(" › ") })); z.onclick = e => nehmen(i, e.ctrlKey); return z; }));
    if (!treffer.length) box.append(el("div.z", {}, ico("search"), el("b", { text: T("Kein Titel passt. Enter sucht im Inhalt.") })));
  };
  feld.oninput = () => { wahl = 0; zeichnen(); };
  feld.onkeydown = e => {
    if (e.key === "Escape") zu();
    if (e.key === "Enter") nehmen(wahl, e.ctrlKey);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") { e.preventDefault(); wahl = (wahl + (e.key === "ArrowDown" ? 1 : treffer.length - 1)) % Math.max(1, treffer.length); zeichnen(); $(".z.an", box)?.scrollIntoView({ block: "nearest" }); }
  };
  const schleier = el("div.schleier", {}, el("div.wahl", {}, feld, box, el("div.fuss", {}, el("span", {}, el("kbd", { text: "↑↓" }), " " + T("wählen")), el("span", {}, el("kbd", { text: "Enter" }), " " + T("öffnen")), el("span", {}, el("kbd", { text: T("Strg+Enter") }), " " + T("in neuem Tab")), el("span", {}, el("kbd", { text: T("Esc") }), " " + T("schließen")))));
  schleier.onmousedown = e => { if (e.target === schleier) zu(); };
  document.body.append(schleier);
  zeichnen();
  feld.focus();
}

addEventListener("keydown", e => {
  const strg = e.ctrlKey || e.metaKey, k = e.key.toLowerCase();
  if (strg && (k === "o" || k === "p")) { e.preventDefault(); schnellwahl(); }
  else if (strg && k === "k" || strg && e.shiftKey && k === "f") { e.preventDefault(); modus("suche"); $("#frage").focus(); $("#frage").select(); }
  else if (strg && k === "f") { e.preventDefault(); leiste("links", true); $("#filter").focus(); $("#filter").select(); }
  else if (strg && k === "g") { e.preventDefault(); modus("grafik"); }
  else if (strg && k === "t") { e.preventDefault(); tabNeu(); schnellwahl(); }
  else if (strg && k === "w") { e.preventDefault(); tabZu(aktiv); }
  else if (strg && e.key === "Tab") { e.preventDefault(); tabWaehlen((aktiv + (e.shiftKey ? tabs.length - 1 : 1)) % tabs.length); }
  else if (e.altKey && e.key === "ArrowLeft") { e.preventDefault(); $("#zurueck").click(); }
  else if (e.altKey && e.key === "ArrowRight") { e.preventDefault(); $("#vor").click(); }
  else if (e.key === "Escape" && ansicht !== "lesen" && !$(".schleier")) zeigeTab();
});
// Opened from the graph window: which document to show.
hoeren("oeffnen", id => oeffnen({ id }));

filterBauen();
tabNeu();
laden().then(async () => {
  const w = localStorage.reader_oeffnen;
  if (w) { localStorage.removeItem("reader_oeffnen"); return oeffnen({ id: +w }); }
  // the tabs of last time; the first start opens the entry note
  let alt = null;
  try { alt = JSON.parse(merk("tabs") || "null"); } catch { /* fresh start */ }
  if (alt && alt.ids && alt.ids.length && !DATEI) {
    const soll = alt.aktiv || 0;
    let erster = true;
    for (const id of alt.ids.slice(0, 12)) { await oeffnen({ id }, { neuerTab: !erster, still: true }); erster = false; }
    tabs = tabs.filter(t => t.dok);
    if (!tabs.length) tabNeu(); else { aktiv = Math.min(soll, tabs.length - 1); zeigeTab(); }
    if (tabs.some(t => t.dok)) return;
  }
  const start = liste.find(d => /^(start|index|readme|übersicht)$/i.test(d.titel)) || liste.find(d => d.pfad.startsWith("neurogram/Übersicht/"));
  if (start) oeffnen({ id: start.id }, { merken: false });
});
