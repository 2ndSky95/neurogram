// Graphics memory: the small gauge in the side bar and the two switches for games on "Allgemein".
// Loaded before einstellungen.js and uses its helpers only when something is shown.

let gspeicher = null;
/** Called with every status: how much the card has, how much of it Neurogram holds, and a button to free it. */
function speicherZeigen() {
  const platz = $("#speicher-platz"), m = S && !S.aus && S.speicher;
  if (!platz) return;
  // no card, or the search does not run on it: nothing to say
  if (!m || !E.grafikkarte || (!E.suchmodell && !S.lernmodell)) { platz.replaceChildren(); gspeicher = null; return; }
  if (!gspeicher) {
    const kopf = el("button.gs-kopf", { type: "button" }, ico("chip"), el("span", { text: T("Grafikspeicher") }), el("em"));
    kopf.onclick = () => zeigeBereich("allgemein");
    const knopf = el("button.btn.klein", { text: T("Jetzt freigeben") });
    knopf.onclick = async () => {
      knopf.disabled = true;
      try { await invoke("speicher_frei"); melde(T("Der Speicher ist frei. Die nächste Frage lädt das Modell wieder.")); }
      catch (e) { melde(TF(String(e)), true); }
      await statusHolen();
      knopf.disabled = false;
    };
    gspeicher = { kopf, knopf, balken: el("i"), text: el("span.gs-text") };
    platz.replaceChildren(el("div.gspeicher", {}, kopf, el("div.leistebalken", {}, gspeicher.balken), gspeicher.text, knopf));
  }
  const { kopf, knopf, balken, text } = gspeicher, geladen = S.geladen || !!S.nachsortierer || !!S.lernmodell, spiel = S.umfeld?.spiel;
  $("em", kopf).textContent = grafikGroesse(m.gesamt_mb);
  balken.style.width = Math.min(100, m.eigen_mb / m.gesamt_mb * 100) + "%";
  text.textContent = (m.eigen_mb < 10 ? T("Neurogram belegt gerade nichts.") : T("Neurogram belegt {0}.", grafikGroesse(m.eigen_mb)))
    + (spiel && !geladen ? " " + T("Platz für {0} gemacht.", spiel.name) : "");
  kopf.title = `${m.karte}\n${text.textContent}`;
  knopf.hidden = !geladen;
}

/** Making room for games, and the note while one runs. Only Windows tells us about games. */
function spieleZeilen() {
  if (L.system && L.system !== "windows") return [];
  return [
    opt(T("Platz machen für Spiele"), T("Läuft ein Spiel oder ein Programm im Vollbild und die KI fragt nichts, gibt Neurogram Arbeits- und Grafikspeicher frei. Danach ist es von selbst wieder bereit."), feldSchalter("frei_vollbild")),
    opt(T("Hinweis beim Spielen"), T("Meldet sich einmal kurz, wenn du ein Spiel startest und Claude oder ein anderes KI-Werkzeug noch offen ist."), feldSchalter("spiel_hinweis")),
  ];
}
