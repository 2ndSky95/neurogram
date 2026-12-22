// First start: a tutorial that explains Neurogram in plain words and sets it up on the way.
// Nothing is written before "Einrichten": until then speichern() only collects the choices.
// Loaded before einstellungen.js, whose builders (opt, hinweis, modellKarten …) it uses.

const AUF_WINDOWS = () => !L.system || L.system === "windows";
const seitenKopf = (titel, text) => [el("h1", { text: titel }), el("p.unter", { text })];

// --- what it does, shown with an example -----------------------------------------------------
/** Example: question, note it is found in, what the note says, answer without and with Neurogram. */
const BEISPIELE = [
  [T("Wann läuft meine Datensicherung?"), T("Computer"), T("Datensicherung: jeden Tag um 3 Uhr auf die externe Festplatte."), T("Das weiß ich nicht. Wann hast du sie eingestellt?"), T("Jeden Tag um 3 Uhr, auf deine externe Festplatte.")],
  [T("Was schenke ich Mia zum Geburtstag?"), T("Geschenkideen"), T("Mia wünscht sich ein Teleskop."), T("Was mag Mia denn gern?"), T("Ein Teleskop. Das steht in deinen Geschenkideen.")],
  [T("Welche Farbe wollten wir für die Webseite?"), T("Webseite"), T("Entschieden: Dunkelblau, nicht Grün."), T("Das kann ich nicht wissen. Welche Farbe war es?"), T("Dunkelblau. Grün wolltet ihr nicht.")],
];
function beispiel() {
  const fragen = el("div.bsp-fragen"), buehne = el("div.bsp-buehne", { "aria-live": "polite" });
  const zeigen = nr => {
    const [frage, notiz, inhalt, ohne, mit] = BEISPIELE[nr];
    $$("button", fragen).forEach((b, i) => { b.classList.toggle("an", i === nr); b.setAttribute("aria-pressed", i === nr); });
    buehne.replaceChildren(
      el("div.bsp-seite", {}, el("h3", { text: T("Ohne Neurogram") }),
        el("p.blase.ich", { text: frage }), el("p.blase.ki", { text: ohne })),
      el("div.bsp-seite.mit", {}, el("h3", {}, ico("logo"), T("Mit Neurogram")),
        el("p.blase.ich", { text: frage }),
        el("div.fund", {}, ico("file"), el("div", {}, el("b", { text: T("Gefunden in deiner Notiz „{0}“", notiz) }), el("span", { text: inhalt }))),
        el("p.blase.ki", { text: mit })));
  };
  BEISPIELE.forEach(([frage], i) => { const b = el("button.bsp-frage", { type: "button", text: frage }); b.onclick = () => zeigen(i); fragen.append(b); });
  zeigen(0);
  return el("div.beispiel", {}, fragen, buehne);
}

