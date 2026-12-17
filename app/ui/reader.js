// Reader: read the memory like a notes app, search it like Claude does, see it as a graph.
// Read only: nothing here changes the database.
let liste = [], mitChats = false, aktuell = null, verlauf = [], netz = null, zu = new Set(JSON.parse(localStorage.zu || "[]"));

const ARTEN = { neu: "Neu angelegt", geaendert: "Ergänzt", karte: "Karte neu", zurueck: "Zurückgenommen" };

async function laden() {
  liste = await invoke("dokumente", { chats: mitChats });
  farbenVerteilen(liste.filter(d => d.art !== "chat").map(d => bereichVon(d.pfad)));
  baum();
}

function baum(filter = "") {
  const b = $("#baum");
  b.replaceChildren();
  const f = filter.toLowerCase();
  const gruppen = new Map();
  for (const d of liste) {
    if (f && !d.titel.toLowerCase().includes(f) && !d.pfad.toLowerCase().includes(f)) continue;
    const g = d.art === "chat" ? (d.pfad.startsWith("Claude-Code-Verlauf/") ? "Claude-Code-Chats" : "Chat-Archiv") : d.pfad.startsWith("neurogram/") ? "Neurogram · " + bereichVon(d.pfad) : bereichVon(d.pfad);
    if (!gruppen.has(g)) gruppen.set(g, []);
    gruppen.get(g).push(d);
  }
  if (!gruppen.size) {
    if (f && liste.length) { baum(""); b.prepend(el("div.leer-hinweis", { text: "Kein Titel passt. Enter sucht im Inhalt." })); }
    else b.append(el("div.leer-hinweis", { text: "Noch nichts eingelesen." }));
    return;
  }
  for (const [g, doks] of [...gruppen].sort((x, y) => x[0].localeCompare(y[0], "de"))) {
    const kopf = el("button", {}, el("i", { style: `background:${farbe(g.replace("Neurogram · ", ""))}` }), g, el("span", { text: doks.length }));
    const box = el("div.gruppe" + (zu.has(g) && !f ? ".zu" : ""), {}, kopf);
    kopf.onclick = () => { box.classList.toggle("zu"); box.classList.contains("zu") ? zu.add(g) : zu.delete(g); localStorage.zu = JSON.stringify([...zu]); };
    const e = el("div.eintraege");
    for (const d of doks.slice(0, 400)) {
      const a = el("a" + (aktuell && aktuell.id === d.id ? ".an" : ""), { title: d.pfad, "data-id": d.id }, ico(d.art === "chat" ? "chat" : "file"), el("span.ellipse", { text: d.titel }));
      a.onclick = () => oeffnen({ id: d.id });
      e.append(a);
    }
    box.append(e);
    b.append(box);
  }
}

async function oeffnen(was, merken = true) {
  let d;
  try { d = await invoke("dokument", was); } catch { return; }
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
  if (netz) netz.waehlen(graphId(d));
}

