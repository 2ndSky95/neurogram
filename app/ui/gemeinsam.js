// Shared helpers for all Neurogram windows.
const $ = (s, w = document) => w.querySelector(s);
const $$ = (s, w = document) => [...w.querySelectorAll(s)];
// A page shown inside another window of ours (the graph inside the reader) uses that window's bridge.
const DRIN = window.parent !== window;
// Inside another window's frame the program answers only the outer page: a call from the frame
// itself never comes back (seen in the reader's graph tab, which stayed black). So ask through it.
const AUSSEN = (() => { try { return DRIN && window.parent !== window ? window.parent.__TAURI__ : undefined; } catch { return undefined; } })();
const TAURI = AUSSEN || window.__TAURI__;
// preview only: a framed page shares its host's sample data, unless ?eigen asks for its own (the layout check)
const invoke = TAURI ? TAURI.core.invoke : (c, a) => (DRIN && window.parent.probe && !location.search.includes("eigen") ? window.parent.probe(c, a) : window.probe(c, a));

// Option tiles (.kompakt) flow in columns: as many as fit at 410 px, but never more than there are visible
// cards, so two cards still share the width. Each card stays as tall as its content.
if (window.ResizeObserver) {
  const spalten = k => {
    const n = [...k.children].filter(c => !c.hidden && getComputedStyle(c).display !== "none").length;
    const s = Math.max(1, Math.min(n, Math.floor((k.clientWidth + 8) / 418)));
    if (+k.style.columnCount !== s) k.style.columnCount = s;
  };
  const beob = new ResizeObserver(e => e.forEach(x => spalten(x.target)));
  const neue = () => document.querySelectorAll(".kompakt:not([data-spalten])").forEach(k => { k.dataset.spalten = ""; beob.observe(k); spalten(k); });
  new MutationObserver(neue).observe(document.documentElement, { childList: true, subtree: true });
  // a card shown or hidden changes the count without changing the width
  new MutationObserver(m => m.forEach(x => x.target.parentElement && x.target.parentElement.matches(".kompakt") && spalten(x.target.parentElement)))
    .observe(document.documentElement, { attributes: true, attributeFilter: ["hidden"], subtree: true });
}
const hoeren = TAURI ? (n, f) => TAURI.event.listen(n, e => f(e.payload)) : () => {};

// ---------- look ----------
// "dunkel", "hell" or "auto" (like the system). Set before anything is drawn; every open window follows a change.
const SYSTEM_HELL = matchMedia("(prefers-color-scheme: light)");
let THEMAWAHL = new URLSearchParams(location.search).get("thema") || (() => { try { return localStorage.ng_thema; } catch { return null; } })() || window.NG_THEMA || "dunkel";
const hell = () => THEMAWAHL === "hell" || (THEMAWAHL === "auto" && SYSTEM_HELL.matches);
const istHell = hell;
function themaAnwenden() {
  document.documentElement.dataset.thema = hell() ? "hell" : "dunkel";
  dispatchEvent(new Event("thema"));
}
themaAnwenden();
SYSTEM_HELL.addEventListener("change", themaAnwenden);
// another window changed it
addEventListener("storage", e => { if (e.key === "ng_thema" && e.newValue) { THEMAWAHL = e.newValue; themaAnwenden(); } });
hoeren("thema", t => { THEMAWAHL = t; try { localStorage.ng_thema = t; } catch {} themaAnwenden(); });
function themaSetzen(wahl) {
  THEMAWAHL = wahl;
  try { localStorage.ng_thema = wahl; } catch {}
  themaAnwenden();
  if (TAURI) invoke("thema_setzen", { thema: wahl }).catch(() => {});
}

