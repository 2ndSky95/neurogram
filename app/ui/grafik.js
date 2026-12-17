// Graph window: the whole memory as a network, filter by area, replay how it grew.
(async () => {
  const daten = netzDaten(await invoke("grafik_daten"));
  const aus = new Set();
  const netz = netzZeichnen($("#netz"), daten, { beiKlick: zeige });
  const bereiche = new Map();
  for (const k of daten.knoten) bereiche.set(k.bereich, (bereiche.get(k.bereich) || 0) + 1);

  function zahlen() {
    $("#z-dok").textContent = zahl(netz.zahl());
    $("#z-ver").textContent = zahl(netz.kantenZahl());
    $("#z-ber").textContent = zahl([...bereiche.keys()].filter(b => !aus.has(b)).length);
    $("#z-nutz").textContent = zahl(daten.knoten.filter(k => !aus.has(k.bereich)).reduce((s, k) => s + (k.genutzt || 0), 0)) + "×";
  }
  for (const [b, n] of [...bereiche].sort((x, y) => y[1] - x[1])) {
    const c = el("button.chip", { style: `--c:${farbe(b)}`, title: "Ein- oder ausblenden" }, b, el("span", { text: n }));
    c.onclick = () => { c.classList.toggle("aus"); aus.has(b) ? aus.delete(b) : aus.add(b); netz.filter(new Set(aus)); zahlen(); };
    $("#chips").append(c);
  }

  // Timeline: months from the first to the last document date.
  const daten2 = daten.knoten.map(k => k.datum).filter(Boolean).sort();
  const monate = [];
  if (daten2.length) {
    let [j, m] = daten2[0].split("-").map(Number);
    const [ej, em] = daten2[daten2.length - 1].split("-").map(Number);
    while (j < ej || (j === ej && m <= em)) { monate.push(`${j}-${String(m).padStart(2, "0")}`); m++; if (m > 12) { m = 1; j++; } }
  }
  const zeit = $("#zeit");
  zeit.max = monate.length;
  zeit.value = monate.length;
  const setzen = () => {
    const i = +zeit.value;
    if (i >= monate.length) { netz.bis(null); $("#zeittext").textContent = "heute"; }
    else {
      netz.bis(monate[i] + "-31");
      const [j, m] = monate[i].split("-");
      $("#zeittext").textContent = new Date(+j, +m - 1, 1).toLocaleDateString("de-DE", { month: "long", year: "numeric" });
    }
    zahlen();
  };
  zeit.oninput = setzen;
  let uhr = null;
  $("#abspielen").onclick = () => {
    if (uhr) { clearInterval(uhr); uhr = null; return; }
    zeit.value = 0; setzen();
    uhr = setInterval(() => {
      zeit.value = +zeit.value + 1; setzen();
      if (+zeit.value >= monate.length) { clearInterval(uhr); uhr = null; }
    }, Math.max(120, 4000 / Math.max(1, monate.length)));
  };
  zahlen();

  function zeige(k) {
    const box = $("#karte");
    box.hidden = false;
    const nach = daten.kanten.filter(([a, b]) => a === k.id || b === k.id).length;
    const oeffnen = el("button.btn.klein.pri", { text: "Im Reader öffnen" });
    oeffnen.onclick = async () => {
      localStorage.reader_oeffnen = k.quelle;
      await invoke("fenster_oeffnen", { wer: "reader" });
      if (TAURI && TAURI.event.emitTo) TAURI.event.emitTo("reader", "oeffnen", k.quelle).then(() => localStorage.removeItem("reader_oeffnen"));
    };
    const zu = el("button.icoknopf", { title: "Schließen" }, ico("x"));
    zu.onclick = () => (box.hidden = true);
    box.replaceChildren(
      el("div.zeile", {}, el("b.wachs.ellipse", { text: k.name }), zu),
      el("span.leise", { text: `${k.bereich} · Stand ${datum(k.datum)}` }),
      el("span.leise", { text: `${nach} Verbindungen · ${k.genutzt ? k.genutzt + "× an Claude gegeben" : "noch nie an Claude gegeben"}` }),
      el("div.knopfzeile", {}, oeffnen));
  }
  $$("#groesse button").forEach(b => b.onclick = () => {
    $$("#groesse button").forEach(x => x.classList.toggle("an", x === b));
    netz.nutzung(b.dataset.g === "1");
  });
  $("#reader").onclick = () => invoke("fenster_oeffnen", { wer: "reader" });
})();
