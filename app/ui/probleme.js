// What is wrong right now, and the way out of it. The line at the bottom left names the first
// problem; a click leads to the page it belongs to, where a box at the top explains it and offers
// the button that puts it right. Loaded before einstellungen.js and uses its helpers.

/** { id, wohin, titel, text, knoepfe: [[label, action, busy label]], betrifft?, warten? }; `warten`: passes by itself. */
let PROBLEME = [];
// The service is away for some seconds whenever it restarts with new settings: only longer counts.
const DIENST_GEDULD_MS = 30000;
let dienstAusSeit = null, serverGeprueft = 0;

/** A message of the program as a sentence, so that more text can follow it. */
const satz = t => TF(t).replace(/[^.!?。।]$/, "$&.");
const kurzWarten = ms => new Promise(r => setTimeout(r, ms));

function problemeNeu() {
  const p = [];
  if (!S.aus) dienstAusSeit = null;
  else {
    dienstAusSeit ??= Date.now();
    if (Date.now() - dienstAusSeit > DIENST_GEDULD_MS) p.push({ id: "dienst", wohin: "allgemein", titel: T("Der Hintergrund-Dienst läuft nicht"),
      text: T("Ohne ihn bekommt deine KI nichts aus dem Gedächtnis, und es wird nichts eingelesen."),
      knoepfe: [[T("Dienst starten"), dienstStarten, T("Dienst startet …")]] });
  }
  if (S.suchmodell && S.modell_fehler) {
    // the title already says that it does not load: only the reason follows
    const fehlt = L.modelle.some(m => m.name === S.suchmodell && !m.da);
    p.push({ id: "modell", wohin: "modelle", titel: T("Das Suchmodell lädt nicht"),
      text: satz(fehlt ? T("Nicht geladen") : S.modell_fehler.replace(/^Suchmodell .+? nicht geladen: /, "")) + " " + T("Bis dahin sucht Neurogram nur nach gleichen Wörtern."),
      knoepfe: [fehlt ? [T("Herunterladen"), () => laden(S.suchmodell, modellNochmal), T("Lädt …")] : [T("Erneut versuchen"), modellNochmal, T("Versucht es …")]] });
  }
  const f = S.helfer_fehler;
  if (f && (E.lernen !== "aus" || E.verdichten !== "aus")) p.push({ id: "lernen", wohin: "lernen", ...lernProblem(f) });
  if (S.geteilt && S.geteilt.fehler) {
    p.push({ id: "server", wohin: "server", titel: T("{0} ist nicht erreichbar", S.geteilt.name),
      text: satz(S.geteilt.fehler) + " " + T("Die Suche auf diesem PC geht normal weiter. Prüfe, ob der Server läuft und ob Adresse und Schlüssel unten stimmen."),
      knoepfe: [[T("Erneut verbinden"), serverNochmal, T("Prüft …")]] });
    serverStillPruefen();
  }
  // what needs the user comes before what passes by itself
  PROBLEME = [...p.filter(x => !x.warten), ...p.filter(x => x.warten)];
  const box = $("#status"), zeile = $(".lage", box), erstes = PROBLEME[0];
  box.classList.toggle("problem", !!erstes);
  box.classList.toggle("warten", !!erstes && !!erstes.warten);
  box.onclick = erstes ? () => zumProblem(PROBLEME[0]) : null;
  zeile.onkeydown = erstes ? e => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); zumProblem(PROBLEME[0]); } } : null;
  for (const [k, v] of [["role", "button"], ["tabindex", "0"]]) erstes ? zeile.setAttribute(k, v) : zeile.removeAttribute(k);
}
function lernProblem({ text, art, wer, wartend }) {
  const nochmal = [T("Erneut versuchen"), lernenNochmal, T("Versucht es …")], a = ki(wer) || L.kis[0];
  switch (art) {
    case "anmelden": return { titel: T("{0} ist nicht angemeldet", a.programm),
      text: T("Zum Lernen nutzt Neurogram {0} auf diesem PC, und das ist nicht angemeldet. „Jetzt anmelden“ führt dich in drei kurzen Schritten hindurch.", a.programm),
      knoepfe: [[T("Jetzt anmelden"), async () => { if (await kiAnmelden(a.id)) await lernenNochmal(); }, T("Wartet auf den Browser …")], nochmal] };
    case "kontingent": return { warten: true, titel: T("{0}-Kontingent aufgebraucht", a.name),
      text: [T("Du musst nichts tun. Neurogram versucht es von selbst wieder."),
        E.lernen === wer ? T("Es merkt sich, welche Chats noch fehlen, und lernt sie nach. Nichts geht verloren, und dein PC rechnet nicht ersatzweise.") : "",
        E.lernen === wer && wartend ? T("Noch zu lernen: {0}.", T("{0} Chats", zahl(wartend))) : "",
        E.lernen === wer && E.merksaetze ? T("Deine Wünsche und Korrekturen merkt es sich weiter, das braucht keine KI.") : ""].filter(Boolean).join(" "),
      knoepfe: [nochmal] };
    case "fehlt": return { titel: T("{0} wurde nicht gefunden", a.programm),
      text: T("Zum Lernen braucht Neurogram {0} auf diesem PC. Installiere es, oder wähle unten eine andere KI, „Auf diesem PC“ oder „Aus“.", a.programm), knoepfe: [nochmal] };
    case "lokal": return { titel: T("Dein Sprachmodell antwortet nicht"), betrifft: () => $$(".opt", schreiberBox).find(o => $("input", o)),
      text: satz(text) + " " + T("Prüfe, ob das Programm dafür läuft und ob Adresse und Modell unten stimmen."), knoepfe: [nochmal] };
    default: return { titel: T("Das Lernen klappt gerade nicht"), text: satz(text), knoepfe: [nochmal] };
  }
}

