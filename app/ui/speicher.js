// Graphics memory: the small gauge in the side bar and the two switches for games on "Allgemein".
// Loaded before einstellungen.js and uses its helpers only when something is shown.

let gspeicher = null;
/** The user chose to wait: free the memory once the assistant has been quiet for a while. */
let freiSpaeter = false;
/** An assistant that asked something this recently is at work. */
const KI_AKTIV_S = 300;
const kiAktiv = () => S && S.ki_vor_s != null && S.ki_vor_s < KI_AKTIV_S;
const speicherGeladen = () => !!S && !S.aus && (S.geladen || !!S.nachsortierer || !!S.lernmodell);

async function jetztFreigeben() {
  freiSpaeter = false;
  try { await invoke("speicher_frei"); melde(T("Der Speicher ist frei. Die nächste Frage lädt das Modell wieder.")); }
  catch (e) { melde(TF(String(e)), true); }
  await statusHolen();
}
/** The button: frees at once, or asks first while an assistant is at work. */
async function grafikFreigeben() {
  await statusHolen();
  if (!speicherGeladen()) return;
  // already waiting: a second click means now
  if (!kiAktiv() || freiSpaeter) return jetztFreigeben();
  const warten = el("button.btn.pri", { text: T("Warten, bis die KI fertig ist") });
  const trotzdem = el("button.btn", { text: T("Trotzdem freigeben") });
  const zu = fensterchen(T("Deine KI arbeitet gerade mit Neurogram"), [
    el("p.dtext", { text: T("Du kannst den Grafikspeicher trotzdem freigeben, es geht nichts verloren. Bei der nächsten Frage der KI lädt Neurogram das Suchmodell aber wieder: Diese Antwort dauert ein paar Sekunden länger, und der Speicher ist erneut belegt.") }),
    el("p.dtext", { text: T("Wenn du wartest, gibt Neurogram ihn von selbst frei, sobald die KI {0} Minuten nichts gefragt hat.", KI_AKTIV_S / 60) }),
  ], [trotzdem, warten]);
  trotzdem.onclick = () => { zu(); jetztFreigeben(); };
  warten.onclick = () => { zu(); freiSpaeter = true; speicherZeigen(); };
}

/** Called with every status: how much the card has, how much of it Neurogram holds, and a button to free it. */
function speicherZeigen() {
  const platz = $("#speicher-platz"), m = S && !S.aus && S.speicher;
  if (!platz) return;
  if (freiSpaeter && !S.aus) {
    if (!speicherGeladen()) freiSpaeter = false;
    else if (!kiAktiv()) { jetztFreigeben(); return; }
  }
  // no card, or the search does not run on it: nothing to say
  if (!m || !E.grafikkarte || (!E.suchmodell && !S.lernmodell)) { platz.replaceChildren(); gspeicher = null; return; }
  if (!gspeicher) {
    const kopf = el("button.gs-kopf", { type: "button" }, ico("chip"), el("span", { text: T("Grafikspeicher") }), el("em"));
    kopf.onclick = () => zeigeBereich("allgemein");
    const knopf = el("button.btn.klein", { title: T("Jetzt freigeben") }, ico("frei"), el("span", { text: T("Jetzt freigeben") }));
    knopf.onclick = async () => { knopf.disabled = true; try { await grafikFreigeben(); } finally { knopf.disabled = false; } };
    gspeicher = { kopf, knopf, balken: el("i"), text: el("span.gs-text") };
    platz.replaceChildren(el("div.gspeicher", {}, kopf, el("div.leistebalken", {}, gspeicher.balken), gspeicher.text, knopf));
  }
  const { kopf, knopf, balken, text } = gspeicher, geladen = speicherGeladen(), spiel = S.umfeld?.spiel;
  $("em", kopf).textContent = grafikGroesse(m.gesamt_mb);
  balken.style.width = Math.min(100, m.eigen_mb / m.gesamt_mb * 100) + "%";
  text.textContent = (m.eigen_mb < 10 ? T("Neurogram belegt gerade nichts.") : T("Neurogram belegt {0}.", grafikGroesse(m.eigen_mb)))
    + (spiel && !geladen ? " " + T("Platz für {0} gemacht.", spiel.name) : "")
    + (freiSpaeter ? " " + T("Wird frei, sobald die KI ruht.") : "");
  kopf.title = `${m.karte}\n${text.textContent}`;
  knopf.hidden = !geladen;
}

/** Making room for games, and the note while one runs. Only Windows tells us about games. */
function spieleZeilen() {
  if (L.system && L.system !== "windows") return [];
  return [
    opt(T("Platz machen für Spiele"), T("Läuft ein Spiel oder ein Programm im Vollbild und die KI fragt nichts, gibt Neurogram Arbeits- und Grafikspeicher frei. Danach ist es von selbst wieder bereit."), feldSchalter("frei_vollbild")),
    opt(T("Hinweis beim Spielen"), T("Meldet sich einmal kurz, wenn du ein Spiel startest und ein KI-Programm noch offen ist."), feldSchalter("spiel_hinweis")),
    opt(T("Mehr Spiele erkennen"), T("Lädt einmal in der Woche eine Liste mit Tausenden Spielen direkt bei Discord. Discord sieht dabei deine IP-Adresse. Ein Discord-Konto brauchst du nicht."), feldSchalter("spiele_discord")),
  ];
}
