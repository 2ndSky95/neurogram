"use strict";
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

let lage = null;
let notizen = null;
const GB = (mb) => (mb >= 1000 ? (mb / 1000).toLocaleString("de-DE", { maximumFractionDigits: 1 }) + " GB" : Math.max(1, Math.round(mb)) + " MB");
// Paths may wrap after a backslash, never inside a folder name.
function pfad(el, text) {
  el.textContent = "";
  String(text).split("\\").forEach((teil, i, alle) => {
    el.append(teil + (i < alle.length - 1 ? "\\" : ""));
    if (i < alle.length - 1) el.append(document.createElement("wbr"));
  });
}
const zahl = (n) => (n ?? 0).toLocaleString("de-DE");

function seite(name) {
  for (const s of document.querySelectorAll("main > section")) s.hidden = s.id !== name;
  for (const b of document.querySelectorAll(".reiter")) b.classList.toggle("an", b.dataset.seite === name);
  if (name === "uebersicht") aktualisieren();
}
for (const b of document.querySelectorAll(".reiter")) b.onclick = () => seite(b.dataset.seite);

// Rough size of the knowledge database (measured: about 1.7 x the Markdown, 5 % of the conversation files).
function dbSchaetzung() {
  let mb = 2;
  if ($("w-notizen").checked && lage.notizen_mb != null) mb += lage.notizen_mb * 1.7;
  if ($("w-verlaeufe").checked && lage.verlaeufe_mb) mb += lage.verlaeufe_mb * 0.05;
  return mb;
}

function summe() {
  const gpu = $("w-grafikkarte").checked;
  const modellDa = gpu ? lage.modelle_gpu_da : lage.modelle_cpu_da;
  const modellMb = gpu ? 2300 : 1150;
  $("gr-modelle").textContent = modellDa ? "vorhanden" : GB(modellMb);
  $("gr-grafikkarte").textContent = gpu ? "ca. 2,2 GB Grafikspeicher" : "";
  const db = lage.datenbank_mb != null ? lage.datenbank_mb : dbSchaetzung();
  $("gr-datenbank").textContent = (lage.datenbank_mb != null ? "" : "ca. ") + GB(db);
  $("summe").textContent = "Speicherplatz insgesamt: ca. " + GB((modellDa ? 0 : modellMb) + (lage.datenbank_mb != null ? 0 : db)) + " zusätzlich";
}

function zeigeNotizen() {
  pfad($("ort-notizen"), notizen || "kein Ordner");
  $("w-notizen").checked = !!notizen;
  $("w-notizen").disabled = !notizen;
  $("gr-notizen").textContent = notizen && lage.notizen_mb != null ? GB(lage.notizen_mb) + " lesen" : "";
}

async function laden() {
  lage = await invoke("lage");
  const e = lage.einstellungen;
  notizen = e.notizen;
  $("benutzer").textContent = lage.benutzer;
  $("installart").textContent = {
    alle: "Programm für alle Benutzer installiert. Jeder Benutzer richtet sein eigenes Wissen ein.",
    benutzer: "Programm nur für dich installiert.",
    entwicklung: "Entwicklungsversion.",
  }[lage.installiert_fuer];
  pfad($("ort-programm"), lage.programm);
  pfad($("ort-modelle"), lage.modelle);
  pfad($("ort-datenbank"), lage.datenbank);
  $("ort-verlaeufe").textContent = lage.verlaeufe_da ? lage.verlaeufe_ordner : "Claude Code nicht gefunden";
  $("gr-verlaeufe").textContent = lage.verlaeufe_mb ? GB(lage.verlaeufe_mb) + " lesen" : "";
  $("w-verlaeufe").checked = e.verlaeufe && lage.verlaeufe_da;
  $("w-verlaeufe").disabled = !lage.verlaeufe_da;
  $("w-claude").checked = e.claude;
  $("w-autostart").checked = e.eingerichtet ? lage.autostart : e.autostart;
  const gk = lage.grafikkarten;
  $("ort-grafikkarte").textContent = gk.length ? gk.join(", ") : "keine gefunden";
  $("w-grafikkarte").checked = e.grafikkarte && gk.length > 0;
  $("w-grafikkarte").disabled = !gk.length;
  $("gk-hinweis").textContent = gk.length ? "Suche in etwa 1 s. Ohne Grafikkarte rechnet der Prozessor, das dauert länger." : "Der Prozessor rechnet, die Suche dauert länger.";
  if (lage.alte_db && !e.eingerichtet) {
    $("zeile-uebernehmen").hidden = false;
    pfad($("ort-alt"), lage.alte_db);
  }
  $("einrichten").textContent = e.eingerichtet ? "Übernehmen" : "Einrichten";
  $("fuss").textContent = "Version " + lage.version;
  zeigeNotizen();
  summe();
  seite(e.eingerichtet ? "uebersicht" : "einrichtung");
}

$("w-grafikkarte").onchange = summe;
$("w-verlaeufe").onchange = summe;
$("w-notizen").onchange = summe;
$("notizen-waehlen").onclick = async () => {
  const p = await window.__TAURI__.dialog.open({ directory: true, title: "Notizen-Ordner wählen", defaultPath: notizen || undefined });
  if (!p) return;
  notizen = p;
  lage.notizen_mb = await invoke("ordner_groesse", { pfad: p });
  zeigeNotizen();
  summe();
};

