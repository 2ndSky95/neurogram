// Neurogram – builds the custom installer target/release/bundle/nsis/Neurogram-Installer-<version>.exe
// Requires: the Tauri build has run (target/release/bundle/nsis/Neurogram_<version>_x64-setup.exe = NSIS payload).
// Electron (page rendering) and rcedit are borrowed from the Biink project (Neurogram has no node_modules).
// Start: node setup-huelle/bauen.js
"use strict";
const fs = require("fs"), path = require("path"), { execFileSync } = require("child_process");
const ROOT = path.join(__dirname, ".."), APP = path.join(ROOT, "app"), OUT = path.join(__dirname, "out");
const REL = path.join(ROOT, "target", "release"), NSIS = path.join(REL, "bundle", "nsis");
const version = JSON.parse(fs.readFileSync(path.join(APP, "tauri.conf.json"), "utf8")).version;
const paket = path.join(NSIS, `Neurogram_${version}_x64-setup.exe`);
const ziel = path.join(NSIS, `Neurogram-Installer-${version}.exe`);

const BIINK = path.join(ROOT, "..", "Biink", "app", "node_modules");
const ELECTRON = path.join(BIINK, "electron", "cli.js");
const RCEDIT = path.join(BIINK, "electron-winstaller", "vendor", "rcedit.exe");
const CLANG = "C:\\Program Files\\Windhawk\\Compiler\\bin\\clang++.exe";
const need = (p, what) => { if (!fs.existsSync(p)) { console.error(`Missing ${what}: ${p}`); process.exit(1); } };
need(paket, "NSIS payload (run the Tauri build first)");
need(ELECTRON, "Electron (borrowed from Biink, run npm install in Biink/app)");
need(RCEDIT, "rcedit (borrowed from Biink)");
need(CLANG, "clang++ (Windhawk compiler)");
const run = (exe, args, opt = {}) => execFileSync(exe, args, Object.assign({ stdio: "inherit" }, opt));

// 1. Render pages (2x) + icon
run(process.execPath, [ELECTRON, path.join(__dirname, "render.js"), version], { cwd: __dirname });

// 2. Compile
const huelle = path.join(OUT, "huelle.exe");
run(CLANG, ["-std=c++17", "-O2", "-target", "x86_64-w64-mingw32", "-municode", "-mwindows", "-static", "-DUNICODE", "-D_UNICODE",
    path.join(__dirname, "setup.cpp"), "-lgdiplus", "-ldwmapi", "-lshlwapi", "-lshell32", "-lole32", "-luser32", "-lgdi32", "-o", huelle]);

// 3. Icon (before appending – rcedit would drop appended data)
run(RCEDIT, [huelle, "--set-icon", path.join(OUT, "icon.ico")]);

// 4. Append files + payload
// Expected install size for the progress bar: the files the NSIS installer puts into %ProgramFiles%\Neurogram
const groesse = ["neurogram.exe", "ngr.exe", "DirectML.dll"].reduce((s, n) => s + (fs.existsSync(path.join(REL, n)) ? fs.statSync(path.join(REL, n)).size : 0), 0);
const files = [["layout.txt", fs.readFileSync(path.join(OUT, "layout.txt"))],
    ["info.txt", Buffer.from(`version=${version}\ngroesse=${groesse}\n`)]];
for (const n of fs.readdirSync(OUT)) if (n.endsWith(".png")) files.push([n, fs.readFileSync(path.join(OUT, n))]);
const stub = fs.readFileSync(huelle);
const fd = fs.openSync(ziel, "w");
let off = 0;
const write = b => { fs.writeSync(fd, b); off += b.length; };
write(stub);
const table = [];
for (const [name, data] of files) { table.push([name, off, data.length]); write(data); }
// copy the large payload in chunks
{ const pfd = fs.openSync(paket, "r"), size = fs.fstatSync(pfd).size, buf = Buffer.alloc(8 << 20); let pos = 0; table.push(["paket.exe", off, size]);
  while (pos < size) { const n = fs.readSync(pfd, buf, 0, buf.length, pos); write(n === buf.length ? buf : buf.subarray(0, n)); pos += n; }
  fs.closeSync(pfd); }
const tableOff = off;
for (const [name, o, s] of table) {
    const nb = Buffer.from(name, "utf8"), e = Buffer.alloc(2 + nb.length + 16);
    e.writeUInt16LE(nb.length, 0); nb.copy(e, 2); e.writeBigUInt64LE(BigInt(o), 2 + nb.length); e.writeBigUInt64LE(BigInt(s), 10 + nb.length);
    write(e);
}
const tail = Buffer.alloc(20);
tail.writeUInt32LE(table.length, 0); tail.writeBigUInt64LE(BigInt(tableOff), 4); tail.write("NEUROPK1", 12, "ascii");
write(tail);
fs.closeSync(fd);
console.log(`Installer fertig: ${ziel} (${(off / 1048576).toFixed(1)} MB, Programm ${(stub.length / 1024).toFixed(0)} KB, ${table.length} Teile, Zielgroesse ${(groesse / 1048576).toFixed(1)} MB)`);