// --- search model: three plain choices, the full list folded ----------------------------------
/** The model that suits this machine, and whether the second model for sorting fits as well. */
function modellRat() {
  if (passt(modellInfo("bge-m3")) !== false) return ["bge-m3", true];
  return passt(modellInfo("arctic-embed-m-v2")) !== false ? ["arctic-embed-m-v2", false] : ["multilingual-e5-small", false];
}
/** What a choice takes: [download still needed, memory while loaded], both in MB. */
function modellBedarf(name, sortieren) {
  if (!name) return [0, 0];
  const karte = E.grafikkarte && L.grafikkarten.length > 0;
  const teile = [modellInfo(name), sortieren && E.leistung === "voll" && modellInfo(E.sortierer)].filter(Boolean);
  return [teile.reduce((n, m) => n + (m.da ? 0 : (karte ? m.laden_mb : m.laden_cpu_mb) || 0), 0), teile.reduce((n, m) => n + (m.speicher_mb || m.mb || 0), 0)];
}
function suchWahl() {
  const karten = el("div.stufen"), rat = modellRat();
  const zeichnen = () => {
    const wahlen = [[...rat, T("Passt zu deinem Rechner"), T("Versteht, was du meinst: Wer nach „Auto“ fragt, findet auch „Wagen“.")]];
    if (rat[0] !== "multilingual-e5-small") wahlen.push(["multilingual-e5-small", false, T("Klein und sparsam"), T("Versteht auch, was du meinst, liegt aber öfter daneben. Braucht wenig Speicher.")]);
    wahlen.push(["", false, T("Nur gleiche Wörter"), T("Findet nur Stellen, in denen genau deine Wörter stehen. Braucht fast nichts.")]);
    const trifft = ([n, s]) => E.suchmodell === n && (!n || E.nachsortieren === s);
    if (!wahlen.some(trifft)) wahlen.push([E.suchmodell, E.nachsortieren, T("Deine eigene Wahl"), T("Unten in der Liste ausgesucht.")]);
    karten.replaceChildren(...wahlen.map((w, i) => {
      const [n, s, titel, text] = w, [laden, speicher] = modellBedarf(n, s);
      const b = el("button.stufe" + (trifft(w) ? ".an" : ""), { type: "button", "aria-pressed": String(trifft(w)) },
        el("b", {}, titel, i ? null : el("span.marke-klein", { text: T("Empfohlen") })), el("span", { text }),
        n ? el("em", { text: mName(n) + " · " + (laden ? T("lädt einmal {0}", groesse(laden)) : T("schon da")) + " · " + T("belegt {0} Speicher", groesse(speicher)) }) : el("em", { text: T("Nichts zu laden") }));
      b.onclick = () => { speichern({ suchmodell: n, nachsortieren: s }); liste(); zeichnen(); };
      return b;
    }));
  };
  const innen = el("div.falteninhalt");
  const liste = () => innen.replaceChildren(modellKarten(), modellOptionen());
  // a choice in the list shows in the cards above; the controls have run before the event gets here
  innen.addEventListener("change", zeichnen);
  innen.addEventListener("click", zeichnen);
  liste(); zeichnen();
  return [karten, el("details.falte", {}, el("summary", {}, ico("chev"), el("span", { text: T("Alle Modelle ansehen (für Kenner)") })), innen)];
}

// --- the AI: connect it, how much it gets, what is remembered ----------------------------------
/** The AI programs besides Claude Code that were found here (kern/src/anbinden.rs), and those to be connected. */
let gefunden = [], gesucht = false;
const verbinden = new Set();
const zuVerbinden = () => [E.claude && "Claude Code", ...gefunden.filter(w => verbinden.has(w.id)).map(w => w.name)].filter(Boolean);
function programmWahl() {
  const zeile = (name, an, setzen) => el("div.programm", {}, el("b", { text: name }), schalter(an, setzen));
  const zeilen = [
    L.claude_da ? zeile("Claude Code", E.claude, v => speichern({ claude: v })) : null,
    ...gefunden.map(w => zeile(w.name, verbinden.has(w.id), v => { verbinden[v ? "add" : "delete"](w.id); })),
  ].filter(Boolean);
  if (!zeilen.length) return [hinweis("plug", T("Auf diesem PC wurde kein KI-Programm gefunden. Sobald eines da ist, verbindest du es in Neurogram unter „{0}“.", T("KI-Werkzeuge")))];
  return [
    el("div.abschnitt", {}, el("b", { text: T("Welche KI soll dein Wissen bekommen?") }),
      el("span", { text: T("Diese Programme sind auf deinem PC.") + " " + T("Neurogram trägt sich dort selbst ein. Ausschalten entfernt den Eintrag wieder.") })),
    el("div.programme", {}, ...zeilen),
  ];
}
function kiWahl() {
  const stufen = el("div");
  const zeichnen = () => stufen.replaceChildren(stufenWahl(zeichnen));
  zeichnen();
  return [
    ...programmWahl(),
    el("div.abschnitt", {}, el("b", { text: T("Wie viel Wissen soll die KI zu jeder Nachricht bekommen?") }),
      el("span", { text: T("Token sind die Einheit, in der KI-Dienste den Verbrauch zählen. Mehr Wissen heißt mehr Verbrauch.") })),
    stufen,
    opt(T("Wünsche und Korrekturen merken"), T("Sagst du der KI „antworte ab jetzt kurz“, merkt sich Neurogram diesen Satz und erinnert sie beim nächsten Mal daran."), feldSchalter("merksaetze")),
    L.claude_da || gefunden.length ? hinweis("plug", T("Dein Programm fehlt hier? Weitere verbindest du nach der Einrichtung unter „{0}“.", T("KI-Werkzeuge"))) : null,
  ];
}

