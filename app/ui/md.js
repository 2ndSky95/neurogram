// Small Markdown renderer for the reader (Obsidian flavour: [[links]], callouts, tasks, tags,
// $formulas$, frontmatter as properties). Builds DOM nodes; text is never parsed as HTML.
function mdRender(quelle, aufLink) {
  const wurzel = el("div");
  let text = quelle.replace(/\r\n?/g, "\n");
  // Frontmatter → properties box
  const fm = text.match(/^---\n([\s\S]*?)\n---\n/);
  if (fm) {
    text = text.slice(fm[0].length);
    const dl = el("dl.eigen");
    for (const z of fm[1].split("\n")) {
      const m = z.match(/^([\w äöüÄÖÜß-]+):\s*(.*)$/);
      if (m) dl.append(el("dt", { text: m[1] }), el("dd", { text: m[2].replace(/^["']|["']$/g, "") }));
    }
    if (dl.children.length) wurzel.append(dl);
  }
  const zeilen = text.split("\n");
  let i = 0;
  const leer = z => /^\s*$/.test(z);
  const blockStart = z => /^(#{1,6}\s|```|~~~|>|\s*[-*+]\s|\s*\d+[.)]\s|\|.*\||\$\$|---+\s*$|\*\*\*+\s*$)/.test(z);
  while (i < zeilen.length) {
    const z = zeilen[i];
    if (leer(z)) { i++; continue; }
    let m;
    if ((m = z.match(/^(#{1,6})\s+(.*)$/))) {
      wurzel.append(el("h" + Math.min(4, m[1].length), {}, ...inline(m[2], aufLink)));
      i++; continue;
    }
    if ((m = z.match(/^(```|~~~)\s*([\w+-]*)/))) {
      const zaun = m[1], code = [];
      i++;
      while (i < zeilen.length && !zeilen[i].startsWith(zaun)) code.push(zeilen[i++]);
      i++;
      const pre = el("pre", m[2] ? { "data-sprache": m[2] } : {}, el("code", { text: code.join("\n") }));
      wurzel.append(pre); continue;
    }
    if (/^\$\$/.test(z)) {
      const f = [z.replace(/^\$\$/, "")];
      i++;
      while (i < zeilen.length && !/\$\$\s*$/.test(zeilen[i])) f.push(zeilen[i++]);
      if (i < zeilen.length) f.push(zeilen[i++].replace(/\$\$\s*$/, ""));
      wurzel.append(el("div.formel.block", { text: f.join(" ").trim() })); continue;
    }
    if (/^(---+|\*\*\*+)\s*$/.test(z)) { wurzel.append(el("hr")); i++; continue; }
    if (/^>/.test(z)) {
      const q = [];
      while (i < zeilen.length && /^>/.test(zeilen[i])) q.push(zeilen[i++].replace(/^>\s?/, ""));
      const c = q[0] && q[0].match(/^\[!(\w+)\][-+]?\s*(.*)$/);
      if (c) {
        const box = el("div.callout");
        box.append(el("b.titel", { text: c[2] || c[1][0].toUpperCase() + c[1].slice(1) }));
        box.append(mdRender(q.slice(1).join("\n"), aufLink));
        wurzel.append(box);
      } else wurzel.append(el("blockquote", {}, mdRender(q.join("\n"), aufLink)));
      continue;
    }
    if (/^\|.*\|\s*$/.test(z) && i + 1 < zeilen.length && /^\|?\s*:?-{2,}/.test(zeilen[i + 1])) {
      const zellen = s => s.trim().replace(/^\||\|$/g, "").split(/(?<!\\)\|/).map(x => x.trim());
      const t = el("table.md"), kopf = el("tr");
      zellen(z).forEach(c => kopf.append(el("th", {}, ...inline(c, aufLink))));
      t.append(el("thead", {}, kopf));
      const rumpf = el("tbody");
      i += 2;
      while (i < zeilen.length && /^\|.*\|\s*$/.test(zeilen[i])) {
        const r = el("tr");
        zellen(zeilen[i++]).forEach(c => r.append(el("td", {}, ...inline(c, aufLink))));
        rumpf.append(r);
      }
      t.append(rumpf);
      wurzel.append(el("div", { style: "overflow:auto" }, t)); continue;
    }
    if (/^\s*([-*+]|\d+[.)])\s/.test(z)) {
      wurzel.append(mdListe(zeilen, () => i, n => (i = n), aufLink)); continue;
    }
    const p = [];
    while (i < zeilen.length && !leer(zeilen[i]) && !(p.length && blockStart(zeilen[i]))) p.push(zeilen[i++]);
    const absatz = el("p");
    p.forEach((t, k) => { if (k) absatz.append(el("br")); absatz.append(...inline(t, aufLink)); });
    wurzel.append(absatz);
  }
  return wurzel;
}

function mdListe(zeilen, lies, setze, aufLink) {
  let i = lies();
  const einzug = zeilen[i].match(/^\s*/)[0].length;
  const geordnet = /^\s*\d+[.)]/.test(zeilen[i]);
  const l = el(geordnet ? "ol" : "ul");
  while (i < zeilen.length) {
    const z = zeilen[i];
    const m = z.match(/^(\s*)([-*+]|\d+[.)])\s+(.*)$/);
    if (!m || m[1].length < einzug) break;
    if (m[1].length > einzug) {
      setze(i);
      const unter = mdListe(zeilen, lies, setze, aufLink);
      (l.lastChild || l).append(unter);
      i = lies(); continue;
    }
    const li = el("li");
    const t = m[3].match(/^\[([ xX])\]\s+(.*)$/);
    if (t) {
      li.className = "aufgabe";
      li.append(el("input", { type: "checkbox", disabled: true, checked: t[1] !== " " }), ...inline(t[2], aufLink));
    } else li.append(...inline(m[3], aufLink));
    l.append(li);
    i++;
    while (i < zeilen.length && /^\s+\S/.test(zeilen[i]) && !/^\s*([-*+]|\d+[.)])\s/.test(zeilen[i])) li.append(" ", ...inline(zeilen[i++].trim(), aufLink));
  }
  setze(i);
  return l;
}

/** Inline formatting → list of nodes. */
function inline(t, aufLink) {
  const aus = [];
  const re = /(`[^`]+`)|(\[\[[^\]]+\]\])|(\[[^\]]+\]\([^)]+\))|(\*\*[^*]+\*\*|__[^_]+__)|(\*[^*\s][^*]*\*|_[^_\s][^_]*_)|(~~[^~]+~~)|(==[^=]+==)|(\$[^$\s][^$]*\$)|((?:^|\s)#[\wäöüÄÖÜß/-]+)/g;
  let pos = 0, m;
  while ((m = re.exec(t))) {
    if (m.index > pos) aus.push(t.slice(pos, m.index));
    const s = m[0];
    if (m[1]) aus.push(el("code", { text: s.slice(1, -1) }));
    else if (m[2]) {
      const [ziel, name] = s.slice(2, -2).split("|");
      const z = ziel.split("#")[0].trim();
      const a = el("a.link", { text: (name || ziel).trim(), title: z });
      if (aufLink) a.onclick = () => aufLink(z); else a.classList.add("fehlt");
      aus.push(a);
    } else if (m[3]) {
      const mm = s.match(/^\[([^\]]+)\]\(([^)]+)\)$/);
      aus.push(el("a.link", { text: mm[1], title: mm[2] }));
    } else if (m[4]) aus.push(el("b", {}, ...inline(s.slice(2, -2), aufLink)));
    else if (m[5]) aus.push(el("i", {}, ...inline(s.slice(1, -1), aufLink)));
    else if (m[6]) aus.push(el("s", { text: s.slice(2, -2) }));
    else if (m[7]) aus.push(el("mark", { text: s.slice(2, -2) }));
    else if (m[8]) aus.push(el("span.formel", { text: s.slice(1, -1) }));
    else if (m[9]) {
      const vor = s.match(/^\s*/)[0];
      if (vor) aus.push(vor);
      aus.push(el("span.tagwort", { text: s.trim() }));
    }
    pos = m.index + s.length;
  }
  if (pos < t.length) aus.push(t.slice(pos));
  return aus;
}
