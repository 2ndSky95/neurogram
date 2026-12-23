// Languages of the windows.
//
//   node werkzeug/sprache.mjs einsetzen [--probe]   wraps the German texts of app/ui/*.js in T("…") (done once;
//                                                   --probe only lists what it would do)
//   node werkzeug/sprache.mjs sammeln               collects every T("…") and the fixed texts of the pages
//                                                   into werkzeug/sprachen/quelle.json (number -> German text)
//   node werkzeug/sprache.mjs bauen                 writes app/ui/sprachen/*.js from werkzeug/sprachen/<code>.txt
//                                                   and checks them (numbers, placeholders)
//
// A translation file holds one line per text: number, a tab, the translation ("\n" for a line break).
// The German text is the key in the code, so the pages read like before and a missing translation
// falls back to English and then to German.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const WURZEL = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const UI = path.join(WURZEL, "app", "ui");
const ORT = path.join(WURZEL, "werkzeug", "sprachen");
const SEITEN = ["gemeinsam.js", "seiten.js", "ki.js", "probleme.js", "speicher.js", "ende.js", "spielhinweis.js", "einrichtung.js", "einstellungen.js", "reader.js", "grafik.js", "netz.js", "md.js"];
const HTML = ["index.html", "reader.html", "grafik.html", "spielhinweis.html"];

// ---------- a small tokenizer: enough JavaScript to find texts safely ----------
const WORT = /[A-Za-z_$\u00c0-\uffff][\w$\u00c0-\uffff]*/y;
const VOR_REGEX = new Set(["return", "typeof", "case", "in", "of", "do", "else", "void", "delete", "throw", "new", "yield", "await"]);

function zerlegen(s, von = 0, bis = s.length) {
  const aus = [];
  let i = von;
  const letztes = () => { for (let k = aus.length - 1; k >= 0; k--) if (aus[k].typ !== "kom") return aus[k]; return null; };
  while (i < bis) {
    const c = s[i];
    if (/\s/.test(c)) { i++; continue; }
    if (c === "/" && s[i + 1] === "/") { const e = s.indexOf("\n", i); const z = e < 0 ? bis : e; aus.push({ typ: "kom", a: i, e: z }); i = z; continue; }
    if (c === "/" && s[i + 1] === "*") { const e = s.indexOf("*/", i + 2) + 2; aus.push({ typ: "kom", a: i, e }); i = e; continue; }
    if (c === '"' || c === "'") {
      let j = i + 1;
      while (s[j] !== c) { if (s[j] === "\\") j++; j++; }
      aus.push({ typ: "text", a: i, e: j + 1 }); i = j + 1; continue;
    }
    if (c === "`") {
      // template: remember the pieces and the expressions between them
      let j = i + 1, stueck = j;
      const teile = [], ausdr = [];
      for (;;) {
        if (s[j] === "\\") { j += 2; continue; }
        if (s[j] === "`") { teile.push([stueck, j]); break; }
        if (s[j] === "$" && s[j + 1] === "{") {
          teile.push([stueck, j]);
          let tiefe = 1, k = j + 2;
          const innen = zerlegenBisKlammer(s, k);
          ausdr.push([k, innen]);
          j = innen + 1; stueck = j; continue;
        }
        j++;
      }
      aus.push({ typ: "vorlage", a: i, e: j + 1, teile, ausdr }); i = j + 1; continue;
    }
    if (c === "/") {
      const l = letztes();
      const regex = !l || (l.typ === "z" && ![")", "]", "}"].includes(l.w)) || (l.typ === "wort" && VOR_REGEX.has(l.w));
      if (regex) {
        let j = i + 1, inKlasse = false;
        while (s[j] !== "/" || inKlasse) { if (s[j] === "\\") j++; else if (s[j] === "[") inKlasse = true; else if (s[j] === "]") inKlasse = false; j++; }
        j++;
        while (j < bis && /[a-z]/.test(s[j])) j++;
        aus.push({ typ: "regex", a: i, e: j }); i = j; continue;
      }
    }
    WORT.lastIndex = i;
    const w = WORT.exec(s);
    if (w) { aus.push({ typ: "wort", a: i, e: i + w[0].length, w: w[0] }); i += w[0].length; continue; }
    if (/[0-9]/.test(c)) { let j = i + 1; while (j < bis && /[\w.]/.test(s[j])) j++; aus.push({ typ: "zahl", a: i, e: j }); i = j; continue; }
    const drei = s.slice(i, i + 3), zwei = s.slice(i, i + 2);
    const z = ["===", "!==", "...", "**=", "&&=", "||=", "??="].includes(drei) ? drei : ["==", "!=", "=>", "<=", ">=", "&&", "||", "??", "?.", "+=", "-=", "*=", "/=", "++", "--"].includes(zwei) ? zwei : c;
    aus.push({ typ: "z", a: i, e: i + z.length, w: z }); i += z.length;
  }
  return aus;
}
/** End (the closing brace) of a `${ … }` that starts at i. */
function zerlegenBisKlammer(s, i) {
  let tiefe = 1;
  // walk token by token so braces inside strings and templates do not count
  while (true) {
    const c = s[i];
    if (c === '"' || c === "'") { let j = i + 1; while (s[j] !== c) { if (s[j] === "\\") j++; j++; } i = j + 1; continue; }
    if (c === "`") { const t = zerlegen(s, i, i + 1 + naechstesEnde(s, i)); i = t[0].e; continue; }
    if (c === "{") tiefe++;
    if (c === "}") { tiefe--; if (!tiefe) return i; }
    i++;
  }
}
function naechstesEnde(s, i) {
  // length up to and including the closing backtick of the template starting at i
  let j = i + 1;
  for (;;) {
    if (s[j] === "\\") { j += 2; continue; }
    if (s[j] === "`") return j - i;
    if (s[j] === "$" && s[j + 1] === "{") { j = zerlegenBisKlammer(s, j + 2) + 1; continue; }
    j++;
  }
}