// ---------- design ----------
// Colours, roundness and lettering of all windows (designs.css), each for the dark and the light look.
// "neurogram" is the standard: basis.css alone, so the page then carries no name.
const DESIGNS = ["neurogram", "nordlicht", "papier", "neon", "kirschbluete", "kontrast"];
let DESIGN = new URLSearchParams(location.search).get("design") || (() => { try { return localStorage.ng_design; } catch { return null; } })() || window.NG_DESIGN || "neurogram";
function designAnwenden(wahl) {
  DESIGN = DESIGNS.includes(wahl) ? wahl : "neurogram";
  if (DESIGN === "neurogram") delete document.documentElement.dataset.design;
  else document.documentElement.dataset.design = DESIGN;
  dispatchEvent(new Event("thema"));   // whatever draws on a canvas reads its colours again
}
designAnwenden(DESIGN);
addEventListener("storage", e => { if (e.key === "ng_design" && e.newValue) designAnwenden(e.newValue); });
hoeren("design", d => { try { localStorage.ng_design = d; } catch {} designAnwenden(d); });
function designSetzen(wahl) {
  try { localStorage.ng_design = wahl; } catch {}
  designAnwenden(wahl);
  if (TAURI) invoke("design_setzen", { design: wahl }).catch(() => {});
}
/** A colour of the current look for drawing on a canvas. */
const lookFarbe = name => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

// ---------- language ----------
// The texts in the code are German and serve as keys. sprachen/quelle.js lists them, sprachen/<code>.js holds
// the same list in another language. Missing entries fall back to English, then to the German text.
const SPRACHLISTE = window.NG_SPRACHLISTE || { de: "Deutsch" };
/** Maps a system language ("pt-BR", "zh-Hant-TW", "nn-NO") to one we have, or null. */
function sprachePassend(code) {
  const c = String(code || "").replace("_", "-");
  const alle = Object.keys(SPRACHLISTE);
  const hat = alle.find(k => k.toLowerCase() === c.toLowerCase());
  if (hat) return hat;
  const [haupt, ...rest] = c.toLowerCase().split("-");
  if (haupt === "zh") { const w = rest.some(r => ["tw", "hk", "mo", "hant"].includes(r)) ? "zh-TW" : "zh-CN"; return SPRACHLISTE[w] ? w : null; }
  if (["nn", "no"].includes(haupt)) return SPRACHLISTE.nb ? "nb" : null;
  return alle.find(k => k.toLowerCase().split("-")[0] === haupt) || null;
}
/** What the user chose: "auto" follows the system. */
const SPRACHWAHL = (() => {
  const fest = new URLSearchParams(location.search).get("sprache");
  let gemerkt = null;
  try { gemerkt = localStorage.getItem("ng_sprache"); } catch { /* no storage: follow the program */ }
  const w = fest || gemerkt || window.NG_SPRACHE || "auto";
  return w === "auto" || SPRACHLISTE[w] ? w : "auto";
})();
/** The language of the system, as far as we have it; English otherwise. */
const SYSTEMSPRACHE = (() => {
  for (const s of [window.NG_SYSTEM, ...(navigator.languages || []), navigator.language]) { const p = s && sprachePassend(s); if (p) return p; }
  return "en";
})();
const SPRACHE = SPRACHWAHL === "auto" ? SYSTEMSPRACHE : SPRACHWAHL;
const RECHTS_NACH_LINKS = ["ar", "he", "fa", "ur"].includes(SPRACHE.split("-")[0]);
document.documentElement.lang = SPRACHE;
if (RECHTS_NACH_LINKS) document.documentElement.dir = "rtl";
// The tables load right behind this file, before any page script runs.
if (SPRACHE !== "de" && document.readyState === "loading") {
  for (const c of new Set([SPRACHE, "en"])) document.write(`<script src="sprachen/${c}.js"><\/script>`);
  // then the fixed texts of the page, before the page's own scripts put the user's data into it
  document.write('<script src="sprachen/seite.js"><\/script>');
}
const T_INDEX = new Map((window.NG_QUELLE || []).map((k, i) => [k, i]));
/** T("Deutscher Text mit {0}", wert): the text in the user's language. */
function T(k, ...werte) {
  let s = k;
  if (SPRACHE !== "de") {
    const i = T_INDEX.get(k);
    if (i != null) s = window.NG_SPRACHEN?.[SPRACHE]?.[i] ?? window.NG_SPRACHEN?.en?.[i] ?? k;
  }
  return werte.length ? s.replace(/\{(\d+)\}/g, (_, n) => werte[+n] ?? "") : s;
}
/** A text that comes from the program (model description, progress line, error message) in the user's
 *  language: known texts are translated, also those with values inside; anything else stays as it is. */
