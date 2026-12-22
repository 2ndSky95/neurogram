// Graph window: nothing but the network. Every note is a neuron; new knowledge grows in,
// every search fires the neurons it handed to Claude. Also runs as live desktop wallpaper.
(async () => {
  // Two renderers in one page. Window: every frame, with hover text and input. Wallpaper (?wand):
  // a transparent window behind the desktop icons, 30 frames while something happens and a
  // still picture at rest, so it costs nothing while the memory is quiet.
  const WAND = new URLSearchParams(location.search).has("wand") ? await invoke("hintergrund_bild").catch(() => ({ schirme: [] })) : null;
  const cv = $("#netz"), ctx0 = cv.getContext("2d");
  let ctx = ctx0;
  if (WAND) document.body.classList.add("wand");
  if (DRIN) $("#zieh")?.remove();
  // Display options. The window and the wallpaper share one set as long as "same as the window"
  // is on (the default); set apart, the wallpaper keeps its own. Only what the user changed is
  // stored. Changes travel between the windows through the storage event.
  const STANDARD = { deck: 100, hell: 100, punkt: 100, linie: 100, magnet: true, namen: 0, pfeile: false,
    form: "auto", weite: 85, drehen: false, mitte: 100, abstand: 100, zug: 100, laenge: 100,
    farbe: "bereich", ton: 190, ruhe: "gleich" };
  const FORMEN = ["wolke", "kreis", "weit", "gehirn"];
  const OPT = { ...STANDARD };
  const gleich = () => localStorage.grafik_gleich !== "0";
  const optRoh = ort => { try { const o = JSON.parse(localStorage[ort] || "{}"); return o && typeof o === "object" ? o : {}; } catch { return {}; } };
  function optLaden() {
    Object.assign(OPT, STANDARD, optRoh(WAND && !gleich() ? "grafik_opt_wand" : "grafik_opt"));
    // a broken stored value must never reach the drawing code as "not a number"
    for (const k in STANDARD) {
      if (typeof STANDARD[k] === "number") OPT[k] = Number.isFinite(+OPT[k]) ? +OPT[k] : STANDARD[k];
      else if (typeof OPT[k] !== typeof STANDARD[k]) OPT[k] = STANDARD[k];
    }
  }
  optLaden();
  // "auto": the window shows a cloud, the wallpaper spreads over the screens
  const formJetzt = () => FORMEN.includes(OPT.form) ? OPT.form : WAND ? "weit" : "wolke";
  let optNr = 0;
  let B = 0, H = 0, D = 1, skala = 1, tx = 0, ty = 0, alpha = 0, jetzt = performance.now(), zuletztBild = 0, schritte = 1, wach = 0, wachBis = -1e9, luft = 0;
  const knoten = new Map();
  const kanten = new Map();
  const pulse = [];
  let ueber = null, gewaehlt = null, gezogen = null, druck = null, zug = null, gewichte = null;
  let namen = null, namenVon = null;
  let erster = true, aufgebaut = false, schleier = null, dimm = 0, streck = 1;

  // ---------- colours: one soft hue per area ----------
  const TOENE = [192, 262, 160, 218, 300, 34, 140, 238, 338, 176, 52, 280];
  const toene = new Map();   // area -> its running number
  const nrVon = b => { if (!toene.has(b)) toene.set(b, toene.size); return toene.get(b); };
  // Colour schemes: one hue per area, or every area as a shade around one hue (the accent colour
  // of the system, its opposite, or a hue of your own), or nearly colourless. The accent colour
  // follows the desktop picture when the system picks it, so the network suits the picture
  // without ever reading it.
  let akzentTon = 200, LICHT = !WAND && istHell(), tief = lookFarbe("--tief");
  const NAH = [0, 14, -14, 27, -27, 40, -40];
  function tonNr(i) {
    const basis = OPT.farbe === "eigen" ? OPT.ton : OPT.farbe === "akzent" ? akzentTon : OPT.farbe === "gegen" ? akzentTon + 180 : OPT.farbe === "silber" ? 212 : null;
    return basis == null ? TOENE[i % TOENE.length] : ((basis + NAH[i % NAH.length]) % 360 + 360) % 360;
  }
  const tonVon = b => tonNr(nrVon(b));
  const satt = () => OPT.farbe === "silber" ? 0.14 : 1;
  // On the dark ground colours are light that adds up; on light paper the same hue is ink.
  const fb = (h, s, l, a = 1) => LICHT ? `hsla(${h},${s * satt() * 0.82}%,${Math.max(8, Math.min(60, l * 0.6 - 6))}%,${a})` : `hsla(${h},${s * satt()}%,${l}%,${a})`;
  const misch = () => LICHT ? "source-over" : "lighter";
  const faserFarbe = a => LICHT ? `rgba(46,66,94,${Math.min(1, a * 2.6)})` : OPT.farbe === "bereich" ? `rgba(140,175,215,${a})` : `hsla(${tonNr(0)},${50 * satt()}%,74%,${a})`;
  const sprites = new Map();
  function sprite(h, weiss = false) {
    const key = weiss ? "w" + h : h;
    if (sprites.has(key)) return sprites.get(key);
    const s = document.createElement("canvas");
    s.width = s.height = 96;
    const g = s.getContext("2d"), r = g.createRadialGradient(48, 48, 0, 48, 48, 48);
    const f = (l, a) => LICHT ? `hsla(${h},${(weiss ? 88 : 72) * satt()}%,${(weiss ? 24 : 36) + (94 - l) * 0.3}%,${a})`
      : weiss ? `hsla(${h},${45 * satt()}%,${Math.min(100, l + 14)}%,${a})` : `hsla(${h},${95 * satt()}%,${l}%,${a})`;
    r.addColorStop(0, f(94, 1));
    r.addColorStop(0.1, f(78, 0.95));
    r.addColorStop(0.2, f(64, 0.5));
    r.addColorStop(0.42, f(58, 0.12));
    r.addColorStop(0.7, f(55, 0.03));
    r.addColorStop(1, f(55, 0));
    g.fillStyle = r;
    g.fillRect(0, 0, 96, 96);
    sprites.set(key, s);
    return s;
  }

  // A neuron like on the icon: an irregular blob with a few short dendrites, drawn once per node.
  function klecks(n) {
    if (n.kl) return n.kl;
    const c = document.createElement("canvas");
    const S = n.r > 5 ? 128 : 64;        // thousands of neurons: small ones get a small canvas
    c.width = c.height = S;
    const g = c.getContext("2d"), M = S / 2, R = S * 20 / 128;
    const z = k => zufall(n.id, 20 + k);
    g.lineCap = "round";
    const aeste = 0;   // clean blobs: no little branches or dots around them
    for (let a = 0; a < aeste; a++) {
      const w = z(1 + a) * Math.PI * 2, L = R * (0.7 + z(5 + a) * 0.7), bieg = (z(9 + a) - 0.5) * 0.9;
      let px = M + Math.cos(w) * R * 0.6, py = M + Math.sin(w) * R * 0.6;
      for (let i = 1; i <= 12; i++) {
        const t = i / 12, ww = w + bieg * t;
        const qx = M + Math.cos(ww) * (R * 0.6 + L * t), qy = M + Math.sin(ww) * (R * 0.6 + L * t);
        g.strokeStyle = fb(n.h, 90, 68, 0.6 - 0.45 * t);
        g.lineWidth = R * (0.3 - 0.25 * t);
        g.beginPath(); g.moveTo(px, py); g.lineTo(qx, qy); g.stroke();
        px = qx; py = qy;
      }
      if (z(13 + a) < 0.5) { g.fillStyle = fb(n.h, 90, 72, .5); g.beginPath(); g.arc(px, py, R * 0.13, 0, 7); g.fill(); }
    }
    const zahl = 11, pk = [];
    for (let i = 0; i < zahl; i++) {
      const w = i / zahl * Math.PI * 2, rr = R * (0.74 + 0.48 * z(30 + i));
      pk.push([M + Math.cos(w) * rr, M + Math.sin(w) * rr]);
    }
    g.beginPath();
    for (let i = 0; i <= zahl; i++) {
      const a = pk[i % zahl], b = pk[(i + 1) % zahl], mx = (a[0] + b[0]) / 2, my = (a[1] + b[1]) / 2;
      if (i === 0) g.moveTo(mx, my); else g.quadraticCurveTo(a[0], a[1], mx, my);
    }
    g.closePath();
    g.fillStyle = fb(n.h, 88, 66);
    g.fill();
    const kern = g.createRadialGradient(M - R * 0.15, M - R * 0.15, 0, M, M, R * 0.85);
    kern.addColorStop(0, LICHT ? fb(n.h, 70, 100, .9) : "rgba(255,255,255,.95)");
    kern.addColorStop(0.45, fb(n.h, 60, 90, .7));
    kern.addColorStop(1, fb(n.h, 90, 70, 0));
    g.fillStyle = kern; g.fill();
    n.kl = c;
    return c;
  }

  // ---------- helpers ----------
  const klemm = (x, a = 0, b = 1) => Math.max(a, Math.min(b, x));
  const sanft = p => 1 - (1 - p) ** 3; // no overshoot: everything settles slowly
  const glatt = rate => 1 - (1 - rate) ** schritte;
  const zufall = (a, b) => { const x = Math.sin(a * 12.9898 + b * 78.233) * 43758.5453; return x - Math.floor(x); };
  const lebt = n => !n.tod && jetzt >= n.geburt;
  const schluessel = (a, b) => a.id < b.id ? `${a.id}-${b.id}` : `${b.id}-${a.id}`;

  function mitteVon(bereich) {
    let x = 0, y = 0, z = 0;
    for (const n of knoten.values()) if (n.bereich === bereich && !n.tod) { x += n.x; y += n.y; z++; }
    if (z) return { x: x / z, y: y / z };
    const w = TOENE[nrVon(bereich) % TOENE.length] / 360 * Math.PI * 2, r = 140 + 60 * Math.sqrt(toene.size);
    return { x: Math.cos(w) * r * streck, y: Math.sin(w) * r };
  }
  // chats are grouped by their topic folder, everything else by its vault area
  const bereichG = p => { const m = /^claude\.ai Export\/Chats\/([^/]+)\//.exec(p); return m ? T("Chat") + " " + m[1] : bereichVon(p); };
  function knotenNeu(k, geburt, nahe) {
    const bereich = bereichG(k.pfad || "");
    const m = nahe || mitteVon(bereich);
    const x = m.x + (Math.random() - 0.5) * 40, y = m.y + (Math.random() - 0.5) * 40;
    const n = {
      id: k.id, name: k.name, quelle: k.quelle, pfad: k.pfad || "", bereich, h: tonVon(bereich), zuletzt: k.zuletzt || null, laenge: k.laenge || 0, genutzt: k.genutzt || 0, teile: k.teile || 0, q: 1 + Math.sqrt(k.teile || 0) * 0.3,
      x, y, vx: 0, vy: 0, sx: x, sy: y, svx: 0, svy: 0,
      r: 2.4, nach: new Set(), geburt, feuer: -1e9, glimm: -1e9, tod: 0, phase: Math.random() * 6.3, schild: -1e9,
      hv: 0, sv: 1, lv: 0, wx: 0, wy: 0, lupe: 0,
    };
    knoten.set(n.id, n);
    return n;
  }
  function kanteNeu(a, b, geburt) {
    const key = schluessel(a, b);
    if (kanten.has(key) || a === b) return null;
    const k = { a, b, key, geburt, von: a, biege: zufall(a.id, b.id) * 2 - 1 };
    kanten.set(key, k);
    a.nach.add(b); b.nach.add(a);
    return k;
  }
  // Size tells weight: short notes small, long or well-linked notes bigger, often used a bit
  // bigger again, Start the biggest.
  // the more neurons, the finer each one: thousands stay a network, not a white blob
  let fein = 1, nachRang = [];
  function radien() {
    fein = klemm(Math.sqrt(160 / Math.max(1, knoten.size)), 0.38, 1);
    // "Often used" counts up for ever. Measured against the most used note it stays a difference
    // between notes; taken as it is, every neuron swelled and the whole network grew brighter
    // the longer the memory was in use.
    let gMax = 1;
    for (const n of knoten.values()) if (n.genutzt > gMax) gMax = n.genutzt;
    const oftF = Math.min(0.65, 2.3 / Math.log1p(gMax));
    const roh = [];
    for (const n of knoten.values()) {
      const text = Math.log2(1 + n.laenge / 400) * 0.9;            // ~0 tiny, ~3 for 4000 chars
      const enden = Math.sqrt(n.nach.size) * 0.9;
      const oft = Math.log1p(Math.max(0, n.genutzt)) * oftF;
      n.r0 = Math.min(16, 1.3 + 1.3 * text + 1.2 * enden + 1.4 * oft);
      roh.push(n.r0);
    }
    // the same guard for ever longer notes and ever more links: the typical neuron keeps its size
    roh.sort((a, b) => a - b);
    const mass = klemm(7.5 / (roh[roh.length >> 1] || 1), 0.5, 1) * fein * OPT.punkt / 100;
    for (const n of knoten.values()) {
      n.r = n.r0 * mass;
      if (n === wurzel) n.r = Math.max(n.r, 15 * fein * OPT.punkt / 100);
    }
    nachRang = [...knoten.values()].sort((a, b) => b.r - a.r);
  }

  // Quadratic curve of an edge (shown positions), oriented from `von`.
  function kurve(k, von = k.a) {
    const p = von, q = von === k.a ? k.b : k.a;
    const mx = (k.a.sx + k.b.sx) / 2, my = (k.a.sy + k.b.sy) / 2, dx = k.b.sx - k.a.sx, dy = k.b.sy - k.a.sy;
    return [p.sx, p.sy, mx - dy * 0.07 * k.biege + 2 * (k.bx || 0), my + dx * 0.07 * k.biege + 2 * (k.by || 0), q.sx, q.sy];
  }
  const punkt = (c, u) => {
    const v = 1 - u;
    return [v * v * c[0] + 2 * v * u * c[2] + u * u * c[4], v * v * c[1] + 2 * v * u * c[3] + u * u * c[5]];
  };

  // ---------- layout (rest positions; what you see springs towards them) ----------
  function schritt() {
    const arr = [...knoten.values()].filter(n => !n.tod);
    const mit = new Map();
    for (const n of arr) { const m = mit.get(n.bereich) || { x: 0, y: 0, z: 0 }; m.x += n.x; m.y += n.y; m.z++; mit.set(n.bereich, m); }
    for (let i = 0; i < arr.length; i++) {
      const p = arr[i];
      for (let j = i + 1; j < arr.length; j++) {
        const q = arr[j];
        let dx = p.x - q.x, dy = p.y - q.y, d2 = dx * dx + dy * dy;
        if (d2 > 140000) continue;
        d2 = Math.max(d2, 30);
        const f = 1500 / d2 * alpha / 10;
        p.vx += dx * f; p.vy += dy * f; q.vx -= dx * f; q.vy -= dy * f;
      }
    }
    for (const k of kanten.values()) {
      if (k.a.tod || k.b.tod) continue;
      const dx = k.b.x - k.a.x, dy = k.b.y - k.a.y, d = Math.hypot(dx, dy) || 1;
      const f = (d - 42 - k.a.r - k.b.r) / d * 0.035 * alpha;
      k.a.vx += dx * f; k.a.vy += dy * f; k.b.vx -= dx * f; k.b.vy -= dy * f;
    }
    const gx = 0.003 / (streck * streck);
    for (const n of arr) {
      const m = mit.get(n.bereich);
      n.vx += (m.x / m.z - n.x) * 0.006 * alpha - n.x * gx * alpha;
      n.vy += (m.y / m.z - n.y) * 0.006 * alpha - n.y * 0.003 * alpha;
      n.x += n.vx; n.y += n.vy; n.vx *= 0.58; n.vy *= 0.58;
    }
    alpha = Math.max(0, alpha * 0.988);
  }
  function einpassen() {
    const arr = [...knoten.values()].filter(n => !n.tod);
    if (!arr.length) return;
    const xs = arr.map(n => n.x), ys = arr.map(n => n.y);
    const x0 = Math.min(...xs), x1 = Math.max(...xs), y0 = Math.min(...ys), y1 = Math.max(...ys);
    const rand = WAND ? 0.86 : 1;
    skala = klemm(Math.min(B * rand / (x1 - x0 + 120), H * rand / (y1 - y0 + 120)), 0.15, 2.2);
    tx = -(x0 + x1) / 2 * skala; ty = -(y0 + y1) / 2 * skala;
  }
  // Shown positions follow the rest positions with a soft spring; dragging bends the neighbourhood.
  // Mouse feel. Neurons near the pointer lean towards it a tiny bit and swell as if closer (a
  // soft magnet, a hint of depth). Stroking across connections sends ripples through them like
  // through water, while the neurons themselves stay where they are.
  let maus = null, mausAlt = null, halt = null, glueZeit = 0;
  const glueht = new Set();
  // the wallpaper sits behind everything all day: keep it much calmer than the window
  // (and brighter or dimmer while nobody is at the PC, if the user wants that)
  let HELL = 1, ruheF = 1, ruheZiel = 1;
  const hellSetzen = () => { HELL = (WAND ? 0.55 : 1) * klemm(OPT.hell / 100, 0.2, 2) * ruheF; };
  hellSetzen();
  const gebogen = new Set();
  // bent connections glide slowly towards their bend while the pointer is near, and back
  // to their rest shape once it has gone further away
  function biegen() {
    for (const k of gebogen) {
      if (maus) {
        const mx = (k.a.sx + k.b.sx) / 2, my = (k.a.sy + k.b.sy) / 2, half = Math.hypot(k.b.sx - k.a.sx, k.b.sy - k.a.sy) / 2;
        if (Math.hypot(maus.x - mx, maus.y - my) > half + 70 / skala) { k.zx *= 1 - glatt(0.02); k.zy *= 1 - glatt(0.02); }
      } else { k.zx *= 1 - glatt(0.02); k.zy *= 1 - glatt(0.02); }
      k.bx = (k.bx || 0) + (k.zx - (k.bx || 0)) * glatt(0.04);
      k.by = (k.by || 0) + (k.zy - (k.by || 0)) * glatt(0.04);
      if (Math.abs(k.bx) + Math.abs(k.by) + Math.abs(k.zx) + Math.abs(k.zy) < 0.02 / skala) { k.bx = k.by = k.zx = k.zy = 0; gebogen.delete(k); }
    }
  }
  const wellen = [];
  function wind(x, y) {
    const t = performance.now();
    maus = { x, y, t };
    if (mausAlt && t - mausAlt.t < 300) {
      const dx = x - mausAlt.x, dy = y - mausAlt.y, l = Math.hypot(dx, dy), schritt = 22 / skala;
      if (l * skala > 1) {
        // a stroke across a connection bows the whole connection a little in the stroke's
        // direction; its neurons stay put
        const R = 18 / skala, m = 10 / skala;
        for (const k of kanten.values()) {
          if (k.a.tod || k.b.tod) continue;
          const ax = k.a.sx, ay = k.a.sy, bx = k.b.sx, by = k.b.sy;
          if (x < Math.min(ax, bx) - R || x > Math.max(ax, bx) + R || y < Math.min(ay, by) - R || y > Math.max(ay, by) + R) continue;
          const ux = bx - ax, uy = by - ay, uu = ux * ux + uy * uy || 1;
          const tt = klemm(((x - ax) * ux + (y - ay) * uy) / uu, 0.1, 0.9);
          const d = Math.hypot(ax + ux * tt - x, ay + uy * tt - y);
          if (d > R) continue;
          const f = 0.22 * (1 - d / R) * Math.sin(Math.PI * tt);
          k.zx = (k.zx || 0) + dx * f; k.zy = (k.zy || 0) + dy * f;
          const zl = Math.hypot(k.zx, k.zy);
          if (zl > m) { k.zx *= m / zl; k.zy *= m / zl; }
          gebogen.add(k);
        }
      }
    }
    mausAlt = { x, y, t };
  }
  const WELLE_DAUER = 1400;
  // a connection near the pointer's path is pulled a little along with it, then glides back
  // (no swinging). Returns the shift as [x, y] in world units.
  function welle(x, y) {
    let vx = 0, vy = 0;
    for (const w of wellen) {
      const a = (jetzt - w.t) / WELLE_DAUER;
      if (a < 0 || a >= 1) continue;
      const d = Math.hypot(x - w.x, y - w.y) * skala;
      if (d > 60) continue;
      const f = Math.exp(-((d / 26) ** 2)) * (1 - a) ** 3;
      vx += w.dx * f; vy += w.dy * f;
    }
    const l = Math.hypot(vx, vy), m = 3;
    if (l > m) { vx *= m / l; vy *= m / l; }
    return [vx / skala, vy / skala];
  }
  function wellenBox() {
    // bounding box (world) where ripples are still moving, or null
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    for (let i = wellen.length - 1; i >= 0; i--) {
      const w = wellen[i], a = (jetzt - w.t) / WELLE_DAUER;
      if (a >= 1) { wellen.splice(i, 1); continue; }
      const R = 60 / skala;
      x0 = Math.min(x0, w.x - R); y0 = Math.min(y0, w.y - R); x1 = Math.max(x1, w.x + R); y1 = Math.max(y1, w.y + R);
    }
    return wellen.length ? [x0, y0, x1, y1] : null;
  }
  function federn() {
    biegen();
    // the magnet only ever takes the one neuron closest to the pointer
    let magnet = null;
    if (maus && !druck && OPT.magnet) {
      let bd = 80 / skala;
      for (const n of knoten.values()) {
        if (n.tod) continue;
        const d = Math.hypot(maus.x - n.x, maus.y - n.y);
        if (d < bd) { bd = d; magnet = n; }
      }
    }
    for (const n of knoten.values()) {
      // soft magnet: within ~70 px of the pointer a neuron leans at most ~3 px towards it
      let mx = 0, my = 0, nahe = 0;
      if (n === magnet) {
        const dx = maus.x - n.x, dy = maus.y - n.y, d = Math.hypot(dx, dy) * skala;
        if (d < 80) { nahe = (1 - d / 80) ** 0.6; const f = Math.min(10, d * 0.4) * nahe / (d || 1); mx = dx * f; my = dy * f; }
      }
      // the lean is applied directly (not through the slow layout spring), so it follows at once
      const ax = n.wx, ay = n.wy;
      n.wx += (mx - n.wx) * glatt(0.025); n.wy += (my - n.wy) * glatt(0.025);
      if (n !== gezogen) { n.sx += n.wx - ax; n.sy += n.wy - ay; }
      n.lupe += (nahe - n.lupe) * glatt(0.025);
      if (Math.abs(n.wx) + Math.abs(n.wy) < 0.002 / skala && n.lupe < 0.002 && !nahe) n.wx = n.wy = n.lupe = 0;
      let zx = n.x + n.wx, zy = n.y + n.wy;
      if (zug && gewichte) {
        const w = gewichte.get(n) || 0;
        zx += zug.dx * w; zy += zug.dy * w;
      }
      if (n === gezogen) { n.sx = zx; n.sy = zy; n.svx = n.svy = 0; continue; }
      const k = glatt(zug ? 0.08 : 0.022);
      n.sx += (zx - n.sx) * k; n.sy += (zy - n.sy) * k;
    }
  }

  // ---------- wallpaper: spread the network evenly over the monitors ----------
  // World coordinates equal screen pixels (centre = 0) so each monitor is a fixed rectangle.
  let felder = [];
  function wandFelder() {
    const d = devicePixelRatio || 1;
    const roh = WAND.schirme && WAND.schirme.length ? WAND.schirme : [{ x: 0, y: 0, b: B * d, h: H * d }];
    felder = roh.map(m => {
      const x = m.x / d - B / 2, y = m.y / d - H / 2, b = m.b / d, h = m.h / d;
      const rx = b * 0.06, ry = h * 0.08; // keep clear of the screen edges and the taskbar
      return { x0: x + rx, y0: y + ry, x1: x + b - rx, y1: y + h - ry * 1.3 };
    }).sort((a, b) => a.x0 - b.x0 || a.y0 - b.y0);
  }
  // outside its monitor a neuron does not stick to the edge (that made straight rows of dots):
  // it gets its own random spot a little inside it
  const inFeld = (f, x, y, n) => {
    const F = felder[f], id = n ? n.id : 0;
    const zx = (F.x1 - F.x0) * 0.1 * zufall(id, 71), zy = (F.y1 - F.y0) * 0.1 * zufall(id, 72);
    return [x < F.x0 ? F.x0 + zx : x > F.x1 ? F.x1 - zx : x, y < F.y0 ? F.y0 + zy : y > F.y1 ? F.y1 - zy : y];
  };
  function feldVon(n) {
    const drin = felder.findIndex(f => n.x >= f.x0 && n.x <= f.x1 && n.y >= f.y0 && n.y <= f.y1);
    if (drin >= 0) return drin;
    let best = 0, bd = Infinity;
    felder.forEach((f, i) => { const d = Math.hypot((f.x0 + f.x1) / 2 - n.x, (f.y0 + f.y1) / 2 - n.y); if (d < bd) { bd = d; best = i; } });
    return best;
  }
  // Root system like Obsidian: the first note (Start) sits in the middle, every other note hangs
  // below the neighbour that leads it there, so areas grow outwards as branches, not as blobs.
  let wurzel = null;
  function baum() {
    const alle = [...knoten.values()].filter(n => !n.tod);
    if (!alle.length) return 1;
    wurzel = alle.find(n => /^start\.md$/i.test(n.pfad)) || alle.find(n => /^start$/i.test(n.name))
      || alle.reduce((a, b) => (b.nach.size > a.nach.size ? b : a));
    // depth from the root
    const tiefe = new Map([[wurzel, 0]]), schlange = [wurzel];
    while (schlange.length) {
      const n = schlange.shift();
      for (const m of n.nach) if (!tiefe.has(m) && !m.tod) { tiefe.set(m, tiefe.get(n) + 1); schlange.push(m); }
    }
    const erreicht = new Set(tiefe.keys()), stufe0 = new Map(tiefe);
    // parent: one step closer to the root; same area first, an index note with links to
    // everything only as last resort
    const eltern = new Map();
    const wert = (n, m) => (m.bereich === n.bereich ? 3 : 0) - Math.log(1 + m.nach.size) * 0.6 + (m === wurzel ? 0.5 : 0);
    for (const n of alle) {
      if (n === wurzel || !tiefe.has(n)) continue;
      let best = null;
      for (const m of n.nach) if (tiefe.get(m) === tiefe.get(n) - 1 && (!best || wert(n, m) > wert(n, best))) best = m;
      eltern.set(n, best);
    }
    // notes without any path: under the area's note closest to the root, else under the root
    const lose = alle.filter(n => !tiefe.has(n)).sort((a, b) => a.bereich.localeCompare(b.bereich));
    for (const n of lose) {
      const anker = alle.filter(m => tiefe.has(m) && m.bereich === n.bereich).sort((a, b) => tiefe.get(a) - tiefe.get(b))[0] || wurzel;
      eltern.set(n, anker); tiefe.set(n, tiefe.get(anker) + 1);
    }
    for (const k of kanten.values()) k.baum = false;
    for (const [n, e] of eltern) { const k = e && kanten.get(schluessel(n, e)); if (k) k.baum = true; }
    const kinder = new Map(alle.map(n => [n, []]));
    for (const [n, e] of eltern) kinder.get(e).push(n);
    const gewicht = new Map();
    const wiege = n => { let w = 1; for (const c of kinder.get(n)) w += wiege(c); gewicht.set(n, w); return w; };
    wiege(wurzel);
    const tief = Math.max(1, ...tiefe.values());
    const R = 34 * Math.sqrt(alle.length), stufe = R / tief;
    // each branch gets a slice of the circle by its size; the angle wanders a little per step
    const legen = (n, von, bis) => {
      const d = tiefe.get(n), mitte = (von + bis) / 2;
      const w = d ? mitte + (zufall(n.id, 7) - 0.5) * (bis - von) * 0.9 : 0;
      const rr = d ? stufe * (d - 0.9 + zufall(n.id, 8) * 1.6) : 0;
      n.x = Math.cos(w) * rr; n.y = Math.sin(w) * rr;
      const ks = kinder.get(n).sort((a, b) => a.bereich.localeCompare(b.bereich) || gewicht.get(b) - gewicht.get(a));
      const summe = ks.reduce((a, c) => a + gewicht.get(c) ** 0.85, 0);
      let a0 = von;
      for (const c of ks) { const a1 = a0 + (bis - von) * gewicht.get(c) ** 0.85 / summe; legen(c, a0, a1); a0 = a1; }
    };
    legen(wurzel, 0, Math.PI * 2);
    // Obsidian-like force layout (the d3-force recipe): every neuron repels every other, every
    // link is a spring whose pull is shared by degree (hubs pull softly, so their notes gather
    // around them as a cloud), a weak pull to the middle keeps it together; notes without links
    // drift out and form the outer ring. The tree above is only the untangled seed.
    const grad = n => Math.max(1, n.nach.size);
    // the four forces can be tuned (100 % = as designed)
    const kraft = k => klemm(OPT[k] / 100, 0.1, 4);
    const fZug = kraft("zug"), fLang = kraft("laenge"), fAb = kraft("abstand"), fMitte = kraft("mitte");
    const federn = [];
    for (const k of kanten.values()) {
      if (k.a.tod || k.b.tod) continue;
      const ga = grad(k.a), gb = grad(k.b);
      // uneven rest lengths: leaves around a hub form a loose cloud, not a neat arc
      // a note hanging between two big index notes would be stretched onto the line between
      // them; links into a very big hub only pull gently, so notes stay in their own group
      const gross = k.a.bereich === k.b.bereich ? 1 : Math.max(ga, gb) > 40 ? 0.12 : 0.4;
      federn.push([k.a, k.b, Math.min(1.6, gross / Math.min(ga, gb) * fZug), ga / (ga + gb), 32 * fLang * (0.3 + 1.6 * zufall(k.a.id * 131 + k.b.id, 5) ** 1.5)]);
    }
    for (const n of alle) { n.vx = 0; n.vy = 0; n.x *= 0.35; n.y *= 0.35; }
    let al = 1;
    const zug0 = 0.018 * fMitte * Math.min(1, Math.sqrt(150 / alle.length));
    // over several monitors the network grows wide by itself: weaker pull sideways
    const asp = formJetzt() !== "weit" ? 1 : WAND ? klemm(streck, 1, 5) : klemm(B / Math.max(1, H), 1, 2.4), gxF = 1 / (asp * asp);
    const mitten = new Map();
    for (let t = 0; t < 360; t++) {
      // every area gathers loosely around its own middle, so groups form instead of rings
      if (t % 8 === 0) {
        mitten.clear();
        for (const n of alle) { const m = mitten.get(n.bereich) || { x: 0, y: 0, z: 0 }; m.x += n.x; m.y += n.y; m.z++; mitten.set(n.bereich, m); }
        for (const m of mitten.values()) { m.x /= m.z; m.y /= m.z; }
      }
      abstossen(alle, 55 * al * fAb);
      for (const [a, b, st, bias, l0] of federn) {
        const dx = b.x + b.vx - a.x - a.vx, dy = b.y + b.vy - a.y - a.vy, d = Math.hypot(dx, dy) || 1;
        const l = (d - l0) / d * al * st;
        b.vx -= dx * l * bias; b.vy -= dy * l * bias;
        a.vx += dx * l * (1 - bias); a.vy += dy * l * (1 - bias);
      }
      for (const n of alle) {
        const g0 = erreicht.has(n) ? zug0 : zug0 * 6;   // loose notes: a close ring, not a far cloud
        n.vx -= n.x * g0 * gxF * al; n.vy -= n.y * g0 * al;
        const mb = mitten.get(n.bereich);
        if (mb && mb.z > 2) { n.vx += (mb.x - n.x) * 0.012 * al; n.vy += (mb.y - n.y) * 0.012 * al; }
        n.x += (n.vx *= 0.6); n.y += (n.vy *= 0.6);
      }
      wurzel.x = wurzel.y = 0;
      al += (0.002 - al) * 0.017;
    }
    // notes without any link (yet) sit loosely inside their own group's cloud, never as an
    // outer ring
    const ohne = alle.filter(n => !n.nach.size);
    if (ohne.length) {
      const mt = new Map();
      for (const n of alle) if (n.nach.size) { const m = mt.get(n.bereich) || { x: 0, y: 0, z: 0, r: 0 }; m.x += n.x; m.y += n.y; m.z++; mt.set(n.bereich, m); }
      for (const m of mt.values()) { m.x /= m.z; m.y /= m.z; }
      for (const n of alle) if (n.nach.size) { const m = mt.get(n.bereich); m.r = Math.max(m.r, Math.hypot(n.x - m.x, n.y - m.y)); }
      for (const n of ohne) {
        const m = mt.get(n.bereich), w = zufall(n.id, 21) * Math.PI * 2, rr = Math.sqrt(zufall(n.id, 22));
        const r0 = m ? Math.max(30, m.r * 0.8) : R * 0.5;
        n.x = (m ? m.x : 0) + Math.cos(w) * rr * r0; n.y = (m ? m.y : 0) + Math.sin(w) * rr * r0;
      }
    }
    return R;
  }

  // Repulsion for thousands of neurons: Barnes-Hut quadtree, far groups act as one charge.
  function abstossen(alle, k) {
    let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
    for (const n of alle) { x0 = Math.min(x0, n.x); y0 = Math.min(y0, n.y); x1 = Math.max(x1, n.x); y1 = Math.max(y1, n.y); }
    const kids = [], mx = [], my = [], m = [], blatt = [], bx = [], by = [], bs = [];
    const neu = (x, y, s) => { kids.push(null); mx.push(0); my.push(0); m.push(0); blatt.push([]); bx.push(x); by.push(y); bs.push(s); return m.length - 1; };
    neu(x0, y0, Math.max(x1 - x0, y1 - y0) + 1);
    const kind = (i, n) => {
      const h = bs[i] / 2, qx = n.x >= bx[i] + h ? 1 : 0, qy = n.y >= by[i] + h ? 1 : 0, j = qx + 2 * qy;
      if (kids[i][j] < 0) kids[i][j] = neu(bx[i] + qx * h, by[i] + qy * h, h);
      return kids[i][j];
    };
    const rein = (i, n, d) => {
      for (;;) {
        mx[i] += n.x * n.q; my[i] += n.y * n.q; m[i] += n.q;
        if (kids[i] === null) {
          if (!blatt[i].length || d > 40) { blatt[i].push(n); return; }
          const alt = blatt[i]; blatt[i] = []; kids[i] = [-1, -1, -1, -1];
          for (const o of alt) rein(kind(i, o), o, d + 1);
        }
        i = kind(i, n); d++;
      }
    };
    for (const n of alle) rein(0, n, 0);
    const st = [];
    for (const p of alle) {
      st.push(0);
      while (st.length) {
        const i = st.pop();
        if (kids[i] === null) {
          for (const q of blatt[i]) {
            if (q === p) continue;
            const ex = q.x - p.x, ey = q.y - p.y, e2 = Math.max(ex * ex + ey * ey, 4);
            if (e2 > 360000) continue;
            const f = k * q.q / e2; p.vx -= ex * f; p.vy -= ey * f;
          }
          continue;
        }
        const dx = mx[i] / m[i] - p.x, dy = my[i] / m[i] - p.y, d2 = dx * dx + dy * dy;
        if (bs[i] * bs[i] < 0.64 * d2) {
          if (d2 > 360000) continue;
          const f = k * m[i] / Math.max(d2, 4); p.vx -= dx * f; p.vy -= dy * f;
          continue;
        }
        for (const c of kids[i]) if (c >= 0) st.push(c);
      }
    }
  }

  // ---------- dust: every section of a file is a fine point in a cloud around its neuron ----------
  let staubPfade = null, staubSkala = 0, staubBild = null, staubKey = "", staubStart = 0;
  function staubVon(n, s) {
    const P = new Path2D(), g = 1.25 / s, rr = n.r * 1.5;
    for (let i = 0; i < n.teile; i++) {
      const w = i * 2.39996 + n.phase, d = rr + 2.4 * Math.sqrt(i + 1) * (0.75 + 0.5 * zufall(n.id, i));
      P.rect(n.x + Math.cos(w) * d - g / 2, n.y + Math.sin(w) * d - g / 2, g, g);
    }
    return P;
  }
  function staubBauen() {
    staubSkala = skala; staubPfade = new Map();
    for (const n of knoten.values()) {
      if (n.tod || !n.teile) continue;
      n.staub = staubVon(n, skala); n.staubX = n.x; n.staubY = n.y;
      const P = staubPfade.get(n.h) || staubPfade.set(n.h, new Path2D()).get(n.h);
      P.addPath(n.staub);
    }
    staubKey = "";
  }
  function staubZeichnen(dimmen) {
    if (!staubPfade || Math.abs(skala / staubSkala - 1) > 0.15) staubBauen();
    const key = [skala, tx, ty, B, H, D].join();
    if (key !== staubKey) {
      staubKey = key;
      staubBild ||= document.createElement("canvas");
      staubBild.width = cv.width; staubBild.height = cv.height;
      const g = staubBild.getContext("2d");
      g.setTransform(D * skala, 0, 0, D * skala, D * (B / 2 + tx), D * (H / 2 + ty));
      g.globalCompositeOperation = misch();
      for (const [h, P] of staubPfade) { g.fillStyle = fb(h, 75, 66, .26); g.fill(P); }
    }
    ctx.save();
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalCompositeOperation = misch();
    ctx.globalAlpha = klemm(HELL * (0.4 + 0.1 * luft + 0.25 * wach) * (1 - dimmen) * klemm((jetzt - staubStart) / 2600));
    ctx.drawImage(staubBild, 0, 0);
    ctx.restore();
  }

  // ---------- shape: the force layout is the raw material, the chosen form presses it into an outline ----------
  // A brain seen from the side (forehead to the left), as points around its middle.
  const HIRN_PUNKTE = [[-1, .05], [-.97, -.25], [-.85, -.52], [-.62, -.74], [-.3, -.86], [.05, -.88], [.4, -.8], [.7, -.62], [.9, -.36], [.98, -.05], [.95, .22], [.84, .4],
    [.8, .55], [.62, .72], [.38, .74], [.22, .62], [.16, .78], [.1, 1], [-.08, 1], [-.1, .7], [-.12, .52], [-.3, .58], [-.55, .52], [-.72, .38], [-.7, .24], [-.88, .26], [-.98, .15]];
  const HIRN = HIRN_PUNKTE.map(([x, y]) => [Math.atan2(y, x), Math.hypot(x, y)]).sort((a, b) => a[0] - b[0]);
  function hirnRand(w) {
    const n = HIRN.length;
    let i = 0;
    while (i < n && HIRN[i][0] < w) i++;
    const a = HIRN[(i - 1 + n) % n], b = HIRN[i % n];
    const wa = i === 0 ? a[0] - Math.PI * 2 : a[0], wb = i === n ? b[0] + Math.PI * 2 : b[0];
    return a[1] + (b[1] - a[1]) * (w - wa) / ((wb - wa) || 1);
  }
  // The furrows that make it a brain: neurons keep clear of these lines.
  const FURCHEN = [[[-.7, .24], [-.42, .15], [-.12, .05], [.26, -.06]], [[-.02, -.87], [-.13, -.52], [-.1, -.16]],
    [[.84, .4], [.55, .42], [.24, .53]], [[.56, -.71], [.5, -.42], [.52, -.2]], [[-.62, -.74], [-.52, -.4], [-.56, -.12]]];
  function furche(x, y) {
    const luecke = 0.05;
    for (const f of FURCHEN) for (let i = 0; i + 1 < f.length; i++) {
      const [ax, ay] = f[i], [bx, by] = f[i + 1], ux = bx - ax, uy = by - ay;
      const t = klemm(((x - ax) * ux + (y - ay) * uy) / (ux * ux + uy * uy)), px = ax + ux * t, py = ay + uy * t;
      let dx = x - px, dy = y - py;
      const d = Math.hypot(dx, dy);
      if (d >= luecke) continue;
      if (d < 1e-6) { dx = -uy; dy = ux; }
      const l = Math.hypot(dx, dy);
      x = px + dx / l * luecke; y = py + dy / l * luecke;
    }
    return [x, y];
  }
  let formM = [0, 0], dreh = 0, drehZiel = 0;
  const drehbar = () => OPT.drehen && (formJetzt() === "wolke" || formJetzt() === "kreis");
  function formen() {
    const alle = [...knoten.values()].filter(n => !n.tod);
    if (!alle.length) return;
    const form = formJetzt(), weite = klemm(OPT.weite / 100, 0.3, 1);
    for (const n of alle) { n.x = n.gx; n.y = n.gy; }
    // how far "nearly all" reach: a few stragglers may sit a little outside
    const fern = werte => { const w = werte.filter(v => v > 0).sort((a, b) => a - b); return w.length ? w[Math.floor(w.length * 0.97)] || w[w.length - 1] : 1; };
    const weich = t => Math.abs(t) < 0.85 ? t : Math.sign(t) * (0.85 + 0.15 * Math.tanh((Math.abs(t) - 0.85) / 0.15));
    const R0 = fern(alle.map(n => Math.hypot(n.x, n.y)));
    // where it goes: the wallpaper has fixed monitor rectangles (world = pixels), the window is fitted afterwards
    let cx = 0, cy = 0, hb = R0, hh = R0;
    if (WAND) {
      const x0 = Math.min(...felder.map(f => f.x0)), x1 = Math.max(...felder.map(f => f.x1));
      const y0 = Math.min(...felder.map(f => f.y0)), y1 = Math.max(...felder.map(f => f.y1));
      cx = (x0 + x1) / 2; cy = (y0 + y1) / 2;
      if (form === "weit") { hb = (x1 - x0) / 2 * 0.98 * weite; hh = (y1 - y0) / 2 * 0.94 * weite; }
      else {
        // a round form belongs on one screen: the one in the middle
        let m = felder[0], bd = Infinity;
        for (const f of felder) { const d = Math.hypot((f.x0 + f.x1) / 2 - cx, (f.y0 + f.y1) / 2 - cy); if (d < bd) { bd = d; m = f; } }
        cx = (m.x0 + m.x1) / 2; cy = (m.y0 + m.y1) / 2;
        hb = hh = Math.min(m.x1 - m.x0, m.y1 - m.y0) / 2 * weite;
      }
    } else if (form === "weit") hb = R0 * klemm(B / Math.max(1, H), 0.6, 2.6);
    if (form === "weit") {
      // each side (left, right, up, down) of Start is scaled on its own so that nearly all
      // neurons reach towards the edges; stragglers are squeezed softly, never cut off
      const l = fern(alle.map(n => -n.x)), r = fern(alle.map(n => n.x)), o = fern(alle.map(n => -n.y)), u = fern(alle.map(n => n.y));
      for (const n of alle) {
        n.x = cx + hb * weich(n.x / (n.x < 0 ? l : r));
        n.y = cy + hh * weich(n.y / (n.y < 0 ? o : u));
        if (WAND) { n.feld = null; n.feld = feldVon(n); [n.x, n.y] = inFeld(n.feld, n.x, n.y, n); }
      }
    } else if (form === "wolke") {
      if (WAND) for (const n of alle) {
        const d = Math.hypot(n.x, n.y) || 1, f = weich(d / R0) * hb / d;
        n.x = cx + n.x * f; n.y = cy + n.y * f;
      }
    } else {
      // circle and brain: every neuron keeps its direction from Start (so areas stay together),
      // evened out so that the outline closes. The form is cut into wedges; inside each wedge
      // the neurons keep their order outwards and fill it from the middle to the rim. A little
      // chance in the distance, or the ranks would line up as rings.
      const rest = alle.filter(n => n !== wurzel);
      rest.sort((a, b) => Math.atan2(a.y, a.x) - Math.atan2(b.y, b.x));
      const N = rest.length, keile = Array.from({ length: Math.max(5, Math.round(Math.sqrt(N) * 1.2)) }, () => []);
      rest.forEach((n, i) => {
        n.fw = Math.atan2(n.y, n.x) * 0.15 + (-Math.PI + Math.PI * 2 * (i + 0.5) / N) * 0.85;
        keile[Math.floor(i * keile.length / N)].push(n);
      });
      if (form === "gehirn") { hb *= 1.18; hh *= 0.98; }
      for (const keil of keile) {
        keil.sort((a, b) => Math.hypot(a.x, a.y) - Math.hypot(b.x, b.y));
        keil.forEach((n, i) => {
          const r = Math.sqrt((i + 0.25 + 0.75 * zufall(n.id, 44)) / keil.length) * (form === "gehirn" ? hirnRand(n.fw) : 1);
          let ex = Math.cos(n.fw) * r, ey = Math.sin(n.fw) * r;
          if (form === "gehirn") [ex, ey] = furche(ex, ey);
          n.x = cx + ex * hb; n.y = cy + ey * hh;
        });
      }
      if (wurzel && !wurzel.tod) { wurzel.x = cx; wurzel.y = cy; }
    }
    formM = [cx, cy];
    for (const n of alle) { n.fx = n.x - cx; n.fy = n.y - cy; }
    if (!drehbar()) dreh = drehZiel = 0;
    else if (dreh) drehen();
  }
  // "Turns after a change": the whole form glides a little further round its middle.
  function drehen() {
    const c = Math.cos(dreh), s = Math.sin(dreh);
    for (const n of knoten.values()) {
      if (n.tod) continue;
      if (n.fx == null) { const dx = n.x - formM[0], dy = n.y - formM[1]; n.fx = dx * c + dy * s; n.fy = dy * c - dx * s; }
      n.x = formM[0] + n.fx * c - n.fy * s; n.y = formM[1] + n.fx * s + n.fy * c;
    }
  }
  // Lay everything out: the forces only when needed (they take a moment), the form every time.
  function anordnen(kraefte) {
    if (WAND) { wandFelder(); skala = 1; tx = 0; ty = 0; }
    let roh = !kraefte;
    if (roh) for (const n of knoten.values()) if (!n.tod && n.gx == null) { roh = false; break; }
    if (!roh) { baum(); for (const n of knoten.values()) { n.gx = n.x; n.gy = n.y; } }
    formen();
  }

  // ---------- life: signals running along the fibres ----------
  function puls(k, von, verzug, hell, weiter) {
    pulse.push({ k, von, t0: jetzt + verzug, dauer: (1700 + Math.hypot(k.b.x - k.a.x, k.b.y - k.a.y) * 11) * (1 - 0.6 * wach), hell, weiter });
  }
  const leuchten = n => {
    const f = (jetzt - n.feuer) / 1000;
    return f < 0 || f > 14 ? 0 : f < 0.4 ? f / 0.4 : f < 3 ? 1 : Math.exp(-(f - 3) * 0.45);
  };
  function feuern(n, verzug = 0, stark = 1) {
    // no signals running along the fibres: the note and its own links just light up and fade
    // a change (read, new, deleted) is meant to be seen: the neuron flashes, rings spread, and one
    // signal runs along each of its own links to the direct neighbours, which glow when it arrives
    if (stark < 1) return;
    n.feuer = jetzt + verzug; n.schild = jetzt + verzug;
    const nn = [...n.nach].filter(m => !m.tod).sort((a, b) => b.r - a.r).slice(0, 24);
    for (const m of nn) {
      const k = kanten.get(schluessel(n, m));
      if (k) puls(k, n, verzug + 250, 1, 0);
    }
  }
  const abschied = [];   // links of a deleted neuron, fading out

  // ---------- drawing ----------
  function groesse() {
    const r = cv.getBoundingClientRect();
    D = devicePixelRatio || 1; B = r.width; H = r.height;
    cv.width = Math.max(1, B * D); cv.height = Math.max(1, H * D);
    schleier = ctx.createRadialGradient(B / 2, H / 2, 0, B / 2, H / 2, Math.max(B, H) * 0.75);
    schleier.addColorStop(0, LICHT ? "rgba(255,255,255,.42)" : "rgba(40,60,90,.16)");
    schleier.addColorStop(1, LICHT ? "rgba(255,255,255,0)" : "rgba(0,0,0,0)");
  }
  // At rest nothing changes but the breathing: draw the network once, then only fade that image.
  let ruhBild = null, ruhKey = "", ruhe = false, standbild = "";
  function ruhig() {
    const still = !maus || performance.now() - maus.t > 4000;
    if (erster || ueber || glueht.size || abschied.length || gebogen.size || gewaehlt || gezogen || zug || druck || dimm > 0.01 || wach > 0.02 || pulse.length) return false;
    for (const n of knoten.values()) {
      if (n.tod || jetzt - n.geburt < 2400 || jetzt - n.feuer < 15000 || n.hv > 0.01 || n.lv > 0.02 || jetzt - n.schild < 3200) return false;
      // a pointer resting near neurons: once they have leaned over, the picture may rest too
      if (!still && (n.wx || n.wy || n.lupe)) return false;
      if (Math.abs(n.sx - n.x - n.wx) > 0.3 || Math.abs(n.sy - n.y - n.wy) > 0.3) return false;
    }
    return true;
  }
  function zeichnen() {
    ruhe = knoten.size > 0 && ruhig();
    if (!ruhe) { ruhKey = ""; standbild = ""; szene(true, true); return; }
    const key = [skala, tx, ty, B, H, D, knoten.size, kanten.size, staubKey, optNr].join();
    // On the desktop a resting network is a still picture: paint it once and leave the canvas
    // alone (no breathing), so the GPU has nothing to do until something changes.
    if (WAND && standbild === key) return;
    if (key !== ruhKey) {
      ruhBild ||= document.createElement("canvas");
      ruhBild.width = cv.width; ruhBild.height = cv.height;
      ctx = ruhBild.getContext("2d");
      szene(false, true);
      ctx = ctx0;
      ruhKey = key;
    }
    szene(true, false);
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.globalCompositeOperation = "source-over";
    ctx.globalAlpha = WAND ? 1 : 0.86 + 0.14 * luft;
    ctx.drawImage(ruhBild, 0, 0);
    ctx.globalAlpha = 1;
    if (WAND) standbild = key;
  }
  function hintergrund() {
    ctx.fillStyle = tief;
    ctx.fillRect(0, 0, B, H);
    ctx.fillStyle = schleier;
    ctx.fillRect(0, 0, B, H);
  }
  function szene(grund, netz) {
    ctx.setTransform(D, 0, 0, D, 0, 0);
    ctx.globalCompositeOperation = "source-over";
    ctx.globalAlpha = 1;
    if (!grund || WAND) ctx.clearRect(0, 0, B, H);   // wallpaper: the desktop shows through
    else hintergrund();
    if (!netz) return;
    if (!knoten.size) {
      if (!erster && !WAND) {
        ctx.fillStyle = LICHT ? "rgba(40,55,70,.5)" : "rgba(160,175,190,.35)";
        ctx.font = "13px 'Segoe UI', system-ui, sans-serif";
        ctx.textAlign = "center";
        ctx.fillText(T("Noch leer"), B / 2, H / 2);
      }
      return;
    }
    ctx.translate(B / 2 + tx, H / 2 + ty);
    ctx.scale(skala, skala);
    // hover holds a moment after the pointer leaves, then fades out slowly
    // every hovered neuron keeps its own glow and lets it fade over 10 s, also when the
    // pointer moves on to another one
    const direkt = ueber || gewaehlt;
    if (direkt) { halt = direkt; glueht.add(direkt); }
    const dt = Math.min(1000, jetzt - (glueZeit || jetzt)); glueZeit = jetzt;
    let glueMax = 0;
    for (const n of glueht) {
      if (n === direkt) { n.hl = Math.min(1, (n.hl || 0) + dt / 350); n.weg = jetzt; n.hl0 = n.hl; }
      else n.hl = n.hl0 * (1 - (jetzt - n.weg) / 10000);
      if (n.hl <= 0 || n.tod) { n.hl = 0; glueht.delete(n); continue; }
      glueMax = Math.max(glueMax, n.hl);
    }
    if (halt && !glueht.has(halt)) halt = null;
    const aktiv = direkt;
    const fokus = direkt || halt;
    const naeh = new Map();   // neuron -> how strongly it belongs to something glowing
    for (const n of glueht) {
      naeh.set(n, Math.max(naeh.get(n) || 0, n.hl));
      for (const m of n.nach) naeh.set(m, Math.max(naeh.get(m) || 0, n.hl));
    }
    // names around a big hub: only its 10 weightiest neighbours, the rest stay unlabelled
    if (fokus !== namenVon) {
      namenVon = fokus;
      namen = fokus ? new Set([...fokus.nach].sort((a, b) => b.r - a.r).slice(0, 10)) : null;
    }
    const leise = WAND ? 0.5 : 0.2; // wallpaper hover stays subtle
    const tempo = glatt(0.08);
    dimm += (glueMax - dimm) * tempo;
    for (const n of knoten.values()) {
      const z = naeh.get(n) || 0;
      n.sv += (1 - (1 - leise) * dimm * (1 - z) - n.sv) * tempo;
      n.hv += ((n.hl || 0) * (WAND ? 0.6 : 1) + 0.25 * Math.max(0, z - (n.hl || 0)) - n.hv) * tempo;
    }
    const linF = klemm(OPT.linie / 100, 0.3, 4), lw = 0.9 / skala * linF;

    // fibres
    ctx.globalCompositeOperation = misch();
    ctx.lineWidth = lw * 0.8;
    // fine, quiet fibres; links of a big hub (an index note) are fainter still, so its fan
    // does not cover everything
    const faser = HELL * (0.06 + 0.015 * luft + 0.07 * wach) * (1 - 0.7 * dimm);
    const nah2 = new Path2D(), fern = new Path2D();
    const besonders = [], aeste = [], box = wellenBox();
    // arrow heads (window only): which way a link points, where there is room to see it
    const pfeile = OPT.pfeile && !WAND ? new Path2D() : null;
    let pfZahl = 0;
    const pfeil = (c, k) => {
      const len = Math.hypot(c[4] - c[0], c[5] - c[1]);
      if (pfZahl > 1200 || len * skala < 42) return;
      const t = 1 - Math.min(0.45, (k.b.r * 1.5 + 5 / skala) / len), [x, y] = punkt(c, t), [x0, y0] = punkt(c, t - 0.04);
      const px = B / 2 + tx + x * skala, py = H / 2 + ty + y * skala;
      if (px < -20 || px > B + 20 || py < -20 || py > H + 20) return;
      let dx = x - x0, dy = y - y0;
      const l = Math.hypot(dx, dy) || 1, g = 5.5 / skala * Math.sqrt(linF);
      dx /= l; dy /= l;
      pfeile.moveTo(x, y);
      pfeile.lineTo(x - dx * g - dy * g * 0.42, y - dy * g + dx * g * 0.42);
      pfeile.lineTo(x - dx * g + dy * g * 0.42, y - dy * g - dx * g * 0.42);
      pfeile.closePath();
      pfZahl++;
    };
    // a connection inside the ripple area is drawn as a fine polyline that sways sideways;
    // its ends (the neurons) never move
    const wellig = c => {
      if (!box) return null;
      const x0 = Math.min(c[0], c[4]), x1 = Math.max(c[0], c[4]), y0 = Math.min(c[1], c[5]), y1 = Math.max(c[1], c[5]);
      if (x1 < box[0] || x0 > box[2] || y1 < box[1] || y0 > box[3]) return null;
      const st = klemm(Math.ceil(Math.hypot(c[4] - c[0], c[5] - c[1]) * skala / 12), 4, 24), pk = [];
      let ruhe = true;
      for (let j = 0; j <= st; j++) {
        const t = j / st, [x, y] = punkt(c, t);
        const [vx, vy] = welle(x, y), e = Math.sin(Math.PI * t);
        if ((Math.abs(vx) + Math.abs(vy)) * e * skala > 0.08) ruhe = false;
        pk.push([x + vx * e, y + vy * e]);
      }
      return ruhe ? null : pk;
    };
    for (const k of kanten.values()) {
      if (k.a.tod || k.b.tod || jetzt < k.geburt) continue;
      const u = (jetzt - k.geburt) / 1600;
      const an = Math.max(k.a.hl || 0, k.b.hl || 0) > 0.005;
      if (u < 1 || an) { besonders.push([k, u, an]); continue; }
      const c = kurve(k);
      if (pfeile) pfeil(c, k);
      if (k.baum && Math.max(k.a.r, k.b.r) * 0.34 * skala >= 0.9) { aeste.push(c, k); continue; }
      const pfad = Math.max(k.a.nach.size, k.b.nach.size) > 12 || k.a.bereich !== k.b.bereich ? fern : nah2;
      const pk = wellig(c);
      if (pk) { pfad.moveTo(pk[0][0], pk[0][1]); for (const q of pk) pfad.lineTo(q[0], q[1]); continue; }
      pfad.moveTo(c[0], c[1]); pfad.quadraticCurveTo(c[2], c[3], c[4], c[5]);
    }
    ctx.strokeStyle = faserFarbe(faser);
    ctx.stroke(nah2);
    ctx.strokeStyle = faserFarbe(faser * 0.4);
    ctx.stroke(fern);
    if (pfeile) { ctx.fillStyle = faserFarbe(Math.min(0.6, faser * 4)); ctx.fill(pfeile); }
    // main branches like on the icon: coloured, glowing, thick at the neurons, slim in the middle
    const astA = HELL * (LICHT ? 2.2 : 1) * (0.13 + 0.04 * luft + 0.2 * wach) * (1 - 0.6 * dimm);
    for (let i = 0; i < aeste.length; i += 2) {
      const c = aeste[i], k = aeste[i + 1];
      const wa = Math.max(0.6 / skala, k.a.r * 0.34) * linF, wb = Math.max(0.6 / skala, k.b.r * 0.34) * linF;
      const form = new Path2D(), links = [], rechts = [], wl = wellig(c);
      for (let j = 0; j <= 10; j++) {
        const t = j / 10;
        let [x, y] = punkt(c, t);
        if (wl) { const [vx, vy] = welle(x, y), e = Math.sin(Math.PI * t); x += vx * e; y += vy * e; }
        const [x2, y2] = punkt(c, Math.min(1, t + 0.01)), [x1, y1] = punkt(c, Math.max(0, t - 0.01));
        let nx = -(y2 - y1), ny = x2 - x1; const l = Math.hypot(nx, ny) || 1; nx /= l; ny /= l;
        const w = (wa + (wb - wa) * t) * (1 - 0.45 * Math.sin(Math.PI * t));
        links.push([x + nx * w, y + ny * w]); rechts.push([x - nx * w, y - ny * w]);
      }
      form.moveTo(links[0][0], links[0][1]);
      for (const [x, y] of links) form.lineTo(x, y);
      for (const [x, y] of rechts.reverse()) form.lineTo(x, y);
      form.closePath();
      ctx.fillStyle = fb(k.b.h, 85, 62, astA);
      ctx.fill(form);
    }
    for (const k of kanten.values()) {
      if (k.a.tod || k.b.tod) continue;
      const b = Math.max(leuchten(k.a), leuchten(k.b));
      if (b < 0.02) continue;
      const c = kurve(k), von = leuchten(k.a) >= leuchten(k.b) ? k.a : k.b;
      ctx.strokeStyle = fb(von.h, 85, 68, 0.5 * b);
      ctx.lineWidth = lw * 1.2;
      ctx.beginPath(); ctx.moveTo(c[0], c[1]); ctx.quadraticCurveTo(c[2], c[3], c[4], c[5]); ctx.stroke();
    }
    for (const [k, u, an] of besonders) {
      const von = an ? ((k.a.hl || 0) >= (k.b.hl || 0) ? k.a : k.b) : k.von;
      const c = kurve(k, von);
      const t = klemm(u);
      const e = 1 - (1 - t) ** 3;
      const [ex, ey] = punkt(c, e);
      const cx = c[0] + (c[2] - c[0]) * e, cy = c[1] + (c[3] - c[1]) * e;
      ctx.strokeStyle = fb(von.h, 90, 70, an ? 0.38 * Math.max(k.a.hl || 0, k.b.hl || 0) : 0.05 + 0.25 * (1 - t));
      ctx.lineWidth = an ? lw * 1.4 : lw;
      ctx.beginPath(); ctx.moveTo(c[0], c[1]); ctx.quadraticCurveTo(cx, cy, ex, ey); ctx.stroke();
    }

    // links of a deleted neuron: flare, then fade out within 2 s
    for (let i = abschied.length - 1; i >= 0; i--) {
      const { k, t0 } = abschied[i], u = (jetzt - t0) / 2000;
      if (u >= 1) { abschied.splice(i, 1); continue; }
      const c = kurve(k);
      ctx.strokeStyle = fb(k.a.tod ? k.a.h : k.b.h, 90, 75, 0.6 * (1 - u) ** 1.5);
      ctx.lineWidth = lw * 1.6;
      ctx.beginPath(); ctx.moveTo(c[0], c[1]); ctx.quadraticCurveTo(c[2], c[3], c[4], c[5]); ctx.stroke();
    }

    // signals
    for (let i = pulse.length - 1; i >= 0; i--) {
      const p = pulse[i];
      if (!p.abschied && (p.k.a.tod || p.k.b.tod)) { pulse.splice(i, 1); continue; }
      const u = (jetzt - p.t0) / p.dauer;
      if (u < 0) continue;
      const ziel = p.von === p.k.a ? p.k.b : p.k.a;
      if (u >= 1) {
        pulse.splice(i, 1);
        ziel.glimm = jetzt;
        if (p.weiter > 0) {
          const nn = [...ziel.nach].filter(m => m !== p.von);
          for (let j = 0; j < Math.min(2, nn.length); j++) {
            if (Math.random() > 0.5) continue;
            const m = nn[Math.floor(Math.random() * nn.length)];
            const k = kanten.get(schluessel(ziel, m));
            if (k) puls(k, ziel, 0, p.hell * 0.6, p.weiter - 1);
          }
        }
        continue;
      }
      const c = kurve(p.k, p.von), s = sprite(p.von.h);
      const sicht = Math.min(p.k.a.sv, p.k.b.sv);
      for (let j = 0; j < 5; j++) {
        const [x, y] = punkt(c, klemm(u - j * 0.025));
        const g = (6 + 9 * p.hell) / Math.max(0.6, skala) * (1 - j * 0.17);
        ctx.globalAlpha = (0.85 - j * 0.16) * Math.min(1, p.hell + 0.25) * Math.sin(Math.PI * klemm(u * 1.05)) * sicht;
        ctx.drawImage(s, x - g / 2, y - g / 2, g, g);
      }
    }
    ctx.globalAlpha = 1;

    // neurons
    for (const n of knoten.values()) {
      if (jetzt < n.geburt) continue;
      const p = (jetzt - n.geburt) / 1600;
      let s = p >= 1 ? 1 : Math.max(0, sanft(klemm(p)));
      if (n.tod) { s *= klemm(1 - (jetzt - n.tod - 600) / 1800); if (s <= 0) continue; }
      const f = (jetzt - n.feuer) / 1000;
      // a search lights the neuron up fast, holds it, then lets it cool down slowly
      const boost = leuchten(n);
      const g = Math.exp(-(jetzt - n.glimm) / 450);
      const atem = 1 + 0.06 * luft + 0.03 * Math.sin(jetzt / 1700 + n.phase);
      const R = Math.max(n.r, 2.4 / skala) * s * atem * (1 + 0.45 * boost + 0.35 * g + 0.55 * n.hv + 0.18 * n.lupe);
      // (an alpha above 1 would be ignored and leave whatever was set before)
      ctx.globalAlpha = klemm(HELL * (LICHT ? 1.7 : 1) * (0.42 + 0.1 * luft + 0.3 * wach + 0.25 * n.lupe) * n.sv * (0.3 + 0.7 * fein));
      ctx.drawImage(sprite(n.h), n.sx - R * 3, n.sy - R * 3, R * 6, R * 6);
      if (R * skala > 2.2) {
        ctx.globalAlpha *= 0.8;
        ctx.drawImage(klecks(n), n.sx - R * 3.2, n.sy - R * 3.2, R * 6.4, R * 6.4);
      }
      if (false) {
        const a0 = ctx.globalAlpha;
        ctx.globalAlpha = Math.max(boost, n.hv * 0.7, p < 1.4 ? 1 - p / 1.4 : 0);
        ctx.fillStyle = fb(n.h, 95, 80, 1);
        ctx.save(); ctx.translate(n.sx - n.staubX, n.sy - n.staubY); ctx.fill(n.staub); ctx.restore();
        ctx.globalAlpha = a0;
      }
      const hell = Math.max(boost, n.hv * 0.8);
      if (hell > 0.03) {
        ctx.globalAlpha = hell;
        ctx.drawImage(sprite(n.h, true), n.sx - R * 3, n.sy - R * 3, R * 6, R * 6);
      }
      // ripples: birth, firing, and a soft halo while hovered
      const ringe = [];
      if (p < 1.4 && !erster) ringe.push([p / 1.4, 0.5]);
      if (f >= 0 && f < 1.6) ringe.push([f / 1.6, 0.9]);
      if (f >= 0.35 && f < 1.95) ringe.push([(f - 0.35) / 1.6, 0.5]);
      for (const [q, a] of ringe) {
        ctx.globalAlpha = (1 - q) ** 2 * a;
        ctx.strokeStyle = fb(n.h, 95, 75);
        ctx.lineWidth = 1.2 / skala;
        ctx.beginPath(); ctx.arc(n.sx, n.sy, n.r * (1.5 + q * 9), 0, Math.PI * 2); ctx.stroke();
      }
      if (n.hv > 0.5) {
        ctx.globalAlpha = (n.hv - 0.5) * 0.7;
        ctx.strokeStyle = fb(n.h, 90, 78);
        ctx.lineWidth = 1 / skala;
        ctx.beginPath(); ctx.arc(n.sx, n.sy, R * 2.1 + 3 / skala, 0, Math.PI * 2); ctx.stroke();
      }
    }

    // names: only what is in focus, being born, or firing; in the window also the weightiest
    // neurons all the time, as many as the user asked for
    let immer = null;
    if (OPT.namen > 0 && !WAND) {
      immer = new Set();
      const bis = Math.ceil(nachRang.length * Math.min(100, OPT.namen) / 100);
      for (let i = 0; i < bis && immer.size < 140; i++) {
        const n = nachRang[i];
        if (n.r * skala < 2.2) break;
        const px = B / 2 + tx + n.sx * skala, py = H / 2 + ty + n.sy * skala;
        if (px > -40 && px < B + 40 && py > -20 && py < H + 20) immer.add(n);
      }
    }
    ctx.globalCompositeOperation = "source-over";
    ctx.textAlign = "center";
    for (const n of knoten.values()) {
      // never any names on the wallpaper: others may look at it, the notes can be private
      if (WAND || n.tod || jetzt < n.geburt) { n.lv = 0; continue; }
      const frisch = jetzt >= n.schild ? klemm(1 - (jetzt - n.schild - 2200) / 900) : 0;
      let ziel = 0;
      if (n === fokus) ziel = 1;
      else if (namen && namen.has(n)) ziel = WAND ? 0.7 : 0.62;
      else if (frisch > 0 && !erster) ziel = 0.8 * frisch;
      else if (immer && immer.has(n)) ziel = 0.5;
      n.lv += (ziel - n.lv) * glatt(n === fokus ? 0.14 : 0.05);
      if (n.lv <= 0.02) continue;
      const gross = WAND ? (n === fokus ? 17 : 13.5) : n === fokus ? 13 : 11;
      ctx.globalAlpha = n.lv;
      ctx.font = `${n === fokus ? 600 : 400} ${gross / skala}px "Segoe UI", system-ui, sans-serif`;
      const R = n.r * (1 + 0.55 * n.hv);
      const ty = n.sy + R * 1.7 + (12 + 4 * n.hv) / skala;
      if (WAND && n === fokus) {
        // a small dark plate so the name stays readable on any wallpaper
        const b = ctx.measureText(n.name).width + 16, h = gross + 10;
        ctx.fillStyle = "rgba(6,9,14,.72)";
        ctx.beginPath(); ctx.roundRect(n.sx - b / 2, ty - gross - 2, b, h, 6); ctx.fill();
      }
      ctx.fillStyle = LICHT ? (n === fokus ? "#10161d" : "#35424f") : n === fokus ? "#f4f8fc" : "#c7d3df";
      ctx.shadowColor = LICHT ? "rgba(255,255,255,.95)" : "rgba(0,0,0,.9)"; ctx.shadowBlur = 6;
      ctx.fillText(n.name, n.sx, ty);
    }
    ctx.shadowBlur = 0;
    ctx.globalAlpha = 1;
  }

  let ruht = false;   // inside the reader, while another view is in front
  function lauf(t) {
    if (ruht) return;
    // wallpaper: 30 frames are plenty; at rest only a few checks per second, without waking the GPU
    if (WAND && ruhe && standbild) setTimeout(() => lauf(performance.now()), 200);
    else {
      requestAnimationFrame(lauf);
      if (WAND && t - zuletztBild < 32) return;
    }
    schritte = klemm((t - zuletztBild) / 16.7, 0.5, 4);
    zuletztBild = t;
    jetzt = t;
    if (alpha > 0.004 && !WAND) schritt();
    if (Math.abs(drehZiel - dreh) > 0.0004) { dreh += (drehZiel - dreh) * glatt(0.006); drehen(); }
    if (ruheF !== ruheZiel) {
      // back to normal quickly when somebody returns, slowly into the idle look
      ruheF += (ruheZiel - ruheF) * glatt(ruheZiel === 1 ? 0.06 : 0.008);
      if (Math.abs(ruheZiel - ruheF) < 0.004) ruheF = ruheZiel;
      hellSetzen(); ruhKey = ""; standbild = "";
    }
    federn();
    for (const [id, n] of knoten) if (n.tod && jetzt - n.tod > 2600) knoten.delete(id);
    // At rest the network only breathes (about 7 s per breath). While Claude searches it gets
    // awake: faster, brighter signals, held for a while, then it cools down to rest again.
    luft = 0.5 + 0.5 * Math.sin(jetzt / 1100);
    wach = jetzt < wachBis ? Math.min(1, wach + 0.08 * schritte) : wach * (1 - glatt(0.004));
    if (false && pulse.length < 40 * wach && kanten.size && Math.random() < 0.2 * wach * schritte) {
      const alle = [...kanten.values()];
      const k = alle[Math.floor(Math.random() * alle.length)];
      if (!k.a.tod && !k.b.tod && jetzt > k.geburt + 1000) puls(k, Math.random() < 0.5 ? k.a : k.b, 0, 0.3 + 0.5 * wach, 1);
    }
    zeichnen();
  }

  // ---------- data ----------
  function aufnehmen(roh) {
    const jetztIds = new Set(roh.knoten.map(k => k.id));
    if (!aufgebaut) {
      aufgebaut = true;
      // Settle the whole layout first, then let it grow outward from the busiest neuron.
      for (const b of [...new Set(roh.knoten.map(k => bereichG(k.pfad || "")))].sort((a, b) => a.localeCompare(b, "de"))) tonVon(b);
      for (const k of roh.knoten) knotenNeu(k, 0);
      for (const { von, nach } of roh.kanten) { const a = knoten.get(von), b = knoten.get(nach); if (a && b) kanteNeu(a, b, 0); }
      radien();
      alpha = 0;
      anordnen(true);
      radien();
      for (const n of knoten.values()) { n.sx = n.x; n.sy = n.y; }
      if (!WAND) einpassen();
      // grow outwards from the root
      const start = [...knoten.values()].sort((a, b) => (b === wurzel) - (a === wurzel) || b.nach.size - a.nach.size);
      const reihe = new Map(), schlange = [];
      for (const s of start) {
        if (reihe.has(s)) continue;
        reihe.set(s, reihe.size); schlange.push(s);
        while (schlange.length) {
          const n = schlange.shift();
          for (const m of n.nach) if (!reihe.has(m)) { reihe.set(m, reihe.size); schlange.push(m); }
        }
      }
      const t0 = performance.now() + 150, spanne = Math.min(2600, 500 + knoten.size * 6);
      for (const [n, i] of reihe) n.geburt = t0 + (i / Math.max(1, reihe.size)) * spanne;
      for (const k of kanten.values()) {
        k.von = k.a.geburt <= k.b.geburt ? k.a : k.b;
        k.geburt = Math.max(k.a.geburt, k.b.geburt);
      }
      staubStart = t0; staubPfade = null;
      setTimeout(() => { erster = false; }, spanne + 1200);
      return;
    }
    let weg = 0;
    for (const n of knoten.values()) if (!jetztIds.has(n.id) && !n.tod) {
      weg++;
      n.tod = jetzt; staubPfade = null; n.feuer = jetzt;
      for (const m of n.nach) m.nach.delete(n);
      for (const [key, k] of kanten) if (k.a === n || k.b === n) {
        kanten.delete(key);
        abschied.push({ k, t0: jetzt });

        pulse.push({ k, von: n, t0: jetzt + 150, dauer: 900, hell: 1, weiter: 0, abschied: true });
      }
      if (ueber === n) ueber = null;
      if (gewaehlt === n) gewaehlt = null;
    }
    // New neurons grow next to a neighbour, then reach out to it.
    const nachbarn = new Map();
    for (const { von, nach } of roh.kanten) {
      (nachbarn.get(von) || nachbarn.set(von, []).get(von)).push(nach);
      (nachbarn.get(nach) || nachbarn.set(nach, []).get(nach)).push(von);
    }
    let neu = 0, feuer = 0;
    const geboren = [];
    for (const k of roh.knoten) {
      const alt = knoten.get(k.id);
      if (alt && !alt.tod) {
        if (k.zuletzt && k.zuletzt !== alt.zuletzt) feuern(alt, (feuer++ % 8) * 140);
        alt.zuletzt = k.zuletzt || null;
        continue;
      }
      const n0 = (nachbarn.get(k.id) || []).map(i => knoten.get(i)).find(n => n && !n.tod);
      const n = knotenNeu(k, jetzt + (neu++ % 8) * 260, n0 ? { x: n0.x, y: n0.y } : null);
      n.schild = n.geburt;
      geboren.push(n);
    }
    for (const { von, nach } of roh.kanten) {
      const a = knoten.get(von), b = knoten.get(nach);
      if (!a || !b || a.tod || b.tod) continue;
      const k = kanteNeu(a, b, Math.max(a.geburt, b.geburt) + 350);
      if (k) k.von = a.geburt >= b.geburt ? a : b;
    }
    if ((neu || feuer || weg) && drehbar()) drehZiel += 0.35;
    // a new memory: once its fibres have grown, it fires into its neighbours
    for (const n of geboren) {
      feuern(n, n.geburt - jetzt + 1900);
    }
    if (neu) {
      radien();
      for (const n of geboren) if (n.teile) { n.staub = staubVon(n, skala); n.staubX = n.x; n.staubY = n.y; }
      setTimeout(() => { staubPfade = null; }, 2200);   // then they join the pre-drawn dust
      if (WAND) {
        for (const n of knoten.values()) if (n.feld == null) { const f = feldVon(n); n.feld = f; [n.x, n.y] = inFeld(f, n.x, n.y, n); n.sx = n.x; n.sy = n.y; }
      }
    }
  }
  async function holen() {
    try { aufnehmen(await invoke("grafik_daten", { datei: DATEI })); } catch { /* service busy: next round */ }
  }

  // ---------- input (window only) ----------
  const welt = e => {
    const r = cv.getBoundingClientRect();
    return [(e.clientX - r.left - B / 2 - tx) / skala, (e.clientY - r.top - H / 2 - ty) / skala];
  };
  function treffer(e, griff = 10) {
    const [x, y] = welt(e);
    let best = null, bd = Infinity;
    for (const n of knoten.values()) {
      if (!lebt(n)) continue;
      const d = Math.hypot(n.sx - x, n.sy - y);
      if (d < Math.max(n.r * 2, griff / skala) && d < bd) { best = n; bd = d; }
    }
    return best;
  }
  function nachbarGewichte(n) {
    const g = new Map([[n, 1]]);
    for (const m of n.nach) g.set(m, 0.34);
    for (const m of n.nach) for (const o of m.nach) if (!g.has(o)) g.set(o, 0.1);
    return g;
  }
  if (!WAND) {
    cv.onmousedown = e => {
      if (e.button !== 0) return;
      menueZu();
      const n = treffer(e);
      druck = { x: e.clientX, y: e.clientY, tx, ty, n, bewegt: false };
      cv.classList.add("druck");
    };
    addEventListener("mousemove", e => {
      if (druck) {
        const dx = e.clientX - druck.x, dy = e.clientY - druck.y;
        if (Math.abs(dx) + Math.abs(dy) > 3) druck.bewegt = true;
        if (druck.n && druck.bewegt) {
          if (!gezogen) { gezogen = druck.n; gewichte = nachbarGewichte(gezogen); }
          const [x, y] = welt(e);
          zug = { dx: x - gezogen.x, dy: y - gezogen.y };
        } else if (!druck.n) { tx = druck.tx + dx; ty = druck.ty + dy; }
        return;
      }
      if (e.target !== cv) { ueber = null; return; }
      wind(...welt(e));
      const n = treffer(e);
      ueber = n;
      cv.style.cursor = ueber ? "pointer" : "";
    });
    addEventListener("mouseup", e => {
      if (e.button !== 0) return;
      if (druck && !druck.bewegt) gewaehlt = druck.n && druck.n !== gewaehlt ? druck.n : null;
      druck = null; gezogen = null; zug = null; gewichte = null; // everything springs back
      cv.classList.remove("druck");
    });
    cv.onmouseleave = () => { ueber = null; maus = null; };
    cv.ondblclick = async e => {
      const n = treffer(e);
      if (!n) return einpassen();
      // shown inside the reader: that window opens the note
      if (DRIN) return window.parent.postMessage({ neurogram: "oeffnen", id: n.quelle }, location.origin);
      localStorage.reader_oeffnen = n.quelle;
      await invoke("fenster_oeffnen", { wer: "reader" });
      if (TAURI && TAURI.event.emitTo) TAURI.event.emitTo("reader", "oeffnen", n.quelle).then(() => localStorage.removeItem("reader_oeffnen"));
    };
    cv.onwheel = e => {
      e.preventDefault();
      const r = cv.getBoundingClientRect(), mx = e.clientX - r.left - B / 2, my = e.clientY - r.top - H / 2;
      const neu = klemm(skala * Math.exp(-e.deltaY * 0.0015), 0.12, 6);
      tx = mx - (mx - tx) * neu / skala; ty = my - (my - ty) * neu / skala; skala = neu;
    };
    addEventListener("keydown", e => {
      if (e.key !== "Escape") return;
      if ($(".menue")) return menueZu();
      if ($(".feld.auf")) return feldZeigen(false);
      if (gewaehlt) gewaehlt = null;
      else if (TAURI && !DRIN) TAURI.window.getCurrentWindow().close();
    });

    // ---------- right-click menu ----------
    function menueZu() { $(".menue")?.remove(); }
    addEventListener("contextmenu", async e => {
      e.preventDefault();
      if (e.target.closest(".feld")) return;
      menueZu();
      const stand = await invoke("hintergrund_stand").catch(() => ({ an: false, ziel: "haupt" }));
      const m = el("div.menue");
      const punktM = (text, an, wenn, extra) => {
        const b = el("button" + (an ? ".an" : ""), {}, el("i"), el("span", { text }), extra ? el("small", { text: extra }) : null);
        b.onclick = wenn;
        return b;
      };
      m.append(punktM(T("Live-Hintergrund"), stand.an, () => { menueZu(); invoke("hintergrund_setzen", { ziel: stand.an ? null : stand.ziel }); }, stand.an ? T("an") : T("aus")));
      m.append(punktM(T("Einstellungen"), false, () => { menueZu(); feldZeigen(true); }));
      m.append(el("hr"));
      m.append(punktM(T("Netz neu einpassen"), false, () => { menueZu(); einpassen(); }));
      if (TAURI && !DRIN) m.append(punktM(T("Schließen"), false, () => TAURI.window.getCurrentWindow().close(), T("Esc")));
      document.body.append(m);
      const r = m.getBoundingClientRect();
      m.style.left = Math.min(e.clientX, innerWidth - r.width - 6) + "px";
      m.style.top = Math.min(e.clientY, innerHeight - r.height - 6) + "px";
    });
    addEventListener("blur", menueZu);

    // ---------- settings panel: live wallpaper and display ----------
    const feld = el("aside.feld", { "aria-label": T("Grafik-Einstellungen") });
    const zahnrad = el("button", { id: "zahnrad", title: T("Einstellungen") }, ico("gear"));
    // the window has no frame of its own: its title shows when the mouse is at the top, and it closes here
    const fzu = el("button", { id: "fzu", title: T("Fenster schließen (Esc)") }, ico("x"));
    fzu.onclick = () => { if (TAURI && !DRIN) TAURI.window.getCurrentWindow().close(); };
    if (DRIN) document.body.classList.add("drin");
    $("#zieh")?.append(ico("graph"), el("span", { text: T("Neurogram Grafik") }));   // not there inside the reader
    document.body.append(zahnrad, fzu, feld);
    let wandStand = { an: false, ziel: "haupt" }, schirme = [], zielWand = false;
    const zeile = (titel, text, steuer) => el("div.fz", {}, el("div", {}, el("b", { text: titel }), text ? el("span", { text }) : null), steuer);
    const stapel = (titel, text, steuer) => el("div.fs", {}, el("b", { text: titel }), text ? el("span", { text }) : null, steuer);
    // groups fold like in a notes app; which ones are shut is remembered
    const zuListe = () => { try { return JSON.parse(localStorage.grafik_zu || '["kraefte","farben"]'); } catch { return []; } };
    function gruppe(key, titel, ...kinder) {
      const kopf = el("button.fgk", { type: "button" }, ico("chev"), el("span", { text: titel }));
      const g = el("section.fg" + (zuListe().includes(key) ? ".zu" : ""), {}, kopf, ...kinder);
      kopf.onclick = () => {
        const zu = new Set(zuListe());
        if (g.classList.toggle("zu")) zu.add(key); else zu.delete(key);
        localStorage.grafik_zu = JSON.stringify([...zu]);
      };
      return g;
    }
    // The panel edits the shared set, or the wallpaper's own once the two are set apart.
    const fuerWand = () => zielWand && !gleich();
    const ortJetzt = () => fuerWand() ? "grafik_opt_wand" : "grafik_opt";
    const werte = () => ({ ...STANDARD, ...optRoh(ortJetzt()) });
    function schreiben(ort, k, v) {
      const roh = optRoh(ort);
      roh[k] = v;
      localStorage[ort] = JSON.stringify(roh);
      if (ort === "grafik_opt") optGeaendert();
    }
    function setzen(k, v, neu) {
      schreiben(ortJetzt(), k, v);
      if (neu) feldBauen();
    }
    function regler(titel, k, min, max, einheit = " %", schritt = 5) {
      const w = werte()[k], aus = el("output", { text: w + einheit });
      const r = el("input", { type: "range", min, max, step: schritt, value: w });
      r.oninput = () => { aus.textContent = r.value + einheit; setzen(k, +r.value); };
      return el("div.fr" + (k === "ton" ? ".ton" : ""), {}, el("b", { text: titel }), r, aus);
    }
    const bild = d => {
      const s = document.createElementNS("http://www.w3.org/2000/svg", "svg"), p = document.createElementNS("http://www.w3.org/2000/svg", "path");
      s.setAttribute("viewBox", "0 0 24 24"); s.setAttribute("class", "ico"); p.setAttribute("d", d); s.append(p);
      return s;
    };
    const FORMBILD = {
      auto: "M12 3.5v3M12 17.5v3M3.5 12h3M17.5 12h3M12 8.5a3.5 3.5 0 1 0 0 7 3.5 3.5 0 0 0 0-7z",
      wolke: "M7 17.5a4 4 0 0 1 .6-7.9A5.5 5.5 0 0 1 18 10.5a3.5 3.5 0 0 1-.5 7z",
      kreis: "M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16z",
      weit: "M3.5 6.5h17v11h-17zM8 10l-2-1.5M16 10l2-1.5M8 14l-2 1.5M16 14l2 1.5",
      gehirn: "M" + HIRN_PUNKTE.map(([x, y]) => (12 + x * 9).toFixed(1) + " " + (11.5 + y * 8.5).toFixed(1)).join("L") + "z",
    };
    function feldBauen() {
      const zu = el("button.icoknopf", { title: T("Schließen") }, ico("x"));
      zu.onclick = () => feldZeigen(false);
      const W = werte();
      // monitor map: the real arrangement, click one to put the network there
      const karte = el("div.schirme");
      if (schirme.length) {
        const x0 = Math.min(...schirme.map(s => s.x)), y0 = Math.min(...schirme.map(s => s.y));
        const b = Math.max(...schirme.map(s => s.x + s.b)) - x0, h = Math.max(...schirme.map(s => s.y + s.h)) - y0;
        const f = Math.min(266 / b, 110 / h);
        karte.style.height = Math.round(h * f) + "px";
        karte.style.width = Math.round(b * f) + "px";
        schirme.forEach((s, i) => {
          const an = wandStand.an && (wandStand.ziel === "alle" || (wandStand.ziel === "haupt" ? s.haupt : wandStand.ziel === String(s.nr)));
          const k = el("button" + (an ? ".an" : ""), { title: `${s.b} × ${s.h}${s.haupt ? " " + T("· Hauptbildschirm") : ""}`,
            style: `left:${(s.x - x0) * f}px;top:${(s.y - y0) * f}px;width:${s.b * f - 3}px;height:${s.h * f - 3}px` }, el("b", { text: i + 1 }), s.haupt ? el("span", { text: T("Haupt") }) : null);
          k.onclick = () => invoke("hintergrund_setzen", { ziel: s.haupt ? "haupt" : String(s.nr) }).then(standHolen);
          karte.append(k);
        });
      }
      const alle = el("button.btn.klein" + (wandStand.an && wandStand.ziel === "alle" ? ".pri" : ""), { text: T("Alle Bildschirme") });
      alle.onclick = () => invoke("hintergrund_setzen", { ziel: "alle" }).then(standHolen);
      // the idle look belongs to the wallpaper, wherever its options are kept
      const wandOrt = gleich() ? "grafik_opt" : "grafik_opt_wand", ruhe = { ...STANDARD, ...optRoh(wandOrt) }.ruhe;
      const formW = FORMEN.includes(W.form) ? W.form : "auto", formen = el("div.formen");
      for (const [w, text] of [["auto", T("Auto")], ["wolke", T("Wolke")], ["kreis", T("Kreis")], ["weit", T("Weit")], ["gehirn", T("Gehirn")]]) {
        const b = el("button" + (w === formW ? ".an" : ""), { type: "button", title: w === "auto" ? T("Fenster: Wolke. Hintergrund: weit über die Bildschirme.") : "" }, bild(FORMBILD[w]), el("span", { text }));
        b.onclick = () => setzen("form", w, true);
        formen.append(b);
      }
      const farben = el("div.farbwahl");
      const probe = { bereich: "conic-gradient(#62d4e3,#b48cff,#4fd1a5,#f0b13c,#ff8a7a,#62d4e3)", akzent: `hsl(${akzentTon},80%,60%)`, gegen: `hsl(${(akzentTon + 180) % 360},80%,60%)`, eigen: `hsl(${W.ton},80%,60%)`, silber: "#aab4be" };
      for (const [w, text] of [["bereich", T("Bunt")], ["akzent", T("System")], ["gegen", T("Gegenfarbe")], ["eigen", T("Eigene")], ["silber", T("Silber")]]) {
        const punkt = el("i");
        punkt.style.background = probe[w];
        const b = el("button" + (w === W.farbe ? ".an" : ""), { type: "button" }, punkt, el("span", { text }));
        b.onclick = () => setzen("farbe", w, true);
        farben.append(b);
      }
      const farbText = { bereich: T("Jeder Bereich hat seine eigene Farbe."), akzent: T("Die Akzentfarbe deines Systems. Sie passt zum Hintergrundbild, wenn dein System sie selbst wählt."),
        gegen: T("Das Gegenstück zur Akzentfarbe: hebt sich vom Hintergrundbild ab."), eigen: T("Alle Bereiche in Tönen um deine Farbe."), silber: T("Fast farblos, passt zu jedem Bild.") }[W.farbe] || "";
      feld.replaceChildren(
        el("header", {}, ico("graph"), el("b", { text: fuerWand() ? T("Hintergrund") : T("Grafik") }), el("span"), zu),
        gruppe("wand", T("Live-Hintergrund"),
          zeile(T("Netz auf dem Desktop"), T("Dein Hintergrundbild bleibt sichtbar."), schalter(wandStand.an, v => invoke("hintergrund_setzen", { ziel: v ? wandStand.ziel : null }).then(standHolen))),
          el("div.fk", {}, karte),
          schirme.length > 1 ? el("div.fz", {}, el("div", {}, el("span", { text: T("Bildschirm anklicken oder") })), alle) : null,
          zeile(T("Wie das Fenster"), T("Der Hintergrund übernimmt alles von hier."), schalter(gleich(), v => {
            // set apart: the wallpaper starts with what it has now
            if (!v && !localStorage.grafik_opt_wand) localStorage.grafik_opt_wand = localStorage.grafik_opt || "{}";
            localStorage.grafik_gleich = v ? "1" : "0";
            zielWand = !v;
            feldBauen();
          })),
          gleich() ? null : stapel(T("Einstellen für"), null, segment([["f", T("Fenster")], ["w", T("Hintergrund")]], zielWand ? "w" : "f", w => { zielWand = w === "w"; feldBauen(); })),
          stapel(T("Wenn du nicht am PC bist"), T("Nach zwei Minuten ohne Maus und Tastatur."),
            segment([["gleich", T("Gleich")], ["heller", T("Heller")], ["dunkler", T("Dunkler")]], ruhe, w => schreiben(wandOrt, "ruhe", w)))),
        gruppe("form", T("Form"),
          formen,
          regler(T("Ausdehnung"), "weite", 40, 100),
          zeile(T("Dreht nach Änderung"), T("Wolke und Kreis drehen sich langsam ein Stück weiter."), schalter(W.drehen, v => setzen("drehen", v)))),
        gruppe("anzeige", T("Anzeige"),
          regler(T("Deckkraft"), "deck", 30, 100),
          regler(T("Helligkeit"), "hell", 40, 160),
          regler(T("Punktgröße"), "punkt", 60, 160),
          regler(T("Linienstärke"), "linie", 40, 250, " %", 10),
          fuerWand() ? null : regler(T("Namen"), "namen", 0, 100),
          fuerWand() ? null : zeile(T("Pfeile"), T("Zeigt, wohin ein Link führt."), schalter(W.pfeile, v => setzen("pfeile", v))),
          zeile(T("Maus-Magnet"), T("Ein Punkt neigt sich sanft zur Maus."), schalter(W.magnet, v => setzen("magnet", v)))),
        gruppe("kraefte", T("Kräfte"),
          regler(T("Zur Mitte"), "mitte", 20, 300, " %", 10),
          regler(T("Abstoßung"), "abstand", 20, 300, " %", 10),
          regler(T("Bindung"), "zug", 20, 200, " %", 10),
          regler(T("Link-Länge"), "laenge", 30, 300, " %", 10)),
        gruppe("farben", T("Farben"),
          farben,
          el("div.fz", {}, el("div", {}, el("span", { text: farbText }))),
          W.farbe === "eigen" ? regler(T("Farbton"), "ton", 0, 355, "°") : null),
        el("div.ff", {},
          (() => { const b = el("button.btn.klein", { text: T("Zurücksetzen") }); b.onclick = () => { localStorage[ortJetzt()] = "{}"; if (ortJetzt() === "grafik_opt") optGeaendert(); feldBauen(); }; return b; })(),
          (() => { const b = el("button.btn.klein", { text: T("Netz neu einpassen") }); b.onclick = einpassen; return b; })()));
    }
    async function standHolen() {
      [wandStand, schirme] = await Promise.all([invoke("hintergrund_stand").catch(() => wandStand), invoke("bildschirme").catch(() => [])]);
      if (feld.classList.contains("auf")) feldBauen();
    }
    function feldZeigen(an) {
      feld.classList.toggle("auf", an);
      zahnrad.classList.toggle("weg", an);
      fzu.classList.toggle("weg", an);
      if (an) standHolen().then(feldBauen);
    }
    zahnrad.onclick = () => feldZeigen(true);
    hoeren("hintergrund", s => { wandStand = s; if (feld.classList.contains("auf")) feldBauen(); });
    hoeren("einstellungen", () => feldZeigen(true));
    if (location.hash === "#einstellungen" || await invoke("grafik_feld").catch(() => false)) feldZeigen(true);
  }

  // Options changed here or in another window: redo only what the change touches.
  let formZeit = 0, kraftNeu = false;
  function farbenNeu() {
    sprites.clear();
    for (const n of knoten.values()) { n.h = tonVon(n.bereich); n.kl = null; }
    staubPfade = null; ruhKey = ""; standbild = ""; optNr++;
  }
  function optAnwenden(alt = {}) {
    optNr++;
    cv.style.opacity = OPT.deck / 100;
    hellSetzen();
    const anders = (...ks) => ks.some(k => alt[k] !== OPT[k]);
    if (anders("farbe", "ton")) farbenNeu();
    if (anders("ruhe")) ruhePruefen();
    if (aufgebaut) {
      radien();
      if (anders("form", "weite", "mitte", "abstand", "zug", "laenge", "drehen")) {
        // the sliders fire many times a second: lay out once the hand rests
        kraftNeu ||= anders("form", "mitte", "abstand", "zug", "laenge");
        clearTimeout(formZeit);
        formZeit = setTimeout(() => {
          anordnen(kraftNeu); kraftNeu = false;
          if (!WAND) einpassen();
        }, 160);
      }
    }
    ruhKey = ""; standbild = "";
  }
  function optGeaendert() { const alt = { ...OPT }; optLaden(); optAnwenden(alt); }
  addEventListener("storage", e => { if (e.key === "grafik_opt" || e.key === "grafik_opt_wand" || e.key === "grafik_gleich") optGeaendert(); });
  cv.style.opacity = OPT.deck / 100;
  // design and light or dark look (the window; the wallpaper always draws as light on whatever lies behind)
  addEventListener("thema", () => {
    const neu = !WAND && istHell();
    const grund = lookFarbe("--tief");
    if (neu === LICHT && grund === tief) return;
    LICHT = neu; tief = grund;
    farbenNeu(); groesse();
  });
  // the accent colour of the system, asked now and then (it changes with the desktop picture)
  const tonAus = ([r, g, b]) => {
    const mx = Math.max(r, g, b), mn = Math.min(r, g, b), d = mx - mn;
    if (d < 12) return null;   // grey has no hue
    const h = mx === r ? ((g - b) / d) % 6 : mx === g ? (b - r) / d + 2 : (r - g) / d + 4;
    return Math.round((h * 60 + 360) % 360);
  };
  async function akzentHolen() {
    const f = await invoke("akzentfarbe").catch(() => null), t = Array.isArray(f) ? tonAus(f) : null;
    if (t == null || t === akzentTon) return;
    akzentTon = t;
    if (OPT.farbe === "akzent" || OPT.farbe === "gegen") farbenNeu();
  }
  akzentHolen();
  setInterval(() => { if (OPT.farbe === "akzent" || OPT.farbe === "gegen") akzentHolen(); }, 60000);
  // wallpaper: brighter or dimmer while nobody is at the PC, if the user asked for it
  let ruheZeit = 0;
  function ruhePruefen() {
    clearInterval(ruheZeit);
    if (!WAND || (OPT.ruhe !== "heller" && OPT.ruhe !== "dunkler")) { ruheZiel = 1; return; }
    const frage = async () => { const sek = await invoke("leerlauf").catch(() => 0); ruheZiel = sek >= 120 ? (OPT.ruhe === "heller" ? 1.6 : 0.4) : 1; };
    frage();
    ruheZeit = setInterval(frage, 5000);
  }
  ruhePruefen();

  if (WAND) {
    // The desktop icons take the mouse; the wallpaper only follows the cursor, gently.
    const fragen = async () => {
      let p = null;
      if (!erster) {
        p = await invoke("wand_maus").catch(() => null);
        const d = devicePixelRatio || 1;
        if (p) wind(...welt({ clientX: p[0] / d, clientY: p[1] / d }));
        ueber = p ? treffer({ clientX: p[0] / d, clientY: p[1] / d }, 38) : null;
      }
      setTimeout(fragen, p ? 70 : 350);
    };
    fragen();
  }

  new ResizeObserver(() => {
    groesse();
    if (!aufgebaut) return;
    if (WAND) { anordnen(false); for (const n of knoten.values()) { n.sx = n.x; n.sy = n.y; } }
    else if (formJetzt() === "weit") { clearTimeout(formZeit); formZeit = setTimeout(() => { anordnen(false); einpassen(); }, 200); }
  }).observe(cv);
  groesse();
  if (WAND) streck = klemm(B / Math.max(1, H), 1, 6);
  await holen();
  requestAnimationFrame(lauf);
  // Inside the reader the graph rests while another view is in front: no drawing, no asking.
  if (DRIN) addEventListener("message", e => {
    if (e.origin !== location.origin || !e.data || e.data.neurogram !== "ruhe") return;
    const vorher = ruht;
    ruht = !!e.data.an;
    if (vorher && !ruht) { holen(); requestAnimationFrame(lauf); }
  });
  setInterval(() => { if (!ruht) holen(); }, 3000);
  // For tests in a plain browser: let neurons fire by hand.
  if (!TAURI) window.netzProbe = {
    feuern: id => knoten.get(id) && feuern(knoten.get(id)), holen, knoten,
    // render one frame at a chosen time (hidden test browsers pause animation)
    bild: t => { jetzt = t; erster = false; federn(); for (let i = 0; i < 30; i++) federn(); zeichnen(); },
    zeit: t => { jetzt = t; }, gebogen,
    suche: ids => { ids.forEach((id, i) => knoten.get(id) && feuern(knoten.get(id), i * 140)); },
    zeige: id => { ueber = knoten.get(id) || null; },
    schirm: id => { const n = knoten.get(id); return [B / 2 + tx + n.sx * skala, H / 2 + ty + n.sy * skala]; },
  };
})();
