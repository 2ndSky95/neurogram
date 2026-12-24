// Quitting and removing: the question when the window is closed, the rows on "Allgemein".
// Loaded before einstellungen.js and uses its helpers only when something is shown.

const OHNE_GEDAECHTNIS = () => T("Auch im Hintergrund ist dann alles aus. Deine KI arbeitet normal weiter, hat aber kein Gedächtnis, bis du Neurogram wieder öffnest.");

let schliessFrage = null;
/** The window should close: keep running, or quit? Closing the question itself leaves the window open. */
function schliessenFragen() {
  invoke("schliessen_da");
  if (schliessFrage?.isConnected) return;
  let merken = false;
  const weiter = el("button.btn.pri", { text: T("Weiterlaufen lassen") }), ganz = el("button.btn", { text: T("Ganz beenden") });
  const zu = fensterchen(T("Neurogram ganz beenden oder weiterlaufen lassen?"), [
    schritt("play", T("Weiterlaufen lassen"), T("Das Fenster geht zu, das kleine Symbol neben der Uhr bleibt. Deine KI kann sich weiter erinnern.")),
    schritt("x", T("Ganz beenden"), OHNE_GEDAECHTNIS()),
    el("div.zeile", {}, schalter(false, v => { merken = v; }), el("span", { text: T("Nicht mehr fragen") })),
  ], [ganz, weiter]);
  schliessFrage = weiter;
  const antwort = async jaGanz => {
    zu();
    if (merken) E.beim_schliessen = jaGanz ? "beenden" : "weiter";
    if (aktiv === "allgemein" && merken && !imAssistent) zeigeBereich("allgemein");
    try { await invoke("schliessen", { ganz: jaGanz, merken }); } catch (e) { melde(TF(String(e)), true); }
  };
  weiter.onclick = () => antwort(false);
  ganz.onclick = () => antwort(true);
  weiter.focus();
}
hoeren("schliessen", schliessenFragen);

/** Two rows: what closing the window means, and quitting right away. */
function schliessenZeile() {
  return opt(T("Wenn du das Fenster schließt"), T("Weiterlaufen heißt: Deine KI kann sich weiter erinnern. Beenden heißt: Auch im Hintergrund ist alles aus, bis du Neurogram wieder öffnest."),
      segment([["fragen", T("Fragen")], ["weiter", T("Weiterlaufen")], ["beenden", T("Beenden")]], E.beim_schliessen || "fragen", v => speichern({ beim_schliessen: v })));
}
function beendenZeile() {
  const knopf = el("button.btn.klein", { text: T("Ganz beenden") });
  knopf.onclick = () => invoke("ganz_beenden");
  return opt(T("Neurogram beenden"), OHNE_GEDAECHTNIS(), knopf);
}

function entfernenZeile() {
  const knopf = el("button.btn.klein", {}, ico("trash"), T("Entfernen"));
  knopf.onclick = entfernenFragen;
  return opt(T("Neurogram entfernen"), T("Stellt den Zustand von vorher wieder her: Einträge in deinen KI-Programmen, Autostart und Modelle verschwinden. Deine Notizen bleiben."), knopf);
}
async function entfernenFragen() {
  const windows = !L.system || L.system === "windows";
  const wissen = !windows && await invoke("wissen_da");
  let loeschen = false;
  const ab = el("button.btn.pri", { text: T("Abbrechen") }), ja = el("button.btn", { text: T("Entfernen") });
  const zu = fensterchen(T("Neurogram von diesem Computer entfernen?"), [
    schritt("undo", T("Was passiert"), T("Stellt den Zustand von vorher wieder her: Einträge in deinen KI-Programmen, Autostart und Modelle verschwinden. Deine Notizen bleiben.")),
    windows ? el("p.dtext", { text: T("Gleich öffnet sich das Deinstallieren von Windows. Dort entscheidest du auch, ob das gelernte Wissen bleibt.") }) : null,
    wissen ? opt(T("Auch das gelernte Wissen löschen"), T("Alles, was sich deine KI gemerkt hat, ist dann für immer weg. Ist das aus, bleibt es für später liegen."), schalter(false, v => { loeschen = v; })) : null,
  ].filter(Boolean), [ja, ab]);
  ab.onclick = zu;
  ja.onclick = async () => {
    ja.disabled = ab.disabled = true;
    ja.textContent = T("Neurogram wird entfernt …");
    try {
      const b = await invoke("entfernen", { wissen: loeschen });
      zu();
      if (!b.uebergeben) entferntZeigen(b);
    } catch (e) { zu(); melde(TF(String(e)), true); }
  };
  ab.focus();
}
/** Linux and Mac: everything is undone, only the program itself is left. The window has nothing else to offer now. */
function entferntZeigen(b) {
  const kopie = b.befehl && el("button.btn.klein", {}, ico("kopie"), T("Kopieren"));
  if (kopie) kopie.onclick = () => navigator.clipboard.writeText(b.befehl).then(() => melde(T("Kopiert")));
  const fertig = el("button.btn.pri", { text: T("Neurogram beenden") });
  fertig.onclick = () => invoke("ganz_beenden");
  const letztes = b.befehl ? T("Zum Schluss gib das im Terminal ein, dann ist auch das Programm selbst weg:")
    : L.system === "macos" ? T("Zum Schluss zieh Neurogram aus dem Ordner „Programme“ in den Papierkorb.") : T("Lösche zum Schluss noch das Programm selbst.");
  fensterchen(T("Fast geschafft"), [
    el("p.dtext", { text: T("Alles ist zurückgesetzt. Starte offene KI-Programme einmal neu.") }),
    el("p.dtext", { text: letztes }),
    kopie ? el("div.satz", {}, el("code", { text: b.befehl }), kopie) : null,
    b.notizen ? el("p.dtext", { text: T("Notizen, die es nur in Neurogram gab, liegen jetzt hier: {0}", b.notizen) }) : null,
    b.wissen ? el("p.dtext", { text: T("Das gelernte Wissen liegt hier: {0}", b.wissen) }) : null,
    b.fehler.length ? el("p.dtext", { text: T("Nicht geklappt hat: {0}", b.fehler.join(" · ")) }) : null,
  ].filter(Boolean), [fertig]);
  // whichever way this window goes, the program ends
  const schleier = fertig.closest(".schleier");
  new MutationObserver((_, o) => { if (!schleier.isConnected) { o.disconnect(); invoke("ganz_beenden"); } }).observe(document.body, { childList: true });
  fertig.focus();
}
