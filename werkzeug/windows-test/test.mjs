// Tries the built Windows program like a person: update from an earlier version with knowledge in
// it, every page, designs, the icon next to the clock, problems, a game, the first start,
// going back and removing. Pictures and a report go to the folder given last.
// Changes the machine: only for throwaway machines.
// Usage: node test.mjs <earlier installer> <new installer> <folder>
import { chromium } from "playwright";
import { spawn, spawnSync, execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import os from "node:os";

const [ALT, NEU, AUS] = process.argv.slice(2).map(p => path.resolve(p));
const HIER = import.meta.dirname;
const PROG = path.join(process.env.ProgramFiles, "Neurogram"), APP = path.join(PROG, "neurogram.exe"), NGR = path.join(PROG, "ngr.exe");
const DATEN = path.join(process.env.LOCALAPPDATA, "Neurogram"), EINST = path.join(DATEN, "einstellungen.json");
const CLAUDE = path.join(os.homedir(), ".claude"), NOTIZEN = path.join(os.homedir(), "Documents", "Notizen");
const warte = ms => new Promise(r => setTimeout(r, ms));
fs.mkdirSync(AUS, { recursive: true });

const bericht = [];
let fehler = 0, nr = 0;
function notiere(ok, was, mehr = "") {
  const z = `${ok === null ? "–" : ok ? "✓" : "✗"} ${was}${mehr ? ": " + mehr : ""}`;
  if (ok === false) fehler++;
  bericht.push(z); console.log(z);
  fs.writeFileSync(path.join(AUS, "bericht.txt"), bericht.join("\n") + "\n");
}
const soll = (ok, was, mehr) => notiere(!!ok, was, mehr);
/** One part of the test; if it breaks, the others still run. */
async function teil(name, tun) {
  console.log(`\n=== ${name}`); bericht.push("", name);
  let uhr;
  try {
    await Promise.race([tun(), new Promise((_, x) => { uhr = setTimeout(() => x(new Error("Hängt seit acht Minuten")), 480000); })]);
  } catch (e) {
    notiere(false, name, String(e.message || e).split("\n")[0]); schirm("fehler");
    if (/Fenster des Programms/.test(e.message)) process.exit(1); // nothing can be steered: the rest would only wait
  } finally { clearTimeout(uhr); }
}
const bildname = n => path.join(AUS, `${String(++nr).padStart(2, "0")}-${n}.png`);
function ps(was, wert = "", pid = 0) {
  const r = spawnSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", path.join(HIER, "fenster.ps1"), "-Was", was, "-Wert", wert || "x", "-Pid_", String(pid)], { encoding: "utf8", timeout: 60000 });
  if (r.status) throw new Error(`${was}: ${(r.stderr || r.stdout).trim().slice(0, 300)}`);
  return r.stdout.trim();
}
const schirm = n => { try { ps("bild", bildname(n)); } catch (e) { console.log("Kein Bild:", e.message); } };
const lies = d => JSON.parse(fs.readFileSync(d, "utf8").replace(/^\uFEFF/, ""));
async function bis(was, tun, sek = 60) {
  schritt(was);
  const ende = Date.now() + sek * 1000;
  let grund = "";
  for (;;) {
    const w = await Promise.resolve().then(tun).catch(e => { grund = String(e.message || e).replace(/\s+/g, " ").slice(0, 300); });
    if (w) return w;
    if (Date.now() > ende) throw new Error(`Nach ${sek} s nicht: ${was}${grund && " (" + grund + ")"}`);
    await warte(700);
  }
}
const autostart = () => { const r = spawnSync("reg", ["query", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run", "/v", "Neurogram"], { encoding: "utf8" }); return r.status ? "" : r.stdout.trim().split("\n").pop().trim(); };
async function installieren(datei, was) {
  const t = Date.now(), p = spawn(datei, ["/S"], { stdio: "ignore" });
  const code = await new Promise((r, x) => { p.on("exit", r); p.on("error", x); setTimeout(() => x(new Error("Der Installer hängt")), 180000).unref(); });
  soll(code === 0 && fs.existsSync(APP) && fs.existsSync(NGR), was, `Ende ${code}, ${Math.round((Date.now() - t) / 1000)} s`);
}

// The windows are steered through their debug port. WebView2 takes that from the environment or,
// where it leaves the environment aside, from this policy.
spawnSync("reg", ["add", "HKLM\\SOFTWARE\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments", "/v", "neurogram.exe", "/d", "--remote-debugging-port=9222", "/f"]);

// what is happening, also when the test is stopped from outside
function schritt(t) { console.log(`  … ${new Date().toISOString().slice(11, 19)} ${t}`); }

// --- the running program -------------------------------------------------------------------------
let prog = null, browser = null, meldungen = [];
async function starten(env = {}, args = []) {
  prog = spawn(APP, args, { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: "--remote-debugging-port=9222", ...env }, stdio: "ignore" });
  browser = await bis("Fenster des Programms", () => chromium.connectOverCDP("http://127.0.0.1:9222"), 90).catch(e => {
    console.log("Programm beendet:", prog.exitCode, "| Fenster:", offen().join(" | "));
    console.log(spawnSync("powershell", ["-NoProfile", "-Command", "Get-CimInstance Win32_Process | Where-Object Name -match 'neurogram|ngr|msedgewebview2' | ForEach-Object { '' + $_.ProcessId + ' ' + $_.CommandLine }; Get-NetTCPConnection -State Listen | Where-Object LocalPort -in 9222,47800 | Out-String"], { encoding: "utf8" }).stdout.slice(0, 6000));
    throw e;
  });
  const s = await seite("index.html");
  s.on("pageerror", e => meldungen.push(e.message));
  s.on("console", m => m.type() === "error" && meldungen.push(m.text()));
  await s.waitForFunction(() => !document.querySelector("#haupt").hidden || !document.querySelector("#assistent").hidden, null, { timeout: 60000 });
  return s;
}
const seiten = () => browser.contexts().flatMap(c => c.pages());
const seite = (teilname, sek = 30) => bis("Fenster " + teilname, () => seiten().find(p => p.url().includes(teilname) || (teilname === "index.html" && /localhost\/?([?#].*)?$/.test(p.url()))), sek);
async function beenden(env = {}) {
  spawnSync(NGR, ["beenden"], { env: { ...process.env, ...env }, timeout: 20000 });
  await browser?.close().catch(() => {});
  prog?.kill(); browser = prog = null;
  await warte(3000);
}
const offen = () => ps("sichtbar", "", prog.pid).split(/\r?\n/).filter(Boolean);
const gehe = async (s, id) => {
  await s.evaluate(b => { if (document.querySelector(`#nav button[data-b="${b}"]`).closest(".zu")) document.querySelector("#nav .gruppe").click(); }, id);
  await s.click(`#nav button[data-b="${id}"]`);
  await s.waitForSelector("#b-" + id);
  await warte(1500);
};
const foto = (s, n) => s.screenshot({ path: bildname(n) });

/** Calls to the tools exactly as an assistant makes them. */
function mcp(...rufe) {
  const zeilen = [{ jsonrpc: "2.0", id: 0, method: "initialize", params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "test", version: "1" } } }, { jsonrpc: "2.0", method: "notifications/initialized" },
    ...rufe.map(([method, params], i) => ({ jsonrpc: "2.0", id: i + 1, method, params }))];
  const r = spawnSync(NGR, ["werkzeuge"], { input: zeilen.map(z => JSON.stringify(z)).join("\n") + "\n", encoding: "utf8", timeout: 120000 });
  const a = r.stdout.split("\n").filter(z => z.trim().startsWith("{")).map(z => JSON.parse(z));
  return rufe.map((_, i) => { const x = a.find(z => z.id === i + 1); return x?.result ?? x?.error ?? { fehlt: r.stderr }; });
}
const text = r => (r.content || []).map(c => c.text).join("\n") || JSON.stringify(r);

// --- 1. the earlier version, in use ---------------------------------------------------------------
let vorher, altesProgramm;
await teil("1. Bisherige Version mit Wissen und Einstellungen", async () => {
  fs.mkdirSync(path.join(NOTIZEN, "Haus"), { recursive: true });
  fs.writeFileSync(path.join(NOTIZEN, "Haus", "Heizung.md"), "# Heizung\n\nTherme: Wartung jedes Jahr im Oktober. Siehe [[Keller]].\n");
  fs.writeFileSync(path.join(NOTIZEN, "Haus", "Keller.md"), "# Keller\n\nDer Wasserhahn zum Abstellen ist hinter der Tür.\n");
  fs.writeFileSync(path.join(NOTIZEN, "Haus", "Garten.md"), "# Garten\n\nDie Hecke wird im März geschnitten.\n");
  fs.mkdirSync(CLAUDE, { recursive: true });
  fs.writeFileSync(path.join(CLAUDE, "settings.json"), JSON.stringify({ permissions: { allow: ["Bash(ls)", "mcp__neurogram__erinnern"], deny: ["mcp__neurogram__loeschen"] } }, null, 2));
  await installieren(ALT, "Bisherige Version installiert");
  altesProgramm = fs.readFileSync(APP);
  const s = await starten();
  await foto(s, "alt-erster-start");
  await s.evaluate(ordner => { Object.assign(E, { notizen: ordner, suchmodell: "", nachsortieren: false, sprache: "de", autostart: true, updates: false, einblenden_anzahl: 4 }); return invoke("einrichten", { auswahl: { einstellungen: E, uebernehmen: false } }); }, NOTIZEN);
  await bis("Einrichtung fertig", () => lies(EINST).eingerichtet, 120);
  await bis("Dienst läuft", () => spawnSync(NGR, ["status"], { timeout: 20000 }).status === 0, 60);
  const [gemerkt] = mcp(["tools/call", { name: "merken", arguments: { titel: "Backup-Zeit", text: "Das Backup läuft seit Dezember um 3:00 Uhr nachts.", bereich: "Technik" } }]);
  soll(!gemerkt.isError, "Notiz mit dem alten Werkzeug gemerkt", text(gemerkt).slice(0, 80));
  await bis("Notizen eingelesen", () => /Oktober/.test(text(mcp(["tools/call", { name: "erinnern", arguments: { frage: "Therme Wartung" } }])[0])), 120);
  soll(true, "Notizordner eingelesen");
  await s.reload(); await warte(3000); await foto(s, "alt-uebersicht");
  vorher = { einst: lies(EINST), autostart: autostart() };
  soll(vorher.autostart, "Autostart war an", vorher.autostart);
});

// --- 2. the update, over the running program -------------------------------------------------------
await teil("2. Update bei laufendem Programm", async () => {
  await browser?.close().catch(() => {}); browser = null;
  // an assistant has the tools open all the while: that keeps ngr.exe in use
  const ki = spawn(NGR, ["werkzeuge"], { stdio: ["pipe", "ignore", "ignore"] }); await warte(1500);
  await installieren(NEU, "Neue Version darüber installiert");
  prog?.kill(); await warte(2000); meldungen = [];
  const s = await starten();
  soll(await s.evaluate(() => !document.querySelector("#haupt").hidden), "Start ohne neue Einrichtung");
  soll(ki.exitCode === null, "Offenes Werkzeug einer KI läuft durch"); ki.kill();
  await bis("Dienst läuft", () => spawnSync(NGR, ["status"], { timeout: 20000 }).status === 0, 90);
  const nachher = lies(EINST);
  const anders = Object.keys(vorher.einst).filter(k => JSON.stringify(vorher.einst[k]) !== JSON.stringify(nachher[k]) && nachher[k] !== undefined && typeof vorher.einst[k] !== "object");
  soll(!anders.length, "Einstellungen unverändert", anders.join(", "));
  soll(autostart() === vorher.autostart, "Autostart bleibt an");
  const [liste, neu, alt] = mcp(["tools/list", {}], ["tools/call", { name: "recall", arguments: { query: "Backup Uhr" } }], ["tools/call", { name: "erinnern", arguments: { frage: "Therme Wartung" } }]);
  const namen = (liste.tools || []).map(t => t.name);
  soll(["recall", "read", "remember", "change", "delete"].every(n => namen.includes(n)) && !namen.includes("erinnern"), "Werkzeuge heißen englisch", namen.join(", "));
  soll(/3:00/.test(text(neu)), "Gemerktes von vor dem Update gefunden (recall)");
  soll(/Oktober/.test(text(alt)), "Alter Werkzeugname geht noch (erinnern)");
  // a message to the AI while the service is off: the hook starts it and has to let the AI go on
  spawnSync(NGR, ["beenden", "--update"], { timeout: 20000 }); await warte(4000); // after a real quit no hook would start it
  const t0 = Date.now(), haken = spawnSync(NGR, ["einblenden"], { input: JSON.stringify({ session_id: "t", hook_event_name: "UserPromptSubmit", prompt: "Wann läuft das Backup in der Nacht?" }), encoding: "utf8", timeout: 30000 });
  soll(!haken.error && Date.now() - t0 < 10000, "Nachricht bei ausgeschaltetem Dienst hält die KI nicht auf", `${((Date.now() - t0) / 1000).toFixed(1)} s`);
  await bis("Dienst wieder da", () => spawnSync(NGR, ["status"], { timeout: 20000 }).status === 0, 60);
  soll(true, "Der Dienst ist danach da");
  const p = await bis("Erlaubnisse übernommen", () => { const p = lies(path.join(CLAUDE, "settings.json")).permissions; return p.allow.includes("mcp__neurogram__recall") && p; }, 30);
  soll(p.deny.includes("mcp__neurogram__delete") && p.allow.includes("Bash(ls)"), "Erlaubt und verboten gilt auch für die neuen Namen", JSON.stringify(p));
  schirm("neu-auf-dem-bildschirm");
});

// --- 3. all pages, learning, designs, languages ------------------------------------------------------
const haupt = () => seite("index.html");
await teil("3. Alle Seiten", async () => {
  const s = await haupt();
  const ids = await s.$$eval("#nav button[data-b]", b => b.map(x => x.dataset.b));
  for (const id of ids) {
    await gehe(s, id);
    const lang = (await s.innerText("#b-" + id)).length;
    soll(lang > 60, `Seite „${id}“`, `${lang} Zeichen`);
    await foto(s, "seite-" + id);
  }
  soll(ids.length === 11, "Elf Seiten in der Leiste", ids.join(", "));
  for (const [knopf, url] of [["#o-reader", "reader.html"], ["#o-grafik", "grafik.html"]]) {
    await s.click(knopf);
    const f = await seite(url); await warte(4000); await foto(f, url.split(".")[0]);
    soll((await f.innerText("body")).length > 10, `Fenster ${url}`);
  }
  schirm("reader-und-grafik");
  // closing asks; the answer is kept, so the window just closes from then on
  await s.bringToFront(); ps("zu", "", prog.pid);
  await s.waitForSelector(".dialog .dfuss", { timeout: 10000 }); await warte(500); await foto(s, "frage-beim-schliessen");
  await s.click(".dialog .schalter"); await s.getByRole("button", { name: "Weiterlaufen lassen" }).click(); await warte(2000);
  soll(lies(EINST).beim_schliessen === "weiter", "Antwort beim Schließen gemerkt");
  soll(!offen().length && prog.exitCode === null, "Fenster zu, Programm läuft weiter", offen().join(" | "));
  soll(!meldungen.length, "Keine Skriptfehler", meldungen.slice(0, 5).join(" | "));
});
await teil("4. Designs und Sprache", async () => {
  const s = await haupt();
  await s.evaluate(() => invoke("fenster_oeffnen", { wer: "haupt" })); await warte(1000);
  await gehe(s, "allgemein");
  for (const d of await s.$$eval(".designwahl button", b => b.map(x => x.dataset.d))) {
    await s.click(`.designwahl button[data-d="${d}"]`); await warte(900);
    soll(lies(EINST).design === d, `Design „${d}“ gewählt und gespeichert`);
    await foto(s, "design-" + d);
  }
  await s.evaluate(() => themaSetzen("hell")); await gehe(s, "uebersicht"); await foto(s, "design-kontrast-hell");
  await s.evaluate(() => themaSetzen("dunkel"));
  await gehe(s, "allgemein"); await s.click('.designwahl button[data-d="neurogram"]'); await warte(500);
  await s.evaluate(() => invoke("sprache_setzen", { code: "en" })); await warte(1500);
  await s.reload(); await warte(2500);
  soll(/Overview/.test(await s.innerText("#nav")), "Fenster auf Englisch"); await foto(s, "englisch");
  await s.evaluate(() => invoke("sprache_setzen", { code: "de" })); await s.reload(); await warte(2500);
  soll(/Übersicht/.test(await s.innerText("#nav")), "Zurück auf Deutsch");
});

// --- 5. the icon next to the clock --------------------------------------------------------------------
await teil("5. Klick auf das Symbol neben der Uhr", async () => {
  const s = await haupt();
  for (const [wahl, titel] of [["haupt", /Einstellungen/], ["reader", /Reader/], ["grafik", /Grafik|Graph/]]) {
    await s.evaluate(w => { E.symbol_klick = w; return invoke("einstellungen_speichern", { neu: { symbol_klick: w } }); }, wahl);
    await bis("Wahl gespeichert", () => lies(EINST).symbol_klick === wahl, 10);
    ps("zu", "", prog.pid); await warte(2000);
    let wie = ps("symbol", "", prog.pid);
    let da = await bis("Fenster offen", () => offen().find(t => titel.test(t)), 12).catch(() => null);
    if (!da) {
      schirm("symbol-" + wahl + "-ohne-wirkung");
      ps("symbol-nachricht", "", prog.pid);
      wie += "; der Mausklick traf nicht, geprüft mit der Nachricht von Windows";
      da = await bis("Fenster offen", () => offen().find(t => titel.test(t)), 12).catch(() => null);
    }
    soll(da, `Klick öffnet „${wahl}“`, `${da || "nichts"} (${wie})`);
    await warte(1500); schirm("symbol-" + wahl);
  }
  await s.evaluate(() => invoke("fenster_oeffnen", { wer: "haupt" }));
});

// --- 6. problems at the bottom left --------------------------------------------------------------------
await teil("6. Anzeige von Problemen", async () => {
  const s = await haupt();
  const lage = () => s.evaluate(() => PROBLEME.map(p => p.id));
  const zeigen = async (id, name) => {
    await bis("Problem " + id, async () => (await lage()).includes(id), 100);
    await s.click("#status .lage"); await warte(1500);
    await foto(s, "problem-" + name);
    return s.evaluate(i => PROBLEME.find(p => p.id === i).titel, id);
  };
  spawnSync(NGR, ["beenden", "--update"], { timeout: 20000 }); // only the service: after a real quit the window goes too
  soll(true, "Dienst aus wird gezeigt", await zeigen("dienst", "dienst"));
  await s.getByRole("button", { name: "Dienst starten" }).first().click();
  await bis("Dienst wieder da", async () => !(await lage()).includes("dienst"), 90);
  soll(true, "Knopf „Dienst starten“ behebt es");

  await s.evaluate(() => speichern({ server: { name: "Werkstatt", adresse: "http://127.0.0.1:9", schluessel: "ng_0", suchen: true, schreiben: false, art: "team" } }));
  await warte(4000);
  mcp(["tools/call", { name: "recall", arguments: { query: "Backup" } }]);
  soll(true, "Server nicht erreichbar wird gezeigt", await zeigen("server", "server"));
  await s.evaluate(() => speichern({ server: null }));
  await bis("Meldung weg", async () => !(await lage()).includes("server"), 90);

  await s.evaluate(() => speichern({ suchmodell: "multilingual-e5-small" }));
  await warte(4000);
  mcp(["tools/call", { name: "recall", arguments: { query: "Backup" } }]);
  soll(true, "Fehlendes Suchmodell wird gezeigt", await zeigen("modell", "suchmodell"));
  await s.getByRole("button", { name: "Herunterladen" }).first().click();
  await bis("Suchmodell läuft", async () => !(await lage()).includes("modell") && s.evaluate(() => !!S && !S.modell_fehler && S.suchmodell === "multilingual-e5-small"), 400);
  soll(true, "Knopf „Herunterladen“ behebt es");
  const [sinn] = await bis("Suche nach Bedeutung", () => { const r = mcp(["tools/call", { name: "recall", arguments: { query: "Wann läuft die Datensicherung?", limit: 1 } }]); return /3:00/.test(text(r[0])) && r; }, 180);
  soll(sinn, "Suche nach Bedeutung findet die Notiz");
  // processor time of the service for five messages to an AI, once everything is loaded
  const rechenzeit = () => Number(spawnSync("powershell", ["-NoProfile", "-Command", "((Get-Process ngr | Sort-Object CPU -Descending)[0].CPU).ToString([Globalization.CultureInfo]::InvariantCulture)"], { encoding: "utf8", timeout: 60000 }).stdout);
  await warte(5000);
  const vorher = rechenzeit();
  for (const [i, prompt] of ["Wann läuft die Datensicherung in der Nacht?", "Was muss ich an der Therme im Herbst machen?", "Wo stelle ich im Haus das Wasser ab?", "Wann wird die Hecke im Garten geschnitten?", "Wie spät startet das Backup genau?"].entries())
    spawnSync(NGR, ["einblenden"], { input: JSON.stringify({ session_id: `last-${i}`, hook_event_name: "UserPromptSubmit", prompt }), timeout: 30000 });
  const je = (rechenzeit() - vorher) / 5;
  soll(je >= 0 && je < 1, "Eine Nachricht an die KI beschäftigt den Rechner nur kurz", `${je.toFixed(2)} s Rechenzeit je Nachricht`);
});
await teil("7. Lernen ohne Anmeldung bei Claude Code", async () => {
  const s = await haupt();
  await gehe(s, "lernen");
  await s.locator('#b-lernen button[data-w="claude"]').first().click(); await warte(1500);
  await foto(s, "lernen-frage-vor-claude");
  await s.keyboard.press("Escape"); await warte(500);
  // the overview of an area with three notes is due at once, a chat only after it has been quiet for a while
  await s.evaluate(() => speichern({ verdichten: "claude" })); await warte(5000);
  await bis("Dienst wieder da", () => spawnSync(NGR, ["status"], { timeout: 20000 }).status === 0, 60);
  await s.evaluate(() => invoke("dienst", { pfad: "/helfer", daten: {} }));
  await bis("Problem beim Lernen", () => s.evaluate(() => PROBLEME.some(p => p.id === "lernen")), 90)
    .finally(async () => console.log(JSON.stringify(await s.evaluate(() => ({ helfer: S.helfer, fehler: S.helfer_fehler, laeuft: S.helfer_laeuft })))));
  const titel = await s.evaluate(() => PROBLEME.find(p => p.id === "lernen").titel);
  await s.click("#status .lage"); await warte(1500); await foto(s, "problem-lernen");
  soll(/nicht angemeldet/.test(titel), "Fehlende Anmeldung wird erkannt", titel);
  await s.getByRole("button", { name: "Jetzt anmelden" }).first().click(); await warte(15000);
  await foto(s, "jetzt-anmelden-fenster");
  schirm("jetzt-anmelden");
  notiere(null, "„Jetzt anmelden“ gedrückt: siehe Bild, ohne Konto endet der Test hier");
  spawnSync("taskkill", ["/F", "/IM", "claude.exe"]);
  await s.evaluate(() => speichern({ verdichten: "aus" }));
});

// --- 8. a game ------------------------------------------------------------------------------------------
await teil("8. Spiel erkannt und Hinweis", async () => {
  const spiel = "C:\\XboxGames\\Testspiel\\Content\\Testspiel.exe", ki = path.join(os.tmpdir(), "ki", "claude.exe");
  ps("spiel-bauen", spiel); fs.mkdirSync(path.dirname(ki), { recursive: true }); fs.copyFileSync(spiel, ki);
  const s = await haupt();
  const k = spawn(ki, { stdio: "ignore" }); await warte(3000);
  const g = spawn(spiel, { stdio: "ignore" }); await warte(3000);
  try {
    ps("nach-vorn");
    const u = await bis("Spiel erkannt", () => s.evaluate(() => S && S.umfeld && S.umfeld.spiel && S.umfeld), 60);
    soll(u.spiel.name === "Testspiel", "Spiel im Fenster erkannt", JSON.stringify(u));
    const h = await seite("spielhinweis.html", 40); await warte(1200);
    soll(/Testspiel/.test(await h.innerText("body")), "Hinweis erscheint", (await h.innerText("body")).replace(/\s+/g, " ").slice(0, 160));
    schirm("spiel-hinweis");
  } finally { g.kill(); k.kill(); }
  await bis("Spielende erkannt", () => s.evaluate(() => S && S.umfeld && !S.umfeld.spiel), 60);
  soll(true, "Ende des Spiels erkannt");
});
await beenden();

// --- 9. the very first start, with its own data folder ----------------------------------------------------
await teil("9. Tutorial beim ersten Start", async () => {
  const neu = path.join(os.tmpdir(), "neu"), env = { NEUROGRAM_DATEN: path.join(neu, "daten"), NEUROGRAM_PORT: "47822", NEUROGRAM_HEIM: path.join(neu, "heim"), NEUROGRAM_CLAUDE_ORDNER: path.join(neu, "heim", ".claude"), NEUROGRAM_VERLAEUFE: path.join(neu, "heim", ".claude", "projects") };
  for (const o of Object.values(env).filter(v => v.includes(neu))) fs.mkdirSync(o, { recursive: true });
  meldungen = [];
  const s = await starten(env);
  soll(await s.evaluate(() => !document.querySelector("#assistent").hidden), "Tutorial öffnet sich von selbst");
  await foto(s, "tutorial-englisch");
  await s.selectOption(".sprachecke select", "de"); await warte(2500);
  const n = await s.$$eval("#schrittliste li", l => l.map(x => x.textContent));
  soll(n.length === 9, "Neun Schritte", n.join(", "));
  for (let i = 0; i < 7; i++) {
    await warte(900); await foto(s, `tutorial-${i + 1}`);
    if (n[i] === "Suche") { await s.click('.stufe:has-text("Klein und sparsam")'); await warte(600); }
    if (i < 6) await s.click("#weiter");
  }
  soll(!fs.existsSync(path.join(env.NEUROGRAM_CLAUDE_ORDNER, "settings.json")), "Bis zum Überblick wurde nichts verändert");
  await s.click("#weiter"); await warte(2500); await foto(s, "tutorial-8");
  const ende = Date.now() + 600000;
  while (Date.now() < ende && !(await s.isEnabled("#weiter"))) await warte(1500);
  await warte(500);
  const knopf = await s.innerText("#weiter");
  soll(!/versuchen/.test(knopf) && await s.isEnabled("#weiter"), "Einrichtung läuft durch", knopf);
  if (await s.$eval("#schrittliste li.an", x => x.textContent) !== n[8]) await s.click("#weiter");
  await warte(1500); await foto(s, "tutorial-9");
  await s.click("#weiter"); await s.waitForSelector("#haupt:not([hidden])"); await warte(5000); await foto(s, "nach-dem-tutorial");
  const e = lies(path.join(env.NEUROGRAM_DATEN, "einstellungen.json"));
  soll(e.eingerichtet && !e.autostart && !autostart(), "Autostart ist aus");
  soll(e.lernen === "aus" && e.symbol_klick === "haupt", "Lernen mit KI ist aus, Klick öffnet Einstellungen");
  soll(!meldungen.length, "Keine Skriptfehler", meldungen.slice(0, 5).join(" | "));
  await beenden(env);
});

// --- 10. the update a person clicks: look, fetch, check, install, start again ------------------------------
// GitHub's newest release is the earlier version here, so the new program is made to believe it is older still.
await teil("10. Update mit einem Klick in „Allgemein“", async () => {
  const dort = path.basename(ALT).match(/\d+\.\d+\.\d+/)[0];
  const hier = spawnSync("powershell", ["-NoProfile", "-Command", `(Get-Item "${APP}").VersionInfo.ProductVersion`], { encoding: "utf8" }).stdout.trim();
  const alt = "0.0." + "1".padStart(hier.length - 4, "0"), b = fs.readFileSync(APP);
  let stellen = 0;
  for (let i = b.indexOf(hier); i >= 0; i = b.indexOf(hier, i + 1)) { b.write(alt, i, "latin1"); stellen++; }
  fs.writeFileSync(APP, b);
  const vorherEinst = fs.readFileSync(EINST, "utf8");
  let s = await starten();
  await gehe(s, "allgemein");
  const phase = () => s.getAttribute("#update-leiste", "data-phase");
  await bis("Leiste findet die neueste Version", async () => {
    if (await phase() === "neu") return true;
    if (await phase() !== "sucht") await s.click("#update-leiste .uknoepfe button >> nth=0"); // GitHub can turn a shared machine away for a while
    await warte(4000);
  }, 180);
  soll(await s.evaluate(() => UPDATE.stand.hier) === alt, "Programm hält sich für älter", `${alt}, ${stellen} Stellen`);
  soll((await s.innerText("#update-leiste b")).includes(dort), "Leiste nennt die neueste Version", await s.innerText("#update-leiste b"));
  await foto(s, "update-gefunden");
  const war = prog; prog = null;
  await s.click("#update-leiste .uknoepfe .pri");
  const gesehen = new Set();
  for (let i = 0; i < 1200 && war.exitCode === null; i++) {
    const p = await phase().catch(() => null);
    if (p && !gesehen.has(p)) { gesehen.add(p); await foto(s, "update-" + p).catch(() => {}); }
    if (p === "fehler") throw new Error(await s.innerText("#update-leiste b"));
    await warte(100);
  }
  soll(war.exitCode !== null, "Programm macht Platz für den Installer", [...gesehen].join(", "));
  await browser?.close().catch(() => {}); browser = null;
  await bis("Neueste Version installiert", () => !fs.readFileSync(APP).includes(alt), 120);
  browser = await bis("Programm startet von selbst wieder", () => chromium.connectOverCDP("http://127.0.0.1:9222"), 120);
  s = await seite("index.html");
  await s.waitForFunction(() => !document.querySelector("#haupt").hidden, null, { timeout: 60000 });
  soll(fs.readFileSync(APP).equals(altesProgramm), "Installiert ist genau das Programm der neuesten Version");
  soll(await s.evaluate(() => L.version) === dort, "Danach läuft die neueste Version", await s.evaluate(() => L.version));
  soll(JSON.parse(vorherEinst).notizen === lies(EINST).notizen && lies(EINST).eingerichtet, "Einstellungen sind noch da");
  await bis("Dienst läuft", () => spawnSync(NGR, ["status"], { timeout: 20000 }).status === 0, 90);
  soll(/3:00/.test(text(mcp(["tools/call", { name: "recall", arguments: { query: "Backup Uhr" } }])[0])), "Wissen ist noch da");
  await foto(s, "nach-dem-update");
});
await beenden();

// --- 11. back to the earlier version, then away with it -----------------------------------------------------
await teil("11. Zurück zur bisherigen Version und Entfernen", async () => {
  await installieren(ALT, "Bisherige Version wieder darüber installiert");
  await starten();
  await bis("Dienst läuft", () => spawnSync(NGR, ["status"], { timeout: 20000 }).status === 0, 90);
  const r = text(mcp(["tools/call", { name: "erinnern", arguments: { frage: "Backup Uhr" } }])[0]);
  soll(/3:00/.test(r), "Wissen ist auch in der bisherigen Version noch da");
  await beenden();
  await installieren(NEU, "Neue Version erneut installiert");
  await starten();
  await bis("Dienst läuft", () => spawnSync(NGR, ["status"], { timeout: 20000 }).status === 0, 90);
  spawnSync(NGR, ["beenden"], { timeout: 20000 });
  const laufend = () => spawnSync("tasklist", ["/FO", "CSV", "/NH"], { encoding: "utf8" }).stdout.split("\n").filter(z => /^"(neurogram|ngr)\.exe"/i.test(z));
  await bis("Alles beendet", () => !laufend().length, 20).catch(() => {});
  soll(!laufend().length, "Beenden lässt keinen neurogram- oder ngr-Prozess zurück", laufend().join(" | "));
  await browser?.close().catch(() => {}); browser = prog = null;
  const weg = fs.readdirSync(PROG).find(d => /^uninstall.*\.exe$/i.test(d));
  execFileSync(path.join(PROG, weg), ["/S"], { timeout: 120000 });
  await bis("Programm entfernt", () => !fs.existsSync(APP), 60); await warte(4000);
  soll(fs.existsSync(path.join(DATEN, "neurogram.ng")), "Entfernt, das Wissen bleibt liegen");
  soll(!/ngr\.exe/.test(fs.readFileSync(path.join(CLAUDE, "settings.json"), "utf8")), "Einträge in Claude Code sind weg");
  soll(!autostart(), "Autostart-Eintrag ist weg");
});

try { fs.copyFileSync(path.join(DATEN, "protokoll.log"), path.join(AUS, "protokoll.log")); } catch {}
notiere(null, `${bericht.filter(z => z.startsWith("✓")).length} bestanden, ${fehler} nicht`);
process.exit(fehler ? 1 : 0);