let T_MUSTER = null;
function TF(text) {
  if (SPRACHE === "de" || text == null) return text;
  const s = String(text);
  if (T_INDEX.has(s)) return T(s);
  T_MUSTER ||= (window.NG_MUSTER || []).map(i => {
    const k = window.NG_QUELLE[i];
    return [k, new RegExp("^" + k.split(/\{\d+\}/).map(t => t.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")).join("([\\s\\S]+?)") + "$")];
  });
  for (const [k, re] of T_MUSTER) {
    const m = re.exec(s);
    if (m) return T(k, ...m.slice(1).map(TF));
  }
  // "Error: text" and "outer: inner" as the program chains them
  const i = s.indexOf(": ");
  if (i > 0 && T_INDEX.has(s.slice(0, i))) return T(s.slice(0, i)) + ": " + TF(s.slice(i + 2));
  return s;
}
/** Translates the fixed texts of the page itself (text between tags, tooltips, placeholders). */
function seiteUebersetzen(wurzel = document.body) {
  if (SPRACHE === "de" || !wurzel) return;
  const lauf = document.createTreeWalker(wurzel, NodeFilter.SHOW_TEXT);
  for (let n = lauf.nextNode(); n; n = lauf.nextNode()) {
    const roh = n.nodeValue, kern = roh.trim().replace(/\s+/g, " ");
    if (kern && T_INDEX.has(kern) && !n.parentElement?.closest("script,style")) n.nodeValue = roh.replace(roh.trim(), T(kern));
  }
  for (const e of wurzel.querySelectorAll("[title],[placeholder],[aria-label]")) {
    for (const a of ["title", "placeholder", "aria-label"]) { const v = e.getAttribute(a); if (v && T_INDEX.has(v)) e.setAttribute(a, T(v)); }
  }
}
/** Remembers the chosen language for every window and tells the program. */
async function spracheSetzen(code) {
  try { localStorage.setItem("ng_sprache", code); } catch { /* the program remembers it too */ }
  try { await invoke("sprache_setzen", { code }); } catch { /* preview without the program */ }
  location.reload();
}
// The other open windows follow a language change; the wallpaper shows no text and stays as it is.
addEventListener("storage", e => {
  if (e.key === "ng_sprache" && e.newValue !== e.oldValue && !new URLSearchParams(location.search).has("wand")) setTimeout(() => location.reload(), 400);
});

/** Reader opened by a double click on a .ng file: that file instead of the own memory. */
const DATEI = new URLSearchParams(location.search).get("datei") || null;

/** Element builder: el("div.klasse", {attr}, kinder...). Text only via textContent. */
function el(art, attr = {}, ...kinder) {
  const [tag, ...kl] = art.split(".");
  const e = document.createElement(tag || "div");
  if (kl.length) e.className = kl.join(" ");
  for (const [k, v] of Object.entries(attr || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith("on")) e[k] = v;
    else if (k === "text") e.textContent = v;
    else if (k === "style") e.style.cssText = v;
    else e.setAttribute(k, v === true ? "" : v);
  }
  for (const k of kinder.flat()) if (k != null && k !== false) e.append(k instanceof Node ? k : document.createTextNode(k));
  return e;
}
function ico(name, kl = "") {
  const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  s.setAttribute("class", "ico " + kl);
  const u = document.createElementNS("http://www.w3.org/2000/svg", "use");
  u.setAttribute("href", "#i-" + name);
  s.append(u);
  return s;
}
const zahl = n => n == null ? "–" : Number(n).toLocaleString(SPRACHE);
const groesse = mb => mb == null ? "–" : mb >= 1000 ? (mb / 1000).toLocaleString(SPRACHE, { maximumFractionDigits: 1 }) + " GB" : Math.round(mb) + " MB";
/** Graphics memory, counted the way it is printed on the box: 1 GB = 1024 MB. */
const grafikGroesse = mb => mb < 1000 ? groesse(mb) : (mb / 1024).toLocaleString(SPRACHE, { maximumFractionDigits: mb < 10000 ? 1 : 0 }) + " GB";
function datum(s) {
  if (!s) return "";
  const d = new Date(s.length <= 10 ? s + "T12:00:00" : s);
  if (isNaN(d)) return s;
  const heute = new Date(); heute.setHours(0, 0, 0, 0);
  const tag = new Date(d); tag.setHours(0, 0, 0, 0);
  const diff = Math.round((heute - tag) / 864e5);
  if (diff === 0) return s.length > 10 ? T("heute") + " " + d.toLocaleTimeString(SPRACHE, { hour: "2-digit", minute: "2-digit" }) : T("heute");
  if (diff === 1) return T("gestern");
  if (diff < 7) return d.toLocaleDateString(SPRACHE, { weekday: "short" });
  return d.toLocaleDateString(SPRACHE);
}
function schalter(an, beiWechsel) {
  const s = el("div.schalter" + (an ? ".an" : ""), { role: "switch", tabindex: 0, "aria-checked": an });
  const um = () => { s.classList.toggle("an"); s.setAttribute("aria-checked", s.classList.contains("an")); beiWechsel(s.classList.contains("an")); };
  s.onclick = um;
  s.onkeydown = e => { if (e.key === " " || e.key === "Enter") { e.preventDefault(); um(); } };
  return s;
}
function segment(wahlen, wert, beiWechsel) {
  const g = el("div.segment");
  for (const [w, text, aus] of wahlen) {
    const b = el("button", { text, disabled: aus, "data-w": w });
    if (w === wert) b.classList.add("an");
    b.onclick = () => { $$("button", g).forEach(x => x.classList.toggle("an", x === b)); beiWechsel(w); };
    g.append(b);
  }
  return g;
}
/** Area colours for the graph and the reader tree (stable per name). */
const FARBEN = ["#5aa9ff", "#b48cff", "#4fd1a5", "#f0b13c", "#ff8a7a", "#62d4e3", "#e48ad8", "#a8d65c", "#8f9bff", "#ffb37a"];
const farbIndex = new Map();
/** Gives each area its own colour; sorted by name so every window agrees. */
function farbenVerteilen(namen) {
  for (const n of [...new Set(namen)].sort((a, b) => a.localeCompare(b, "de"))) if (!farbIndex.has(n)) farbIndex.set(n, farbIndex.size);
}
function farbe(name) {
  if (farbIndex.has(name)) return FARBEN[farbIndex.get(name) % FARBEN.length];
  let h = 0;
  for (const c of name || "") h = (h * 31 + c.charCodeAt(0)) >>> 0;
  return FARBEN[h % FARBEN.length];
}
/** The area colour for drawing on a canvas: darker in the light look. */
function farbeBild(name) {
  const c = farbe(name);
  if (!hell()) return c;
  const n = parseInt(c.slice(1), 16);
  return `rgb(${(n >> 16) * .62 | 0},${((n >> 8) & 255) * .62 | 0},${(n & 255) * .62 | 0})`;
}
function bereichVon(pfad) {
  const p = pfad.startsWith("neurogram/") ? pfad.slice(10) : pfad;
  const i = p.indexOf("/");
  return i < 0 ? "Allgemein" : p.slice(0, i);
}