// --- what runs on this machine and what it takes ------------------------------------------------
function verbrauch() {
  const [laden, speicher] = modellBedarf(E.suchmodell, E.nachsortieren);
  const karte = E.grafikkarte && L.grafikkarten.length > 0;
  const ganz = karte ? L.grafikspeicher_mb : L.arbeitsspeicher_mb;
  const kachel = (icon, titel, wert, text, anteil) => el("div.bedarf", {}, ico(icon), el("span", { text: titel }), el("b", { text: wert }),
    anteil == null ? null : el("div.balken", {}, el("i", { style: `width:${Math.max(2, Math.min(100, anteil * 100))}%` })), el("em", { text }));
  return el("div.bedarfe", {},
    kachel("chip", karte ? T("Speicher der Grafikkarte") : T("Arbeitsspeicher"),
      !speicher ? T("fast nichts") : ganz ? T("etwa {0} von {1}", groesse(speicher), zahl(Math.round(ganz / 1024)) + " GB") : T("etwa {0}", groesse(speicher)),
      speicher ? T("Nur solange das Suchmodell geladen ist.") : T("Du hast kein Suchmodell gewählt."), speicher && ganz ? speicher / ganz : null),
    kachel("down", T("Einmal herunterladen"), laden ? groesse(laden) : T("nichts"), laden ? T("Danach geht die Suche auch ohne Internet.") : T("Alles Nötige ist schon da.")),
    // only the model makes reading heavy work
    E.suchmodell ? kachel("clock", T("Beim ersten Einlesen"), E.leistung === "voll" ? T("viel Arbeit") : T("etwas Geduld"), E.leistung !== "voll" ? T("Neurogram liest langsam und mit Pausen, damit dein Rechner leise bleibt. Bei vielen Chats kann das Stunden dauern. Suchen kannst du schon vorher.") : T("Dein Rechner kann dabei lauter und langsamer werden. Danach schaut Neurogram nur noch nach Neuem.")) : null);
}
/** "Always ready" or "only when needed": two settings of the program behind one plain question. */
function bereitWahl() {
  const immer = E.modell_laden === "start" && !E.modell_halten_min;
  return opt(T("Suchmodell bereithalten"), T("Bei Bedarf: Es wird erst geladen, wenn dein KI-Programm offen ist oder etwas fragt, und nach 15 Minuten Ruhe wieder entladen. Die erste Antwort dauert dann ein paar Sekunden länger."),
    segment([["immer", T("Immer")], ["bedarf", T("Bei Bedarf")]], immer ? "immer" : "bedarf",
      v => speichern(v === "immer" ? { modell_laden: "start", modell_halten_min: 0 } : { modell_laden: "werkzeug", modell_halten_min: 15, halten_werkzeug: true })));
}
function rechnerSeite() {
  return [verbrauch(),
    // the choice changes what the tiles above say, so the page is drawn again
    E.suchmodell ? leistungWahl(() => zeige(seite)) : null,
    E.suchmodell && E.leistung !== "kurz" ? bereitWahl() : null,
    // full-screen programs are only recognised on Windows (kern/src/system.rs)
    AUF_WINDOWS() && E.suchmodell ? opt(T("Platz machen für Spiele"), T("Läuft ein Spiel im Vollbild und die KI fragt nichts, gibt Neurogram den Speicher nach ein paar Minuten frei."), feldSchalter("frei_vollbild")) : null,
    opt(AUF_WINDOWS() ? T("Mit Windows starten") : T("Beim Anmelden starten"), T("Ausgeschaltet startet Neurogram erst, wenn du es öffnest oder deine verbundene KI etwas fragst. Ihre erste Antwort kann dann noch ohne Erinnerungen sein."), feldSchalter("autostart")),
    symbolWahl(),
  ].filter(Boolean);
}