// ---------- what is a text for people? ----------
const wert = roh => Function("return " + roh)();
function fuerMenschen(t) {
  const k = t.trim();
  if (k.length < 2 || !/[A-Za-zÄÖÜäöüß]{2,}/.test(k)) return false;
  if (/^(https?:|[a-z]+\/|\.|#|--|<|\{|\[|M\d)/.test(k)) return false;                 // links, paths, selectors, markup
  if (/\/$/.test(k) || /sans-serif|monospace/.test(k)) return false;                    // folder prefixes, fonts
  if (/^[a-z-]+:[^ ]/.test(k) && !/[A-ZÄÖÜ]/.test(k)) return false;                    // css
  if (/^[a-z-]+: ?[^;]+;/.test(k)) return false;
  if (/^[\w.-]+\.(js|html|json|md|ng|db|css|toml|exe|png)$/i.test(k)) return false;    // file names
  if (/^[a-z0-9_.:\-\/=?&%+*]+$/.test(k)) return false;                                // keys, ids
  if (/^[A-Z][a-z]+([A-Z][a-z]+)+$/.test(k)) return false;                             // ArrowDown
  if (/^[A-Z0-9_-]+$/.test(k) && k.length < 5) return false;
  return /\s/.test(k) || /^[A-ZÄÖÜ][a-zäöüß]/.test(k) || /[äöüßÄÖÜ]/.test(k) || /[.!?…:]$/.test(k);
}
const NIE_AUFRUF = new Set(("el $ $$ ico invoke frag merk hoeren getItem setItem removeItem querySelector querySelectorAll createElement createElementNS " +
  "add remove toggle contains addEventListener removeEventListener setAttribute getAttribute hasAttribute removeAttribute setProperty getPropertyValue matches closest " +
  "includes startsWith endsWith split join indexOf lastIndexOf replace replaceAll RegExp get has set delete emit emitTo listen postMessage " +
  "toLocaleString toLocaleDateString toLocaleTimeString localeCompare getContext test match matchAll search fetch URLSearchParams slice padStart padEnd " +
  "insertAdjacentHTML T getElementById require import log warn error ruf rufe punkt strip").split(" "));
const NIE_SCHLUESSEL = new Set("style id class type src href role name for rel target method autocomplete inputmode font fillStyle strokeStyle textAlign textBaseline cursor weekday hour minute month day year key code".split(" "));
const TASTEN = new Set(["Enter", "Escape", "Tab", "Delete", "Backspace", "Shift", "Control", "Alt", "Meta", "Home", "End", "Claude",
  // names stay as they are in every language
  "Neurogram", "Claude Code", "Google", "Jina", "LM Studio", "Mistral", "Ollama", "OpenAI", "Voyage", "Docker", "Obsidian", "Markdown"]);
const NIE_ZUWEISUNG = new Set("className cssText font fillStyle strokeStyle textAlign textBaseline innerHTML id type href src value".split(" "));
const SENDEN = new Set("invoke frag befehl getItem setItem".split(" "));

function einsetzen(s, liste, datei) {
  const tk = zerlegen(s).filter(t => t.typ !== "kom");
  const ers = [];
  const zeile = a => s.slice(0, a).split("\n").length;
  // which calls enclose each token: a text handed to the program is data, not a label
  const stapel = [], drin = new Map();
  tk.forEach((t, i) => {
    if (t.w === "(") stapel.push(tk[i - 1]?.typ === "wort" ? tk[i - 1].w : "");
    else if (t.w === ")") stapel.pop();
    else if (t.typ === "text" || t.typ === "vorlage") drin.set(i, stapel.find(n => SENDEN.has(n)));
  });
  tk.forEach((t, i) => {
    if (t.typ !== "text" && t.typ !== "vorlage") return;
    const p1 = tk[i - 1], p2 = tk[i - 2], n1 = tk[i + 1];
    let text, args = [];
    if (t.typ === "text") text = wert(s.slice(t.a, t.e));
    else {
      text = t.teile.map(([a, e], k) => wert("`" + s.slice(a, e) + "`") + (k < t.ausdr.length ? `{${k}}` : "")).join("");
      args = t.ausdr.map(([a, e]) => einsetzen(s.slice(a, e), liste, datei + ":" + zeile(a) + " (innen)"));
    }
    const nur = text.replace(/\{\d+\}/g, "");
    let grund = "";
    if (!fuerMenschen(nur)) grund = /^[a-zäöüß]{3,}( [a-zäöüß]+)*$/.test(nur.trim()) ? "klein" : "kein Text";
    else if (TASTEN.has(text)) grund = "Taste/Name";
    else if (p1 && ["===", "!==", "==", "!=", "case", "in", "instanceof", "typeof"].includes(p1.w)) grund = "Vergleich";
    else if (n1 && ["===", "!==", "==", "!="].includes(n1.w)) grund = "Vergleich";
    else if (n1 && n1.w === ":" && p1 && ["{", ","].includes(p1.w)) grund = "Schlüssel";
    else if (p1 && p1.w === "[" && n1 && n1.w === "]" && p2 && (p2.typ === "wort" || [")", "]"].includes(p2.w))) grund = "Zugriff";
    else if (p1 && p1.w === "(" && p2 && p2.typ === "wort" && NIE_AUFRUF.has(p2.w)) grund = "Aufruf " + p2.w;
    else if (p1 && p1.w === ":" && p2 && NIE_SCHLUESSEL.has(p2.typ === "wort" ? p2.w : p2.typ === "text" ? wert(s.slice(p2.a, p2.e)) : "")) grund = "Eigenschaft";
    else if (p1 && p1.typ === "wort" && p1.w === "T") grund = "schon";
    else if (p1 && p1.w === "=" && p2 && p2.typ === "wort" && NIE_ZUWEISUNG.has(p2.w)) grund = "Zuweisung " + p2.w;
    else if (drin.get(i)) grund = "geht an " + drin.get(i);
    if (grund === "klein") {
      // a lower-case word: a label only where it is plainly shown; listed so a person can decide
      const vergleich = (p1 && ["===", "!==", "==", "!=", "case", "in", "typeof"].includes(p1.w)) || (n1 && ["===", "!==", "==", "!=", ":"].includes(n1.w) && !(p1 && p1.w === "?"));
      const aufruf = p1 && p1.w === "(" && p2 && p2.typ === "wort" && NIE_AUFRUF.has(p2.w);
      const zugriff = p1 && p1.w === "[" && n1 && n1.w === "]";
      const eig = p1 && p1.w === ":" && p2 && NIE_SCHLUESSEL.has(p2.w);
      const zuw = p1 && p1.w === "=" && p2 && NIE_ZUWEISUNG.has(p2.w);
      if (!vergleich && !aufruf && !zugriff && !eig && !zuw && !drin.get(i)) liste.push(`  KLEIN   ${datei}:${zeile(t.a)}  ${JSON.stringify(text)}  nach ${p2?.w ?? ""}${p1?.w ?? ""}`);
      return;
    }
    if (grund) {
      if (grund !== "kein Text" && grund !== "schon") liste.push(`  LASSEN  ${datei}:${zeile(t.a)}  [${grund}]  ${JSON.stringify(text).slice(0, 110)}`);
      // inner texts of a template that stays as it is may still be texts
      if (t.typ === "vorlage" && t.ausdr.length) {
        let neu = "`", k = 0;
        for (const [a, e] of t.teile) { neu += s.slice(a, e); if (k < t.ausdr.length) neu += "${" + args[k++] + "}"; }
        neu += "`";
        if (neu !== s.slice(t.a, t.e)) ers.push([t.a, t.e, neu]);
      }
      return;
    }
    const vorn = text.match(/^\s*/)[0], hinten = text.match(/\s*$/)[0];
    const kern = text.slice(vorn.length, text.length - hinten.length);
    let neu = "T(" + JSON.stringify(kern) + args.map(a => ", " + a).join("") + ")";
    if (vorn) neu = JSON.stringify(vorn) + " + " + neu;
    if (hinten) neu = neu + " + " + JSON.stringify(hinten);
    if ((vorn || hinten) && p1 && [".", "?."].includes(n1?.w)) neu = "(" + neu + ")";
    liste.push(`  TEXT    ${datei}:${zeile(t.a)}  ${JSON.stringify(kern).slice(0, 130)}`);
    ers.push([t.a, t.e, neu]);
  });
  let aus = s;
  for (const [a, e, neu] of ers.sort((x, y) => y[0] - x[0])) aus = aus.slice(0, a) + neu + aus.slice(e);
  return aus;
}

// ---------- collecting ----------
function schluesselAus(js) {
  const tk = zerlegen(js).filter(t => t.typ !== "kom");
  const aus = [];
  const lauf = (s, tk) => tk.forEach((t, i) => {
    if (t.typ === "vorlage") for (const [a, e] of t.ausdr) lauf(s.slice(a, e), zerlegen(s.slice(a, e)).filter(x => x.typ !== "kom"));
    if (t.typ === "wort" && t.w === "T" && tk[i + 1]?.w === "(" && tk[i + 2]?.typ === "text" && tk[i - 1]?.w !== "." && tk[i - 1]?.w !== "function") aus.push(wert(s.slice(tk[i + 2].a, tk[i + 2].e)));
  });
  lauf(js, tk);
  return aus;
}
/** Fixed texts of a page: text between tags and the attributes people see. */
function schluesselAusHtml(h) {
  const aus = [];
  const koerper = h.replace(/<script[\s\S]*?<\/script>/g, "").replace(/<style[\s\S]*?<\/style>/g, "").replace(/<!--[\s\S]*?-->/g, "");
  for (const m of koerper.matchAll(/\b(?:title|placeholder|aria-label)="([^"]+)"/g)) aus.push(entwerten(m[1]));
  for (const m of koerper.replace(/<title>[\s\S]*?<\/title>/, "").matchAll(/>([^<>]+)</g)) { const t = entwerten(m[1]).trim(); if (fuerMenschen(t)) aus.push(t.replace(/\s+/g, " ")); }
  return aus;
}
/** Texts the program itself hands to the windows: catalogue entries, progress lines, error messages.
 *  Rust placeholders ({}, {name}, {x:?}) become {0}, {1} … in their order. */
function schluesselAusRust(rs, datei) {
  const aus = [];
  const nimm = roh => {
    let nr = 0;
    const t = roh.replace(/\\n/g, "\n").replace(/\\"/g, '"').replace(/\{\{/g, "\u0001").replace(/\}\}/g, "\u0002")
      .replace(/\{[^{}]*\}/g, () => `{${nr++}}`).replace(/\u0001/g, "{").replace(/\u0002/g, "}");
    if (fuerMenschen(t.replace(/\{\d+\}/g, "")) && /[a-zäöüß]{3}/.test(t)) aus.push(t);
  };
  // the writer's status line: status(d, "…") and both arms of status(d, if x { "…" } else { "…" })
  for (const m of rs.matchAll(/\bstatus\(\s*\w+\s*,([^;]*);/g)) for (const t of m[1].matchAll(/"((?:[^"\\]|\\.)+)"/g)) nimm(t[1]);
  for (const m of rs.matchAll(/\b(?:melden|bail!|anyhow!|Err|context|with_context|fehler)\(\s*(?:\|\|\s*)?(?:&?format!\(\s*)?"((?:[^"\\]|\\.)*)"/g)) nimm(m[1]);
  return aus;
}
const RUST = ["app/src/main.rs", "app/src/aktuell.rs", "app/src/ende.rs", ...["regeln", "sichern", "katalog", "dienst", "einlesen", "modell", "fern", "helfer", "lernmodell", "client", "anbinden", "pfade", "server", "claude", "ki"].map(n => `kern/src/${n}.rs`)];
const entwerten = t => t.replace(/&amp;/g, "&").replace(/&lt;/g, "<").replace(/&gt;/g, ">").replace(/&quot;/g, '"').replace(/&nbsp;/g, "\u00a0");
const platzhalter = t => (t.match(/\{\d+\}/g) || []).sort().join("");

const [, , was, ...rest] = process.argv;
if (was === "einsetzen") {
  const probe = rest.includes("--probe");
  const liste = [];
  for (const d of SEITEN.filter(d => d !== "gemeinsam.js")) {
    const p = path.join(UI, d), s = fs.readFileSync(p, "utf8");
    const neu = einsetzen(s, liste, d);
    if (!probe && neu !== s) fs.writeFileSync(p, neu);
  }
  console.log(liste.join("\n"));
  console.log(`${liste.filter(z => z.startsWith("  TEXT")).length} Texte, ${liste.filter(z => z.startsWith("  LASSEN")).length} gelassen${probe ? " (Probe, nichts geändert)" : ""}`);
} else if (was === "sammeln") {
  const alle = [];
  for (const d of SEITEN) alle.push(...schluesselAus(fs.readFileSync(path.join(UI, d), "utf8")));
  for (const d of HTML) alle.push(...schluesselAusHtml(fs.readFileSync(path.join(UI, d), "utf8")));
  const vomProgramm = [];
  // log lines and answers meant for the assistant stay as they are
  const auslassen = new Set(JSON.parse(fs.readFileSync(path.join(ORT, "auslassen.json"), "utf8")));
  for (const d of RUST) vomProgramm.push(...schluesselAusRust(fs.readFileSync(path.join(WURZEL, d), "utf8"), path.basename(d)).filter(t => !auslassen.has(t)));
  const modelle = JSON.parse(fs.readFileSync(path.join(WURZEL, "listen", "modelle.json"), "utf8"));
  for (const m of [...modelle.suche, ...modelle.lernen]) vomProgramm.push(...[m.text, m.bauweise, m.sprache, m.antwort].filter(t => t && fuerMenschen(t) && /[a-zäöüß]{3}/.test(t)));
  alle.push(...vomProgramm);
  const zusatz = path.join(ORT, "zusatz.json");   // texts that come from the service and are shown as they are
  if (fs.existsSync(zusatz)) alle.push(...JSON.parse(fs.readFileSync(zusatz, "utf8")));
  // numbers stay: a text keeps its number for good, new ones get the next free one
  const p = path.join(ORT, "quelle.json");
  const alt = fs.existsSync(p) ? JSON.parse(fs.readFileSync(p, "utf8")) : {};
  const nr = new Map(Object.entries(alt).map(([n, t]) => [t, +n]));
  let frei = Math.max(0, ...nr.values()) + 1, neu = 0;
  const aus = {};
  for (const t of new Set(alle)) { if (!nr.has(t)) { nr.set(t, frei++); neu++; } aus[nr.get(t)] = t; }
  fs.mkdirSync(ORT, { recursive: true });
  fs.writeFileSync(p, JSON.stringify(aus, null, 0).replace(/","/g, '",\n"').replace(/^\{/, "{\n").replace(/\}$/, "\n}\n"));
  // texts of the program with placeholders are recognised by their shape (see TF in gemeinsam.js)
  fs.writeFileSync(path.join(ORT, "muster.json"), JSON.stringify([...new Set(vomProgramm)].filter(t => /\{\d+\}/.test(t)).map(t => nr.get(t)).sort((a, b) => a - b)));
  const weg = Object.keys(alt).filter(n => !(n in aus)).length;
  console.log(`${Object.keys(aus).length} Texte, ${neu} neu, ${weg} nicht mehr gebraucht, ${[...new Set(alle)].join("").length} Zeichen`);
} else if (was === "bauen") {
  const quelle = JSON.parse(fs.readFileSync(path.join(ORT, "quelle.json"), "utf8"));
  const nummern = Object.keys(quelle).map(Number).sort((a, b) => a - b);
  const ziel = path.join(UI, "sprachen");
  fs.mkdirSync(ziel, { recursive: true });
  fs.writeFileSync(path.join(ziel, "quelle.js"), "// Generated by werkzeug/sprache.mjs: the German texts, in the order of the translations.\nwindow.NG_QUELLE = " + JSON.stringify(nummern.map(n => quelle[n])) + ";\n"
    + "window.NG_MUSTER = " + JSON.stringify(JSON.parse(fs.readFileSync(path.join(ORT, "muster.json"), "utf8")).map(n => nummern.indexOf(n)).filter(i => i >= 0)) + ";\n");
  let fehler = 0;
  const namen = JSON.parse(fs.readFileSync(path.join(ORT, "sprachen.json"), "utf8"));
  for (const d of fs.readdirSync(ORT).filter(d => d.endsWith(".txt")).sort()) {
    const code = d.slice(0, -4);
    if (!namen[code]) { console.log(`${code}: steht nicht in sprachen.json`); fehler++; }
    const da = new Map();
    for (const z of fs.readFileSync(path.join(ORT, d), "utf8").split(/\r?\n/)) {
      if (!z.trim() || z.startsWith("#")) continue;
      // number, then a tab (spaces are accepted too), then the text
      const m = /^(\d+)[\t ]+(.*)$/.exec(z);
      const i = m ? 1 : -1;
      const n = m ? +m[1] : NaN, t = m ? m[2].replace(/\\n/g, "\n") : "";
      if (i < 0 || !Number.isInteger(n) || !(n in quelle)) { if (i < 0 || !Number.isInteger(n)) { console.log(`${code}: Zeile ohne Nummer: ${z.slice(0, 60)}`); fehler++; } continue; }
      if (platzhalter(t) !== platzhalter(quelle[n])) { console.log(`${code} ${n}: Platzhalter passen nicht: ${JSON.stringify(quelle[n])} -> ${JSON.stringify(t)}`); fehler++; continue; }
      da.set(n, t);
    }
    const fehlt = nummern.filter(n => !da.has(n));
    if (fehlt.length) console.log(`${code}: ${fehlt.length} fehlen (${fehlt.slice(0, 12).join(", ")}${fehlt.length > 12 ? " …" : ""})`);
    fs.writeFileSync(path.join(ziel, code + ".js"), `// Generated by werkzeug/sprache.mjs from werkzeug/sprachen/${d}\n(window.NG_SPRACHEN ||= {})[${JSON.stringify(code)}] = ` + JSON.stringify(nummern.map(n => da.get(n) ?? null)) + ";\n");
  }
  fs.writeFileSync(path.join(ziel, "seite.js"), "// Generated by werkzeug/sprache.mjs: runs once the tables are loaded.\nseiteUebersetzen();\n");
  fs.writeFileSync(path.join(ziel, "liste.js"), "// Generated by werkzeug/sprache.mjs: the languages there are, each in its own name.\nwindow.NG_SPRACHLISTE = " + JSON.stringify(namen) + ";\n");
  console.log(fehler ? `${fehler} Fehler` : "Sprachen gebaut.");
  process.exit(fehler ? 1 : 0);
} else {
  console.log("einsetzen [--probe] | sammeln | bauen");
}