function info(d) {
  const i = $("#info");
  i.hidden = false;
  i.replaceChildren();
  const dl = el("dl");
  const zeile = (k, v) => v != null && v !== "" && dl.append(el("dt", { text: k }), el("dd", { text: v }));
  zeile("Bereich", d.art === "chat" ? "Chat" : bereichVon(d.pfad));
  zeile("Stand", datum(d.geaendert));
  zeile("Eingelesen", datum(d.importiert));
  zeile("Abschnitte", zahl(d.abschnitte));
  zeile("An Claude", d.genutzt ? `${d.genutzt}×` + (d.zuletzt ? `, zuletzt ${datum(d.zuletzt)}` : "") : "noch nie");
  if (d.pfad.startsWith("neurogram/")) zeile("Herkunft", "von Neurogram angelegt");
  i.append(el("h4", { text: "Eigenschaften" }), dl);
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

async function suchen(frage) {
  modus("suche");
  $("#suchtext").textContent = "Sucht …";
  $("#suchzeit").textContent = "";
  $("#treffer").replaceChildren();
  let r;
  try { r = await invoke("dienst", { pfad: "/suche", daten: { frage, n: 8, chats: mitChats } }); }
  catch (e) { $("#suchtext").textContent = "Der Hintergrund-Dienst antwortet nicht. In den Einstellungen starten."; return; }
  const tr = r.treffer || [];
  const zeichen = tr.slice(0, 3).reduce((s, t) => s + t.text.length + t.titel.length + 20, 0);
  const s = $("#suchtext");
  s.replaceChildren(tr.length ? el("span", {}, "So sieht Claude es: ", el("b", { text: `${Math.min(3, tr.length)} Stellen · ≈ ${Math.round(zeichen / 4)} Token` }), " statt ganzer Dokumente") : "Nichts gefunden.");
  $("#suchzeit").textContent = `${zahl(r.ms)} ms`;
  const woerter = frage.toLowerCase().split(/\s+/).filter(w => w.length > 3);
  for (const t of tr) {
    const p = el("p");
    // Plain text for the snippet: no link brackets, callout markers or emphasis.
    let rest = t.text.replace(/\[\[([^\]|]+\|)?([^\]]+)\]\]/g, "$2").replace(/\[!\w+\][-+]?/g, "").replace(/(\*\*|__|==|`)/g, "").replace(/^#+\s*/gm, "").replace(/\s+/g, " ").trim();
    // Highlight question words.
    const re = woerter.length ? new RegExp("(" + woerter.map(w => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("|") + ")", "i") : null;
    // split() with a capture group: odd parts are the matches.
    if (re) rest.split(re).forEach((teil, k) => p.append(k % 2 ? el("mark", { text: teil }) : teil));
    else p.textContent = rest;
    const box = el("div.tr", {},
      el("div.tk", {}, el("b", { text: t.titel }), t.ueberschrift ? el("span.leise", { text: "› " + t.ueberschrift }) : null, el("span.leise", { text: datum(t.stand) }),
        el("i.sicher", { title: `Sicherheit ${Math.round((t.sicher || 0) * 100)} %`, style: `--w:${Math.round((t.sicher || 0) * 100)}%` })),
      p);
    box.onclick = () => oeffnen({ titel: t.titel });
    $("#treffer").append(box);
  }
}

let graphKnoten = [];
function graphId(d) { const k = graphKnoten.find(k => k.quelle === d.id); return k ? k.id : null; }

async function modus(m) {
  $$("#modus button").forEach(b => b.classList.toggle("an", b.dataset.m === m));
  $$(".ansicht").forEach(a => a.classList.toggle("an", a.id === "v-" + m));
  if (m === "grafik" && !netz) {
    const daten = netzDaten(await invoke("grafik_daten"));
    graphKnoten = daten.knoten;
    netz = netzZeichnen($("#netz"), daten, { beiKlick: k => oeffnen({ id: k.quelle }) });
    if (aktuell) netz.waehlen(graphId(aktuell));
  }
}

$$("#modus button").forEach(b => b.onclick = () => modus(b.dataset.m));
$$("#art button").forEach(b => b.onclick = () => {
  $$("#art button").forEach(x => x.classList.toggle("an", x === b));
  mitChats = b.dataset.a === "1";
  laden();
});
$("#suche").oninput = e => baum(e.target.value);
$("#suche").onkeydown = e => { if (e.key === "Enter" && e.target.value.trim()) suchen(e.target.value.trim()); };
$("#zurueck").onclick = () => { const v = verlauf.pop(); if (v) oeffnen(v, false); };
addEventListener("keydown", e => {
  if (e.key === "f" && e.ctrlKey) { e.preventDefault(); $("#suche").focus(); $("#suche").select(); }
  if (e.key === "Backspace" && e.altKey) $("#zurueck").click();
});
// Opened from the graph window: which document to show.
hoeren("oeffnen", id => oeffnen({ id }));

laden().then(() => {
  const w = localStorage.reader_oeffnen;
  if (w) { localStorage.removeItem("reader_oeffnen"); oeffnen({ id: +w }); }
  else {
    const start = liste.find(d => /^(start|index|readme|übersicht)$/i.test(d.titel)) || liste.find(d => d.pfad.startsWith("neurogram/Übersicht/"));
    if (start) oeffnen({ id: start.id }, false);
  }
});