// --- overview ------------------------------------------------------------------------------------
function ueberblick() {
  const t = el("table.tab");
  const zeile = (i, a, b, c) => t.append(el("tr", {}, el("td", {}, ico(i)), el("td", { text: a }), el("td.leise", { text: b }), el("td.r", { text: c })));
  if (E.suchmodell) {
    const mi = modellInfo(E.suchmodell), karte = E.grafikkarte && L.grafikkarten.length > 0;
    const rest = m => (m.da ? T("schon da") : groesse(karte ? m.laden_mb : m.laden_cpu_mb));
    zeile("down", T("Suchmodell {0} {1}", mName(E.suchmodell), mi.da ? T("prüfen") : T("laden")), L.modelle_ordner, rest(mi));
    const so = modellInfo(E.sortierer);
    if (sortiert()) zeile("down", T("Nachsortierer {0}", so.da ? T("prüfen") : T("laden")), L.modelle_ordner, rest(so));
  }
  zeile("db", T("Wissensdatei anlegen"), L.daten, "");
  if (E.notizen) zeile("folder", T("{0} einlesen", T("{0} Notizen", zahl(L.notizen_zahl))), T("nur lesen"), "");
  if (chatZahl()) zeile("chat", T("{0} einlesen", T("{0} Chats", zahl(chatZahl()))), T("nur lesen"), "");
  if (uebernehmen) zeile("db", T("Altes Gedächtnis übernehmen"), T("alte Datei bleibt"), "");
  if (zuVerbinden().length) zeile("plug", T("KI-Programme verbinden"), zuVerbinden().join(", "), "");
  zeile("play", AUF_WINDOWS() ? T("Mit Windows starten") : T("Beim Anmelden starten"), T("nur für dein Konto"), E.autostart ? T("an") : T("aus"));
  return [t, AUF_WINDOWS() ? hinweis("undo", T("Über „Apps“ in Windows lässt sich alles wieder entfernen. Deine Notizen bleiben unberührt.")) : null].filter(Boolean);
}

