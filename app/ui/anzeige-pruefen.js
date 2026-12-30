// Layout check for the preview (never loaded by the program itself): walks every page of the
// settings window and reports text that is squeezed, cut off or pushed out of its card.
// Use it in the preview with ?voll (every row in its fullest state), at several window sizes
// and in long languages (?voll&sprache=ru):
//   await import("./anzeige-pruefen.js"); await anzeigePruefen()
// Returns a list of problems; empty means clean.
window.anzeigePruefen = async function () {
  const warte = ms => new Promise(r => setTimeout(r, ms));
  const sichtbar = e => { const r = e.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(e).visibility !== "hidden"; };
  const kurz = e => (e.textContent || "").trim().replace(/\s+/g, " ").slice(0, 46);
  const funde = [];
  const melde = (seite, art, e, mehr) => funde.push(`${seite}: ${art} – „${kurz(e)}“ ${mehr || ""}`.trim());
  // lines of text actually drawn (a table cell is as tall as its row, so its box height says nothing)
  const zeilen = e => {
    const tops = [], gang = document.createTreeWalker(e, NodeFilter.SHOW_TEXT), r = document.createRange();
    for (let n = gang.nextNode(); n; n = gang.nextNode()) {
      if (!n.textContent.trim()) continue;
      r.selectNodeContents(n);
      for (const x of r.getClientRects()) if (x.width > 1 && x.height > 1) tops.push(x.top);
    }
    if (tops.length) {
      tops.sort((a, b) => a - b);
      const abstand = parseFloat(getComputedStyle(e).fontSize) * 0.6;
      let n = 1; for (let i = 1; i < tops.length; i++) if (tops[i] - tops[i - 1] > abstand) n++;
      return n;
    }
    const h = parseFloat(getComputedStyle(e).lineHeight) || parseFloat(getComputedStyle(e).fontSize) * 1.4;
    return Math.round(e.getBoundingClientRect().height / h);
  };
  const pruefe = (seite, haupt) => {
    const rand = haupt.getBoundingClientRect();
    // 1. a row of text and controls: the text keeps a readable column
    for (const o of haupt.querySelectorAll(".opt")) {
      const t = o.querySelector(".ot"), s = o.querySelector(".steuer");
      if (!t || !sichtbar(t)) continue;
      const b = t.getBoundingClientRect().width;
      if (b < 200) melde(seite, "Text gequetscht", t, `(Spalte ${Math.round(b)} px)`);
      const lang = t.querySelector("span");
      const neben = s && sichtbar(s) && s.children.length && s.getBoundingClientRect().top < t.getBoundingClientRect().bottom - 4 && s.getBoundingClientRect().left > t.getBoundingClientRect().left + 40;
      if (lang && neben && zeilen(lang) > 4) melde(seite, "zu viele Zeilen neben Knöpfen", t, `(${zeilen(lang)} Zeilen)`);
    }
    // 2. any longer text anywhere: not broken into a column of single words
    for (const e of haupt.querySelectorAll("span, p, b, strong, label, li, td, th, div, h1, h2, h3, h4, small, em, a, summary, dt, dd, figcaption, legend")) {
      // font-size 0 hides a label on purpose (legends in a small window)
      if (!sichtbar(e) || e.closest("svg") || parseFloat(getComputedStyle(e).fontSize) < 1) continue;
      const eigen = [...e.childNodes].filter(n => n.nodeType === 3).map(n => n.textContent.trim()).join(" ");
      const r = e.getBoundingClientRect();
      // a short text broken into one word per line (a title in a column that is far too narrow)
      if (eigen.length >= 12 && /\s/.test(eigen) && r.width < 110 && zeilen(e) >= 3 && eigen.length / zeilen(e) < 12) melde(seite, "ein Wort je Zeile", e, `(${Math.round(r.width)} px, ${zeilen(e)} Zeilen)`);
      if (eigen.length < 30) continue;
      if (r.width < 130 && zeilen(e) > 4) melde(seite, "Text in schmaler Spalte", e, `(${Math.round(r.width)} px, ${zeilen(e)} Zeilen)`);
    }
    // 3. controls and labels: nothing cut off, nothing outside the page
    for (const e of haupt.querySelectorAll("button, select, input, label, .btn, .seg, b, .zustand, th")) {
      if (!sichtbar(e)) continue;
      const r = e.getBoundingClientRect(), st = getComputedStyle(e);
      if (r.right > rand.right + 1 || r.left < rand.left - 1) { if (!e.closest("[data-rollt]")) melde(seite, "ragt aus der Seite", e, `(${Math.round(r.right - rand.right)} px)`); }
      if (e.scrollWidth > e.clientWidth + 1 && st.overflowX !== "visible" && st.textOverflow !== "ellipsis" && !/input|select/i.test(e.tagName) && kurz(e)) melde(seite, "abgeschnitten", e, `(${e.scrollWidth - e.clientWidth} px fehlen)`);
      if (/button/i.test(e.tagName) && kurz(e) && zeilen(e) > 2 && r.width < 120) melde(seite, "Knopf-Text umbrochen", e, `(${Math.round(r.width)} px)`);
    }
    // 4. a card stretched by a much taller neighbour in its grid row stands there half empty
    for (const o of haupt.querySelectorAll(".zellen > .opt, .kacheln > *, .karten > *")) {
      if (!sichtbar(o)) continue;
      const r = o.getBoundingClientRect();
      let unten = r.top;
      for (const k of o.children) if (sichtbar(k)) unten = Math.max(unten, k.getBoundingClientRect().bottom);
      let oben = r.bottom;
      for (const k of o.children) if (sichtbar(k)) oben = Math.min(oben, k.getBoundingClientRect().top);
      const leer = r.height - (unten - oben);
      // a row of tiles is as tall as its tallest tile, which is fine; a card that is mostly air is not
      // a cell inside a panel has no frame of its own: there only a big hole counts, and not in the last cell, which fills up its column
      const zelle = o.matches(".zellen > .opt");
      if (zelle && !o.nextElementSibling) continue;
      if (leer > (zelle ? 120 : 64) && leer > r.height * 0.55) melde(seite, "Karte halb leer", o, `(${Math.round(leer)} px frei)`);
    }
    // 5. a grid: neighbours share top and height, and every row reaches the end of the grid (no holes)
    for (const g of haupt.querySelectorAll(".raster, .zellen, .gruppen")) {
      if (!sichtbar(g)) continue;
      const gr = g.getBoundingClientRect(), reihen = new Map();
      for (const k of g.children) if (sichtbar(k)) { const r = k.getBoundingClientRect(), o = Math.round(r.top); reihen.set(o, [...(reihen.get(o) || []), [k, r]]); }
      for (const r of reihen.values()) {
        const hoehen = r.map(x => x[1].height);
        if (Math.max(...hoehen) - Math.min(...hoehen) > 1.5) melde(seite, "Nachbarn verschieden hoch", r[0][0], `(${hoehen.map(Math.round).join(" / ")} px)`);
        const frei = gr.width - (Math.max(...r.map(x => x[1].right)) - Math.min(...r.map(x => x[1].left)));
        if (frei > 4) melde(seite, "Lücke in der Reihe", r.at(-1)[0], `(${Math.round(frei)} px frei)`);
      }
    }
    // 6. the page itself must not scroll sideways
    for (const h of [haupt, ...haupt.querySelectorAll(".bereich")]) if (h.scrollWidth > h.clientWidth + 1) funde.push(`${seite}: Seite läuft seitlich über (${h.scrollWidth - h.clientWidth} px)`);
  };
  const assistent = document.querySelector("#assistent");
  // the window decides after its first answers whether it shows the assistant or the settings: wait for that
  const hauptfenster = document.querySelector("#haupt");
  for (let i = 0; i < 80 && assistent && hauptfenster && assistent.hidden && hauptfenster.hidden; i++) await warte(100);
  const knoepfe = [...document.querySelectorAll("#nav button[data-b]")];
  if (assistent && !assistent.hidden) {
    // first setup: every step of the assistant
    const n = document.querySelectorAll("#schrittliste li").length;
    for (let i = 0; i < n; i++) { zeige(i); await warte(300); pruefe("Assistent " + (i + 1), document.querySelector("#a-seiten")); }
    pruefe("Assistent Rand", assistent);
  } else if (knoepfe.length) {
    // settings: every page
    const haupt = document.querySelector("#bereiche");
    for (const k of knoepfe) {
      await zeigeBereich(k.dataset.b);
      await warte(350);
      pruefe(k.dataset.b, haupt);
      // folded parts (details) hide rows: open them and look again
      const zu = [...haupt.querySelectorAll("details:not([open])")];
      if (zu.length) { zu.forEach(d => (d.open = true)); await warte(120); pruefe(k.dataset.b + " (aufgeklappt)", haupt); }
    }
  } else {
    // any other window (reader): what it shows right now
    await warte(600);
    pruefe(document.title || location.pathname, document.body);
  }
  return [...new Set(funde)];
};

