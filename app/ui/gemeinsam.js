// Shared helpers for all Neurogram windows.
const $ = (s, w = document) => w.querySelector(s);
const $$ = (s, w = document) => [...w.querySelectorAll(s)];
// A page shown inside another window of ours (the graph inside the reader) uses that window's bridge.
const DRIN = window.parent !== window;
// Inside another window's frame the program answers only the outer page: a call from the frame
// itself never comes back (seen in the reader's graph tab, which stayed black). So ask through it.
const AUSSEN = (() => { try { return DRIN && window.parent !== window ? window.parent.__TAURI__ : undefined; } catch { return undefined; } })();
const TAURI = AUSSEN || window.__TAURI__;
const invoke = TAURI ? TAURI.core.invoke : (c, a) => (DRIN && window.parent.probe ? window.parent.probe(c, a) : window.probe(c, a));
const hoeren = TAURI ? (n, f) => TAURI.event.listen(n, e => f(e.payload)) : () => {};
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
const zahl = n => n == null ? "–" : Number(n).toLocaleString("de-DE");
const groesse = mb => mb == null ? "–" : mb >= 1000 ? (mb / 1000).toLocaleString("de-DE", { maximumFractionDigits: 1 }) + " GB" : Math.round(mb) + " MB";
function datum(s) {
  if (!s) return "";
  const d = new Date(s.length <= 10 ? s + "T12:00:00" : s);
  if (isNaN(d)) return s;
  const heute = new Date(); heute.setHours(0, 0, 0, 0);
  const tag = new Date(d); tag.setHours(0, 0, 0, 0);
  const diff = Math.round((heute - tag) / 864e5);
  if (diff === 0) return s.length > 10 ? "heute " + d.toLocaleTimeString("de-DE", { hour: "2-digit", minute: "2-digit" }) : "heute";
  if (diff === 1) return "gestern";
  if (diff < 7) return d.toLocaleDateString("de-DE", { weekday: "short" });
  return d.toLocaleDateString("de-DE");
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
function bereichVon(pfad) {
  const p = pfad.startsWith("neurogram/") ? pfad.slice(10) : pfad;
  const i = p.indexOf("/");
  return i < 0 ? "Allgemein" : p.slice(0, i);
}