// --- setting up ------------------------------------------------------------------------------------
const SCHRITTE = [
  ["modelle", T("Suchmodell bereitstellen"), T("Damit Neurogram nach Bedeutung suchen kann, nicht nur nach Wörtern.")],
  ["verbinden", T("KI-Programme verbinden"), T("Deine KI bekommt ab jetzt passende Erinnerungen.")],
  ["dienst", T("Helfer im Hintergrund starten"), T("Er sucht für deine KI, auch wenn dieses Fenster zu ist.")],
  ["einlesen", T("Dein Wissen einlesen"), T("Dauert beim ersten Mal am längsten. Du musst nicht darauf warten.")],
];
function ablauf() {
  const ol = el("ol.ablauf");
  for (const [id, t, s] of SCHRITTE) if (id !== "verbinden" || zuVerbinden().length) ol.append(el("li", { "data-s": id }, el("span.st"), el("div", {}, el("b", { text: t }), el("span", { text: s }), el("div.balken", { hidden: true }, el("i"))), el("em")));
  return ol;
}
function schrittSetzen(id, stand, text, anteil) {
  const li = $(`.ablauf li[data-s="${id}"]`);
  if (!li) return;
  for (let x = li.previousElementSibling; x; x = x.previousElementSibling) if (!x.classList.contains("fertig")) { x.className = "fertig"; $(".st", x).replaceChildren(ico("check")); $("em", x).textContent = ""; $(".balken", x).hidden = true; }
  li.className = stand;
  $(".st", li).replaceChildren(stand === "fertig" ? ico("check") : stand === "laeuft" ? el("i.dreh") : "");
  $("em", li).textContent = text || "";
  const b = $(".balken", li);
  b.hidden = !(stand === "laeuft" && anteil != null);
  if (anteil != null) $("i", b).style.width = Math.round(anteil * 100) + "%";
}
/** Where the setup stands: "" (not started), "laeuft", "bereit" (service is up, still reading), "fertig", "fehler". */
let lage = "";
let leseStand = "", leseUhr = null;
function einrichtenStarten() {
  lage = "laeuft"; leseStand = "";
  zeige(EINRICHTEN);
  if (!E.suchmodell) schrittSetzen("modelle", "fertig", T("ohne Modell"));
  invoke("einrichten", { auswahl: { einstellungen: E, uebernehmen, verbinden: gesucht ? [...verbinden] : null } });
}
/** Progress of the program while it sets up. */
function einrichtungFortschritt(p) {
  if (lage !== "laeuft") return;
  if (p.schritt === "modelle") schrittSetzen("modelle", p.fertig >= p.gesamt && p.text === "Fertig" ? "fertig" : "laeuft", p.gesamt > 1 ? T("{0} von {1}", groesse(p.fertig / 1e6), groesse(p.gesamt / 1e6)) : "", p.gesamt > 1 ? p.fertig / p.gesamt : null);
  else if (p.schritt === "verbinden" || p.schritt === "dienst") {
    schrittSetzen(p.schritt, p.fertig >= p.gesamt ? "fertig" : "laeuft", p.fertig >= p.gesamt ? "" : TF(p.text));
    // the service is up: from here on nobody has to wait
    if (p.schritt === "dienst" && p.fertig >= p.gesamt) { lage = "bereit"; knoepfeSetzen(); leseUhr = setInterval(einlesenVerfolgen, 1500); einlesenVerfolgen(); }
  }
}
async function einlesenVerfolgen() {
  const s = await invoke("status").catch(() => ({ aus: true }));
  if (lage !== "bereit") return;
  const f = s.fortschritt;
  $(".seite.an .fehlerzeile")?.remove();
  if (s.aus || !f) { leseStand = T("Warte auf den Hintergrund-Dienst …"); schrittSetzen("einlesen", "laeuft", leseStand); }
  else if (f.laeuft) {
    const anteil = f.gesamt ? f.fertig / f.gesamt : null;
    leseStand = anteil == null ? TF(f.text) || T("Läuft …") : T("{0} % eingelesen", Math.round(anteil * 100));
    schrittSetzen("einlesen", "laeuft", TF(f.text) || T("Läuft …"), anteil);
  } else if (s.letzter_fehler) {
    leseStand = T("Fehler, neuer Versuch in einer Minute");
    schrittSetzen("einlesen", "", leseStand);
    if (seite === EINRICHTEN) $(".seite.an").append(el("div.fehlerzeile", { text: TF(s.letzter_fehler) }));
  } else if (!s.letzter_abgleich) { leseStand = T("Startet gleich …"); schrittSetzen("einlesen", "laeuft", leseStand); }
  else {
    clearInterval(leseUhr);
    lage = "fertig"; leseStand = "";
    schrittSetzen("einlesen", "fertig", T("{0} Abschnitte", zahl(s.abschnitte)));
  }
  leseZeile();
}
function einrichtungFehler(t) {
  lage = "fehler";
  const l = $(".ablauf li.laeuft");
  // the reason alone ("io: …") helps nobody: say what to do first
  if (l?.dataset.s === "modelle") $(".seite.an").append(el("div.fehlerzeile", { text: T("Das Suchmodell ließ sich nicht laden. Meist liegt das am Internet. Versuche es noch einmal oder geh zurück und wähle „{0}“.", T("Nur gleiche Wörter")) }));
  if (l) { l.className = ""; $(".st", l).replaceChildren(); $(".balken", l).hidden = true; $("em", l).textContent = T("Fehler"); }
  $(".seite.an").append(el("div.fehlerzeile", { text: TF(String(t)) }));
  knoepfeSetzen();
}

