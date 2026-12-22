// Knowledge graph on a canvas: force layout, zoom (wheel), pan (drag background), drag nodes,
// hover shows neighbours, click opens. Used by the reader and by the graph window.
function netzZeichnen(cv, daten, opt = {}) {
  const ctx = cv.getContext("2d");
  const knoten = daten.knoten.map((k, i) => ({ ...k, i, x: Math.cos(i * 2.4) * (40 + i * 1.5), y: Math.sin(i * 2.4) * (40 + i * 1.5), vx: 0, vy: 0, grad: 0, nach: [] }));
  const nachId = new Map(knoten.map(k => [k.id, k]));
  const kanten = [];
  for (const [a, b] of daten.kanten) {
    const x = nachId.get(a), y = nachId.get(b);
    if (!x || !y) continue;
    kanten.push([x, y]);
    x.grad++; y.grad++; x.nach.push(y); y.nach.push(x);
  }
  farbenVerteilen(knoten.map(k => k.bereich));
  let nachNutzung = false;
  const radien = () => { for (const k of knoten) k.r = nachNutzung ? 2.5 + Math.min(14, Math.sqrt(k.genutzt || 0) * 2.2) : 3 + Math.sqrt(k.grad) * 1.7 + Math.min(4, Math.log1p(k.genutzt || 0)); };
  radien();
  let alpha = 1, skala = 1, tx = 0, ty = 0, ueber = null, gewaehlt = opt.gewaehlt ?? null, gezogen = null, aus = new Set(), bis = null;
  let breite = 0, hoehe = 0;
  // Draws only while something moves or the mouse is at work; stops for good once the canvas is gone.
  let tot = false, wach = 40;
  const ab = new AbortController();
  const hoer = (n, f) => addEventListener(n, f, { signal: ab.signal });
  const sichtbar = k => !aus.has(k.bereich) && (!bis || !k.datum || k.datum <= bis);
  /** The colours of the look: the note in focus, its links, other names, links at rest. */
  const toeneLesen = () => ({ stark: istHell() ? "#1a2027" : "#fff", akzent: lookFarbe("--acc"), grau: DESIGN === "neurogram" && !istHell() ? "#aab3bc" : lookFarbe("--dim"),
    linie: DESIGN !== "neurogram" ? lookFarbe("--bd2") : istHell() ? "rgba(22,32,44,.2)" : "rgba(255,255,255,.11)" });
  let toene = toeneLesen();
  hoer("thema", () => { toene = toeneLesen(); wach = 3; });

  function groesseAnpassen() {
    const r = cv.getBoundingClientRect(), d = devicePixelRatio || 1;
    breite = r.width; hoehe = r.height;
    cv.width = Math.max(1, r.width * d); cv.height = Math.max(1, r.height * d);
    ctx.setTransform(d, 0, 0, d, 0, 0);
  }
  function schritt() {
    const n = knoten.length;
    for (let a = 0; a < n; a++) {
      const p = knoten[a];
      if (!sichtbar(p)) continue;
      for (let b = a + 1; b < n; b++) {
        const q = knoten[b];
        if (!sichtbar(q)) continue;
        let dx = p.x - q.x, dy = p.y - q.y, d2 = dx * dx + dy * dy;
        if (d2 > 90000) continue;
        d2 = Math.max(d2, 25);
        const f = 900 / d2 * alpha;
        p.vx += dx * f / 10; p.vy += dy * f / 10; q.vx -= dx * f / 10; q.vy -= dy * f / 10;
      }
    }
    for (const [p, q] of kanten) {
      if (!sichtbar(p) || !sichtbar(q)) continue;
      const dx = q.x - p.x, dy = q.y - p.y, d = Math.hypot(dx, dy) || 1, f = (d - 60) / d * 0.04 * alpha;
      p.vx += dx * f; p.vy += dy * f; q.vx -= dx * f; q.vy -= dy * f;
    }
    for (const k of knoten) {
      if (k === gezogen) { k.vx = k.vy = 0; continue; }
      k.vx -= k.x * 0.012 * alpha; k.vy -= k.y * 0.012 * alpha;
      k.x += k.vx; k.y += k.vy; k.vx *= 0.55; k.vy *= 0.55;
    }
    alpha = Math.max(0, alpha * 0.985);
  }
  const bild = (x, y) => [(x - tx - breite / 2) / skala, (y - ty - hoehe / 2) / skala];
  function zeichnen() {
    ctx.clearRect(0, 0, breite, hoehe);
    ctx.save();
    ctx.translate(breite / 2 + tx, hoehe / 2 + ty);
    ctx.scale(skala, skala);
    const fokus = ueber || (gewaehlt != null ? nachId.get(gewaehlt) : null);
    const nah = fokus ? new Set([fokus, ...fokus.nach]) : null;
    const licht = istHell(), { stark, akzent, grau, linie } = toene;
    ctx.lineWidth = 1 / skala;
    for (const [p, q] of kanten) {
      if (!sichtbar(p) || !sichtbar(q)) continue;
      const hell = nah && nah.has(p) && nah.has(q) && (p === fokus || q === fokus);
      ctx.strokeStyle = licht ? (hell ? akzent : nah ? "rgba(22,32,44,.06)" : linie) : hell ? akzent : nah ? "rgba(255,255,255,.04)" : linie;
      ctx.beginPath(); ctx.moveTo(p.x, p.y); ctx.lineTo(q.x, q.y); ctx.stroke();
    }
    for (const k of knoten) {
      if (!sichtbar(k)) continue;
      const c = farbeBild(k.bereich);
      ctx.globalAlpha = nah && !nah.has(k) ? 0.2 : 1;
      ctx.fillStyle = c;
      ctx.shadowColor = c; ctx.shadowBlur = licht ? 0 : k === fokus ? 14 : 6;
      ctx.beginPath(); ctx.arc(k.x, k.y, k.r, 0, Math.PI * 2); ctx.fill();
      if (k === fokus) { ctx.strokeStyle = stark; ctx.lineWidth = 1.5 / skala; ctx.stroke(); ctx.lineWidth = 1 / skala; }
    }
    ctx.shadowBlur = 0;
    ctx.font = `${11 / skala}px "Segoe UI", system-ui, sans-serif`;
    ctx.textAlign = "center";
    for (const k of knoten) {
      if (!sichtbar(k)) continue;
      // the small neighbourhood view: with many neighbours only the note itself and the one under the mouse
      const zeigen = opt.klein && knoten.length > 9 ? (k === ueber || k.id === gewaehlt) : (nah && nah.has(k)) || (!nah && (k.r * skala > 7 || skala > 1.6));
      if (!zeigen) continue;
      ctx.globalAlpha = nah && !nah.has(k) ? 0.2 : 0.9;
      ctx.fillStyle = k === fokus ? stark : grau;
      ctx.fillText(k.name, k.x, k.y + k.r + 12 / skala);
    }
    ctx.globalAlpha = 1;
    ctx.restore();
  }
  function lauf() {
    if (tot || !cv.isConnected) { tot = true; ab.abort(); return; }
    if (alpha > 0.01 || gezogen) { schritt(); wach = 20; }
    if (wach > 0) { wach--; zeichnen(); }
    requestAnimationFrame(lauf);
  }
  function treffer(e) {
    const r = cv.getBoundingClientRect();
    const [x, y] = bild(e.clientX - r.left, e.clientY - r.top);
    let best = null, bd = Infinity;
    for (const k of knoten) {
      if (!sichtbar(k)) continue;
      const d = Math.hypot(k.x - x, k.y - y);
      if (d < Math.max(k.r + 3, 8 / skala) && d < bd) { best = k; bd = d; }
    }
    return best;
  }
  let druck = null;
  cv.onmousedown = e => {
    const k = treffer(e);
    druck = { x: e.clientX, y: e.clientY, tx, ty, k, bewegt: false };
    if (k) { gezogen = k; alpha = Math.max(alpha, 0.3); }
  };
  hoer("mousemove", e => {
    if (druck) {
      wach = 20;
      const dx = e.clientX - druck.x, dy = e.clientY - druck.y;
      if (Math.abs(dx) + Math.abs(dy) > 3) druck.bewegt = true;
      if (gezogen) {
        const r = cv.getBoundingClientRect();
        [gezogen.x, gezogen.y] = bild(e.clientX - r.left, e.clientY - r.top);
      } else { tx = druck.tx + dx; ty = druck.ty + dy; }
      return;
    }
    if (e.target !== cv) return;
    wach = 20;
    ueber = treffer(e);
    cv.style.cursor = ueber ? "pointer" : "grab";
    if (opt.beiUeber) opt.beiUeber(ueber);
  });
  hoer("mouseup", () => {
    wach = 20;
    if (druck && !druck.bewegt && druck.k && opt.beiKlick) { gewaehlt = druck.k.id; opt.beiKlick(druck.k); }
    druck = null; gezogen = null;
  });
  cv.onmouseleave = () => { wach = 20; ueber = null; if (opt.beiUeber) opt.beiUeber(null); };
  cv.onwheel = e => {
    e.preventDefault();
    wach = 20;
    const r = cv.getBoundingClientRect(), mx = e.clientX - r.left - breite / 2, my = e.clientY - r.top - hoehe / 2;
    const f = Math.exp(-e.deltaY * 0.0015), neu = Math.min(6, Math.max(0.15, skala * f));
    tx = mx - (mx - tx) * neu / skala; ty = my - (my - ty) * neu / skala; skala = neu;
  };
  new ResizeObserver(() => { wach = 20; groesseAnpassen(); }).observe(cv);
  groesseAnpassen();
  for (let t = 0; t < 120; t++) schritt();
  // Fit the first layout into view.
  const sb = knoten.filter(sichtbar);
  if (sb.length) {
    const xs = sb.map(k => k.x), ys = sb.map(k => k.y);
    const w = Math.max(...xs) - Math.min(...xs) + 80, h = Math.max(...ys) - Math.min(...ys) + 80;
    skala = Math.min(2, Math.max(0.2, Math.min(breite / w, hoehe / h)));
  }
  lauf();
  return {
    ende() { tot = true; ab.abort(); },
    waehlen(id) { wach = 20; gewaehlt = id; const k = nachId.get(id); if (k) { tx = -k.x * skala; ty = -k.y * skala; } },
    filter(menge) { wach = 20; aus = menge; alpha = Math.max(alpha, 0.4); },
    bis(d) { bis = d; alpha = Math.max(alpha, 0.25); },
    zahl() { return knoten.filter(sichtbar).length; },
    kantenZahl() { return kanten.filter(([p, q]) => sichtbar(p) && sichtbar(q)).length; },
    mitte() { wach = 20; tx = ty = 0; },
    nutzung(an) { wach = 20; nachNutzung = an; radien(); },
  };
}

/** Graph data from grafik_daten → nodes with area and date. */
function netzDaten(roh) {
  return {
    knoten: roh.knoten.map(k => ({ id: k.id, name: k.name, quelle: k.quelle, bereich: bereichVon(k.pfad), datum: (k.datum || "").slice(0, 10), genutzt: k.genutzt })),
    kanten: roh.kanten.map(k => [k.von, k.nach]),
  };
}
