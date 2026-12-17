// Neurogram – screenshots the installer pages (seiten.html) at 2x for the custom installer.
// Start: electron setup-huelle/render.js 0.2.0   (bauen.js does this itself)
// Output in setup-huelle/out/: <page>.png, <page>-<button>.png (hover), layout.txt, icon.ico
const { app, BrowserWindow, nativeImage } = require("electron");
const fs = require("fs");
const path = require("path");
app.commandLine.appendSwitch("force-device-scale-factor", "2");
app.commandLine.appendSwitch("mute-audio");
const OUT = path.join(__dirname, "out");
const version = process.argv.find(a => /^\d+\.\d+\.\d+$/.test(a)) || "0.0.0";
const SEITEN = ["start", "laeuft", "fertig", "fertig2", "fehler"];
const HOVER = ["x", "go", "zu"];
const PAD = 22;   // margin around buttons for the glow
const wait = ms => new Promise(r => setTimeout(r, ms));

app.whenReady().then(async () => {
  fs.rmSync(OUT, { recursive: true, force: true });
  fs.mkdirSync(OUT, { recursive: true });
  const win = new BrowserWindow({ width: 700, height: 500, show: false, useContentSize: true, frame: false });
  const lines = [];
  const load = async (seite, hover) => {
    await win.loadFile(path.join(__dirname, "seiten.html"), { query: Object.assign({ seite, v: version }, hover ? { hover } : {}) });
    await win.webContents.executeJavaScript("document.fonts.ready.then(() => [...document.images].every(i => i.complete))");
    await wait(400);
  };
  for (const seite of SEITEN) {
    await load(seite);
    const full = await win.webContents.capturePage({ x: 0, y: 0, width: 620, height: 420 });
    const sz = full.getSize();
    if (sz.width !== 1240 || sz.height !== 840) throw new Error("Unexpected image size " + sz.width + "x" + sz.height);
    fs.writeFileSync(path.join(OUT, seite + ".png"), full.toPNG());
    lines.push("seite " + seite);
    const hits = await win.webContents.executeJavaScript(`[...document.querySelectorAll("[data-hit]")].map(e => { const r = e.getBoundingClientRect(); return [e.dataset.hit, Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)]; })`);
    for (const [name, x, y, w, h] of hits) {
      lines.push(`hit ${name} ${x} ${y} ${w} ${h}`);
      if (!HOVER.includes(name)) continue;
      await load(seite, name);
      const cx = Math.max(0, x - PAD), cy = Math.max(0, y - PAD), cw = Math.min(620, x + w + PAD) - cx, ch = Math.min(420, y + h + PAD) - cy;
      const img = (await win.webContents.capturePage({ x: 0, y: 0, width: 620, height: 420 })).crop({ x: cx * 2, y: cy * 2, width: cw * 2, height: ch * 2 });
      const file = `${seite}-${name}.png`;
      fs.writeFileSync(path.join(OUT, file), img.toPNG());
      lines.push(`hov ${name} ${cx} ${cy} ${cw} ${ch} ${file}`);
      await load(seite);
    }
  }
  fs.writeFileSync(path.join(OUT, "layout.txt"), lines.join("\n") + "\n");

  // App icon as .ico (PNG entries 16 to 256 px)
  const src = nativeImage.createFromPath(path.join(__dirname, "..", "app", "icons", "icon.png"));
  if (src.isEmpty()) throw new Error("Icon missing: app/icons/icon.png");
  const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
  const pngs = sizes.map(s => src.resize({ width: s, height: s, quality: "best" }).toPNG());
  const head = Buffer.alloc(6 + 16 * sizes.length);
  head.writeUInt16LE(0, 0); head.writeUInt16LE(1, 2); head.writeUInt16LE(sizes.length, 4);
  let off = head.length;
  sizes.forEach((s, i) => {
    const o = 6 + 16 * i;
    head.writeUInt8(s === 256 ? 0 : s, o); head.writeUInt8(s === 256 ? 0 : s, o + 1);
    head.writeUInt16LE(1, o + 4); head.writeUInt16LE(32, o + 6);
    head.writeUInt32LE(pngs[i].length, o + 8); head.writeUInt32LE(off, o + 12);
    off += pngs[i].length;
  });
  fs.writeFileSync(path.join(OUT, "icon.ico"), Buffer.concat([head, ...pngs]));
  console.log("Pages rendered:", fs.readdirSync(OUT).join(", "));
  app.exit(0);
}).catch(e => { console.error(e); app.exit(1); });