// --- done: what to do next -----------------------------------------------------------------------
/** The end of the task bar with our icon and its menu, as the user will find it. */
function symbolBild() {
  const uhr = new Date().toLocaleTimeString(SPRACHE, { hour: "2-digit", minute: "2-digit" });
  return el("div.symbolbild", { "aria-hidden": "true" },
    el("div.symbolmenue", {}, el("span", { text: T("Speicher freigeben") }), el("span.an", { text: T("Ganz beenden") })),
    el("div.symbolleiste", {}, el("i"), el("i"), ico("logo"), el("span", { text: uhr })));
}
function leseZeile() {
  const z = $("#lesezeile");
  if (z) { z.hidden = !leseStand; $("span", z).textContent = T("Dein Wissen wird noch eingelesen ({0}). Bis dahin findet die KI noch nicht alles.", leseStand); }
}
function loslegen() {
  const leer = !E.notizen && !chatZahl();
  const satz = leer ? T("Merk dir: Ich trinke meinen Kaffee ohne Zucker.") : T("Was weißt du schon über meine Projekte?");
  const kopie = el("button.btn.klein", {}, ico("kopie"), T("Kopieren"));
  kopie.onclick = () => navigator.clipboard.writeText(satz).then(() => melde(T("Kopiert")));
  const auf = (wer, text) => { const b = el("button.btn.klein", { text }); b.onclick = () => invoke("fenster_oeffnen", { wer }); return b; };
  const karte = (icon, titel, text, ...rest) => el("div.naechstes", {}, ico(icon, "gross"), el("div", {}, el("b", { text: titel }), el("span", { text }), ...rest));
  const lesen = hinweis("refresh", "");
  lesen.id = "lesezeile";
  lesen.hidden = true;
  setTimeout(leseZeile);
  const verbunden = zuVerbinden().length > 0, offen = el("div");
  if (verbinden.size) invoke("werkzeuge_stand").then(({ liste }) => {
    const da = liste.filter(w => verbinden.has(w.id));
    offen.replaceChildren(
      ...da.filter(w => !w.verbunden).map(w => hinweis("info", T("{0} ließ sich nicht verbinden. Versuche es noch einmal unter „{1}“.", w.name, T("KI-Werkzeuge")))),
      ...da.filter(w => w.hooks_warten).map(w => hinweis("info", T("Noch ein Schritt: Beim nächsten Start fragt {0}, ob die neuen Hooks laufen dürfen („Hooks need review“). Stimme dort zu, erst dann blendet Neurogram Erinnerungen von selbst ein.", w.name))));
  }).catch(() => {});
  return [lesen, offen, el("div.naechste", {},
    verbunden
      ? karte("chat", T("Frag deine KI"), T("Öffne dein KI-Programm neu und schreib zum Beispiel:"), el("div.satz", {}, el("q", { text: satz }), kopie))
      : karte("plug", T("Verbinde deine KI"), T("Öffne Neurogram und schalte unter „{0}“ dein Programm ein. Vorher bekommt keine KI etwas.", T("KI-Werkzeuge"))),
    karte("book", T("Stöbere in deinem Wissen"), T("Der Reader zeigt alles, was Neurogram kennt. Die Grafik zeigt, wie es zusammenhängt."), el("div.zeile", {}, auf("reader", T("Reader öffnen")), auf("grafik", T("Grafik öffnen")))),
    el("div.naechstes.breit", {}, ico("info", "gross"), el("div", {}, el("b", { text: T("So machst du Neurogram aus") }),
      el("span", { text: T("Beim Schließen des Fensters fragt Neurogram, ob es weiterlaufen soll. Ganz aus: Rechtsklick auf das Symbol neben der Uhr, dann „{0}“.", T("Ganz beenden")) }), // on every system: see show_menu_on_left_click in main.rs
      verbunden ? el("span", { text: T("Nach dem Beenden hat deine KI kein Gedächtnis, bis du Neurogram wieder öffnest.") }) : null), L.system === "macos" ? null : symbolBild()))];
}