$("einrichten").onclick = async () => {
  $("fehler").hidden = true;
  $("einrichten").disabled = true;
  zeigeAblauf(true);
  await invoke("einrichten", {
    auswahl: {
      notizen: $("w-notizen").checked ? notizen : null,
      verlaeufe: $("w-verlaeufe").checked,
      claude: $("w-claude").checked,
      autostart: $("w-autostart").checked,
      grafikkarte: $("w-grafikkarte").checked,
      uebernehmen: !$("zeile-uebernehmen").hidden && $("w-uebernehmen").checked,
    },
  });
};

function zeigeAblauf(an) {
  $("ablauf").hidden = !an;
  $("ablauf-text").hidden = !an;
  $("summe").hidden = an;
}

listen("fortschritt", ({ payload: p }) => {
  $("ablauf-text").textContent = p.text + (p.gesamt > 1 ? ` (${Math.round((100 * p.fertig) / p.gesamt)} %)` : "");
  $("ablauf-balken").style.width = (p.gesamt ? (100 * p.fertig) / p.gesamt : 0) + "%";
  if (p.schritt === "fertig") {
    $("einrichten").disabled = false;
    zeigeAblauf(false);
    laden();
  }
});
listen("fehler", ({ payload }) => {
  $("fehler").textContent = payload;
  $("fehler").hidden = false;
  $("einrichten").disabled = false;
  zeigeAblauf(false);
});

function zustand(text, art) {
  $("zustand").textContent = text;
  $("zustand").className = "schild " + (art || "");
}

async function aktualisieren() {
  const s = await invoke("status");
  if (s.aus) {
    zustand("Dienst aus", "schlecht");
    $("k-dienst").textContent = "aus";
    $("dienst-start").hidden = false;
    return;
  }
  $("dienst-start").hidden = true;
  const f = s.fortschritt || {};
  zustand(f.laeuft ? "Liest ein" : "Bereit", f.laeuft ? "warn" : "gut");
  $("k-dienst").textContent = "läuft";
  $("k-geraet").textContent = s.geraet + (s.nachsortierer ? "" : ", ohne Nachsortierer");
  $("k-wissen").textContent = zahl(s.quellen?.wissen);
  $("k-notizen-ort").textContent = s.notizen || "kein Ordner";
  $("k-notizen-ort").title = s.notizen || "";
  $("k-chats").textContent = zahl(s.quellen?.chat);
  $("k-abschnitte").textContent = zahl(s.abschnitte_im_speicher);
  $("k-abgleich").textContent = s.letzter_abgleich ? "abgeglichen " + s.letzter_abgleich.slice(11, 16) : "";
  $("import").hidden = !f.laeuft;
  if (f.laeuft) {
    $("import-text").textContent = f.text;
    $("import-balken").style.width = (f.gesamt ? (100 * f.fertig) / f.gesamt : 0) + "%";
  }
}
setInterval(() => !$("uebersicht").hidden && aktualisieren(), 2000);
setInterval(async () => {
  if (!$("uebersicht").hidden) return;
  const s = await invoke("status");
  zustand(s.aus ? "Dienst aus" : "Bereit", s.aus ? "schlecht" : "gut");
}, 4000);

$("jetzt-einlesen").onclick = () => invoke("einlesen").then(() => setTimeout(aktualisieren, 500));
$("dienst-start").onclick = () => {
  zustand("Startet", "warn");
  invoke("dienst_starten");
};
$("daten-oeffnen").onclick = () => invoke("ordner_oeffnen", { pfad: lage.daten });

$("suchform").onsubmit = async (ev) => {
  ev.preventDefault();
  const frage = $("frage").value.trim();
  if (!frage) return;
  $("ergebnis").innerHTML = '<div class="leise">Sucht …</div>';
  try {
    const r = await invoke("suchen", { frage, chats: $("mit-chats").checked });
    const box = $("ergebnis");
    box.innerHTML = "";
    const kopf = document.createElement("div");
    kopf.className = "leise";
    kopf.textContent = `${r.treffer.length} Treffer in ${r.ms} ms`;
    box.append(kopf);
    for (const t of r.treffer) {
      const d = document.createElement("div");
      d.className = "treffer";
      d.innerHTML = '<div class="kopf"><b></b><span class="leise"></span><span class="schild"></span></div><pre></pre>';
      d.querySelector("b").textContent = t.titel + (t.ueberschrift ? " › " + t.ueberschrift : "");
      d.querySelector(".kopf .leise").textContent = t.stand || "";
      d.querySelector(".schild").textContent = Math.round(t.sicher * 100) + " %";
      d.querySelector("pre").textContent = t.text;
      box.append(d);
    }
  } catch (e) {
    $("ergebnis").innerHTML = "";
    const d = document.createElement("div");
    d.className = "fehler";
    d.textContent = String(e);
    $("ergebnis").append(d);
  }
};

laden();