/** Keeps the box on the open page in step with the problem: it appears, changes and goes by itself. */
function problemZeigen() {
  const sek = $(".bereich.an"), oben = sek && $(".kopf", sek);
  if (!oben) return; // the page is still being built
  const p = PROBLEME.find(x => x.wohin === aktiv), alt = $(".problem-box", sek);
  const kennung = p ? JSON.stringify([p.id, p.titel, p.text]) : "";
  if ((alt ? alt.dataset.k : "") === kennung) return;
  $$(".betroffen", sek).forEach(x => x.classList.remove("betroffen"));
  alt?.remove();
  if (!p) return;
  const knoepfe = p.knoepfe.map(([name, tun, dabei], i) => {
    const b = el("button.btn.klein" + (i || p.warten ? "" : ".pri"), { text: name });
    b.onclick = async () => {
      const alle = $$("button", b.parentElement);
      alle.forEach(x => (x.disabled = true)); b.textContent = dabei;
      try { await tun(); } catch (e) { melde(TF(String(e)), true); }
      alle.forEach(x => (x.disabled = false)); b.textContent = name;
    };
    return b;
  });
  oben.after(el("div.aufgabe.problem-box" + (p.warten ? ".warnung" : ".stoerung"), { "data-k": kennung, role: "status" }, ico("info", "gross"),
    el("div.wachs", {}, el("b", { text: p.titel }), el("span", { text: p.text })), el("div.a-knoepfe", {}, ...knoepfe)));
  p.betrifft?.()?.classList.add("betroffen");
}
async function zumProblem(p) {
  await zeigeBereich(p.wohin);
  const box = $(".problem-box");
  if (!box) return; // solved in the meantime
  box.scrollIntoView({ block: "nearest" });
  box.classList.add("zeigen");
  $("button", box)?.focus({ preventScroll: true });
}

// ---------- the ways out ----------
async function dienstStarten() {
  await invoke("dienst_starten");
  for (let i = 0; i < 40 && S.aus; i++) { await kurzWarten(1500); await statusHolen(); }
  melde(S.aus ? T("Der Dienst läuft nicht.") : T("Behoben"), S.aus);
}
async function modellNochmal() {
  // a search loads the model
  await frag("/suche", { frage: "Neurogram", n: 1, nur_lokal: true });
  await statusHolen();
  melde(S.modell_fehler ? TF(S.modell_fehler) : T("Behoben"), !!S.modell_fehler);
}
async function lernenNochmal() {
  await frag("/helfer");
  do { await kurzWarten(1500); await statusHolen(); } while (S.helfer_laeuft);
  if (S.aus) return;
  const f = S.helfer_fehler;
  melde(f ? lernProblem(f).titel : T("Behoben"), !!f);
}
async function serverNochmal() {
  await frag("/server_pruefen", { server: E.server });
  await statusHolen();
  melde(T("Behoben"));
}
/** The service notices only at the next search that the server is back: ask once a minute meanwhile. */
function serverStillPruefen() {
  if (Date.now() - serverGeprueft < 60000 || !E.server) return;
  serverGeprueft = Date.now();
  frag("/server_pruefen", { server: E.server }).catch(() => {});
}