// --- the pages ---------------------------------------------------------------------------------------
const SEITEN = [
  [T("Willkommen"), () => [
    el("div.sprachecke", {}, ico("globe"), sprachWahl()),
    ...seitenKopf(T("Deine KI vergisst. Neurogram erinnert sie."), T("Neurogram ist ein Gedächtnis für KI-Programme wie Claude Code, Codex oder Gemini. Es sucht zu jeder Frage die passenden Stellen aus deinen Notizen und früheren Gesprächen und gibt sie der KI mit.")),
    el("div.fluss", {},
      el("div.knoten", {}, ico("folder", "gross"), el("b", { text: T("Dein Wissen") }), el("span", { text: T("Notizen, alte Chats") })), ico("arrow", "pfeil"),
      el("div.knoten.akzent", {}, ico("logo", "gross"), el("b", { text: "Neurogram" }), el("span", { text: T("sucht die passenden Stellen") })), ico("arrow", "pfeil"),
      el("div.knoten", {}, ico("chat", "gross"), el("b", { text: T("Deine KI") }), el("span", { text: T("antwortet mit deinem Wissen") }))),
    el("div.fakten", {},
      el("div", {}, ico("lock"), el("b", { text: T("Bleibt bei dir") }), el("span", { text: T("Dein Wissen liegt auf diesem Rechner. Deine KI bekommt nur die passenden Stellen.") })),
      el("div", {}, ico("file"), el("b", { text: T("Ändert nichts") }), el("span", { text: T("Deine Notizen und Chats werden nur gelesen.") })),
      el("div", {}, ico("undo"), el("b", { text: T("Kein Risiko") }), el("span", { text: T("Alles, was du hier wählst, kannst du später ändern.") }))),
  ]],
  [T("So hilft es dir"), () => [...seitenKopf(T("Was ändert sich für dich?"), T("Tippe auf eine Frage und vergleiche die Antworten. Das sind nur Beispiele.")), beispiel()]],
  [T("Dein Wissen"), () => [...seitenKopf(T("Was darf Neurogram lesen?"), T("Wähle aus, woher das Wissen kommt. Neurogram liest nur und ändert keine Datei.")), wissenQuellen(),
    hinweis("info", T("Du hast keine Notizen? Kein Problem. Lass alles leer, dann merkt sich Neurogram ab jetzt, was du deiner KI zum Merken gibst."))]],
  [T("Suche"), () => [...seitenKopf(T("Wie gut soll Neurogram suchen?"), T("Zum Suchen nutzt Neurogram ein kleines KI-Modell, das auf deinem Rechner läuft. Unsicher? Nimm die Empfehlung.")), rechnerZeile(), ...suchWahl()]],
  [T("Deine KI"), () => [...seitenKopf(T("Was bekommt deine KI?"), T("Du schreibst wie immer. Neurogram legt die passenden Stellen unsichtbar dazu.")), ...kiWahl()]],
  [T("Dein Rechner"), () => [...seitenKopf(T("Was läuft auf deinem Rechner?"), T("Ein kleiner Helfer arbeitet im Hintergrund, damit deine KI jederzeit nachfragen kann. Das braucht er:")), ...rechnerSeite()]],
  [T("Überblick"), () => [...seitenKopf(T("Das passiert jetzt"), T("Bis hierhin wurde nichts verändert. Erst mit „{0}“ geht es los.", T("Einrichten"))), ...ueberblick()]],
  [T("Einrichten"), () => [...seitenKopf(T("Neurogram wird eingerichtet"), T("Du kannst das Fenster schließen, es geht im Hintergrund weiter.")), ablauf()]],
  [T("Loslegen"), () => [...seitenKopf(T("Geschafft! So geht es weiter"), T("Neurogram ist eingerichtet. Drei Dinge, die du wissen solltest:")), ...loslegen()]],
];
const EINRICHTEN = SEITEN.length - 2, KI_SEITE = 4;