// The whole matrix in one go: every language given, each in several window sizes, in hidden frames.
//   await anzeigeMatrix()                       all languages, all sizes (takes a few minutes)
//   await anzeigeMatrix(["de", "ru"], [[660, 560]])
// Returns { "ru 660x560": [problems] } for the combinations that have any; {} means clean.
// ziele: which windows, as [file, hash] – default the settings, the first-setup assistant and the reader.
window.anzeigeMatrix = async function (sprachen, groessen, ziele) {
  ziele = ziele || [["", ""], ["", "#neu"], ["reader.html", ""]];
  sprachen = sprachen || ["de", "en", "fr", "es", "it", "pt-BR", "nl", "pl", "cs", "sv", "da", "nb", "fi", "tr", "ru", "uk", "el", "hu", "ro", "ja", "ko", "zh-CN", "zh-TW", "id", "vi", "hi", "ar"];
  groessen = groessen || [[3840, 2100], [2560, 1370], [1920, 1040], [1600, 900], [1240, 760], [1040, 700], [900, 650], [780, 600], [660, 560], [640, 440]];
  const aus = {};
  // the frames must see the files as they are now, not an earlier copy the browser kept
  const dateien = [...document.querySelectorAll("script[src], link[rel=stylesheet]")].map(e => e.src || e.href).filter(Boolean);
  await Promise.all(dateien.map(d => fetch(d, { cache: "reload" }).catch(() => {})));
  const frisch = Date.now();
  for (const sp of sprachen) {
    for (const [datei, anker] of ziele) await Promise.all(groessen.map(([b, h]) => new Promise(fertig => {
      const name = `${sp} ${b}x${h}${datei || anker ? " " + (datei || anker) : ""}`;
      const f = document.createElement("iframe");
      f.style.cssText = `position:fixed; left:-20000px; top:0; width:${b}px; height:${h}px; border:0`;
      f.src = `${datei || location.pathname}?voll&eigen&sprache=${sp}&t=${frisch}${anker}`;
      f.onload = async () => {
        try {
          await new Promise(r => setTimeout(r, 900));
          const s = f.contentDocument.createElement("script");
          s.src = "anzeige-pruefen.js?t=" + frisch;
          await new Promise((ok, nein) => { s.onload = ok; s.onerror = nein; f.contentDocument.head.append(s); });
          const funde = await f.contentWindow.anzeigePruefen();
          if (funde.length) aus[name] = funde;
        } catch (e) { aus[name] = ["Prüfung gescheitert: " + e]; }
        f.remove(); fertig();
      };
      document.body.append(f);
    })));
  }
  return aus;
};
