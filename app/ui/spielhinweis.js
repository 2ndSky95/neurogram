// The small note while a game runs and a coding tool is still open (window "spielhinweis").
(async () => {
  const s = await invoke("spiel_stand");
  const zu = () => TAURI ? TAURI.window.getCurrentWindow().close() : $("#note").replaceChildren();
  // it leaves by itself, but not while the mouse is on it
  let rest = 12, drauf = false;
  document.documentElement.onpointerenter = () => { drauf = true; };
  document.documentElement.onpointerleave = () => { drauf = false; };
  setInterval(() => { if (!drauf && --rest <= 0) zu(); }, 1000);

  const text = el("p", { text: T("{0} läuft noch im Hintergrund.", s.werkzeuge.join(", ")) + " "
    + (s.geladen && s.speicher && s.speicher.eigen_mb >= 1 ? T("Neurogram hält dafür {0} Grafikspeicher bereit.", grafikGroesse(s.speicher.eigen_mb))
      : T("Fragt die KI etwas, holt sich Neurogram kurz Grafikspeicher zurück.")) });
  const x = el("button.icoknopf", { title: T("Schließen") }, ico("x"));
  x.onclick = zu;
  const nie = el("button.btn.klein", { text: T("Nicht mehr zeigen") });
  nie.onclick = async () => { nie.disabled = true; try { await invoke("einstellungen_speichern", { neu: { spiel_hinweis: false } }); } finally { zu(); } };
  const frei = el("button.btn.klein.pri", { text: T("Jetzt freigeben"), hidden: !s.geladen });
  frei.onclick = async () => {
    frei.disabled = true;
    try { await invoke("speicher_frei"); text.textContent = T("Der Speicher ist frei. Die nächste Frage lädt das Modell wieder."); frei.hidden = true; rest = 4; }
    catch (e) { text.textContent = TF(String(e)); frei.disabled = false; }
  };
  $("#note").append(el("div.kopfz", {}, ico("chip"), el("b.ellipse", { text: T("Du spielst gerade {0}", s.spiel), title: s.spiel }), x), text, el("div.kn", {}, nie, frei));
})();