let seite = 0;
function assistent() {
  imAssistent = true;
  // nobody was asked about these yet; the page "Dein Wissen" shows them ticked
  if (L.verlaeufe.codex.zahl) E.verlaeufe_codex = true;
  if (!L.claude_da) E.claude = false;
  invoke("werkzeuge_stand").then(({ liste }) => {
    gesucht = true;
    gefunden = liste.filter(w => w.da || w.verbunden);
    gefunden.forEach(w => verbinden.add(w.id));
    if (seite === KI_SEITE) zeige(seite);
  }).catch(() => {});
  // a machine too weak for the usual model starts with one that suits it
  const [name, sortieren] = modellRat();
  if (E.suchmodell === "bge-m3" && name !== "bge-m3") Object.assign(E, { suchmodell: name, nachsortieren: sortieren });
  $("#assistent").hidden = false;
  $("#a-version").textContent = T("Version") + " " + L.version;
  const liste = $("#schrittliste"), punkte = $("#punkte");
  SEITEN.forEach(([n]) => { liste.append(el("li", { text: n })); punkte.append(el("i")); });
  $("#weiter").onclick = () => {
    if (seite === EINRICHTEN - 1 || (seite === EINRICHTEN && lage === "fehler")) return einrichtenStarten();
    if (seite === SEITEN.length - 1) return location.reload();
    zeige(seite + 1);
  };
  $("#zurueck").onclick = () => { if (lage === "fehler") lage = ""; zeige(seite - 1); };
  zeige(0);
}
function zeige(n) {
  seite = Math.max(0, Math.min(SEITEN.length - 1, n));
  $$(".seite", $("#a-seiten")).forEach(s => s.remove());
  $("#a-seiten").prepend(el("section.seite.an", {}, ...SEITEN[seite][1]()));
  $$("#punkte i").forEach((p, i) => p.classList.toggle("an", i === seite));
  knoepfeSetzen();
}
/** Buttons and step list for the current page and the state of the setup. */
function knoepfeSetzen() {
  const frei = seite < EINRICHTEN;
  $$("#schrittliste li").forEach((x, i) => {
    x.classList.toggle("an", i === seite); x.classList.toggle("fertig", i < seite);
    x.classList.toggle("klickbar", frei && i < EINRICHTEN);
    x.onclick = frei && i < EINRICHTEN ? () => zeige(i) : null;
  });
  $("#zurueck").style.visibility = (frei && seite > 0) || (seite === EINRICHTEN && lage === "fehler") ? "visible" : "hidden";
  const w = $("#weiter"), wartet = seite === EINRICHTEN && lage === "laeuft";
  w.disabled = wartet;
  w.textContent = seite === 0 ? T("Los geht's") : seite === EINRICHTEN - 1 ? T("Einrichten") : wartet ? T("Bitte warten …")
    : seite === EINRICHTEN && lage === "fehler" ? T("Noch einmal versuchen") : seite === SEITEN.length - 1 ? T("Neurogram öffnen") : T("Weiter");
}
