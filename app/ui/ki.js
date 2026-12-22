// The assistants Neurogram can learn with (Claude Code, Codex): their names, what is asked before one
// of them works in the background, and the sign-in, shown step by step. Loaded before probleme.js.

/** What is known about an assistant: { id, programm, name, firma, da }. */
const ki = id => L.kis.find(k => k.id === id);
/** Those on this machine, and the one in use even if it is gone. */
const kiWahlen = gewaehlt => L.kis.filter(k => k.da || k.id === gewaehlt);
/** The assistants whose conversations are read in, by the name of their program. */
const CHAT_FELD = { claude: "verlaeufe", codex: "verlaeufe_codex" };
const chatZahl = () => L.kis.reduce((n, k) => n + (E[CHAT_FELD[k.id]] ? L.verlaeufe[k.id].zahl : 0), 0);
function chatNamen() {
  const an = L.kis.filter(k => E[CHAT_FELD[k.id]]), mit = an.filter(k => L.verlaeufe[k.id].zahl);
  return (mit.length ? mit : an).map(k => k.programm).join(", ");
}
/** A small sign of its own for each, in its colour; no maker's logo. */
const kiZeichen = k => el("span.kizeichen", { "data-ki": k.id, "aria-hidden": "true", text: { claude: "C", codex: ">_" }[k.id] || k.name[0] });

/** Before an assistant works in the background for the first time: what it does, what it uses, how to keep an eye on it. */
async function kiFrage(k, wer, ja) {
  const a = ki(wer);
  await kostenHolen();
  const an = el("button.btn.pri", { text: T("Einschalten") }), ab = el("button.btn", { text: T("Abbrechen") });
  const zu = fensterchen(T("{0} im Hintergrund arbeiten lassen?", a.name), [
    schritt("info", T("Was passiert"), k === "lernen"
      ? T("Ist ein Chat zu Ende, liest {0} ihn noch einmal und schreibt höchstens {1} Fakten auf. Der Text geht dafür über dein Konto an {2}.", a.name, E.schreiber.fakten, a.firma)
        + (chatNamen() ? " " + T("Gelesen werden deine Chats aus: {0}.", chatNamen()) : "")
      : T("{0} liest Titel, Überschriften und Anfänge der Notizen eines Bereichs und schreibt eine Übersicht. Der Text geht dafür über dein Konto an {1}.", a.name, a.firma)),
    schritt("chip", T("Was es verbraucht"), kostenSatz(k, wer) + " " + T("Das zählt zu demselben Kontingent, mit dem du selbst arbeitest.")
      + " " + T("Nutzt du {0} mit einem API-Schlüssel statt mit einem Abo, kostet jeder Lauf Geld.", a.programm)),
    schritt("undo", T("Wie du es im Blick behältst"), T("Jeder Lauf steht danach mit seinen Token auf der Seite „Lernen“. Dort begrenzt du unter „Erweitert“ die Chats je Tag und schaltest es jederzeit wieder aus.")),
  ], [ab, an]);
  ab.onclick = zu;
  an.onclick = async () => {
    an.disabled = true; an.textContent = T("Prüft …");
    const drin = await invoke("ki_angemeldet", { id: wer }).catch(() => null);
    if (!an.isConnected) return; // closed in the meantime: that is a no
    zu();
    // only a clear no leads to the sign-in; if it can not be found out, the first run will tell
    if (drin !== false || await kiAnmelden(wer)) ja();
  };
  an.focus();
}

/** Signs in to an assistant: its own program does it, this window shows how far it is. True once that is done. */
let anmeldungOffen = null;
function kiAnmelden(wer) {
  if (anmeldungOffen) return anmeldungOffen;
  const a = ki(wer);
  return anmeldungOffen = new Promise(fertig => {
    let ende = false, drin = false, uhr = null;
    const stufe = (titel, text) => el("li", {}, el("i"), el("div", {}, el("b", { text: titel }), el("span", { text })));
    const stufen = [
      stufe(T("Dein Browser öffnet sich"), T("Dort erscheint die Anmeldeseite von {0}.", a.firma)),
      stufe(T("Im Browser anmelden und zustimmen"), T("Nimm das Konto, mit dem du {0} auch sonst nutzt. Dein Passwort gibst du nur dort ein, Neurogram bekommt es nicht.", a.name)),
      stufe(T("Fertig"), T("Dieses Fenster merkt es von selbst.")),
    ];
    const zeile = el("span"), pult = el("div.pult", { role: "status" },
      el("div.pultkopf", { "aria-hidden": "true" }, el("i"), el("i"), el("i"), el("span", { text: a.programm })),
      el("div.pultzeile.pultbefehl", { "aria-hidden": "true", text: { claude: "claude auth login", codex: "codex login" }[wer] }), el("div.pultzeile", {}, zeile, el("u")));
    const code = el("input.eingabe.wachs", { placeholder: T("Code einfügen"), spellcheck: false, autocomplete: "off", "aria-label": T("Code einfügen") });
    const senden = el("button.btn.klein", { text: T("Weiter") });
    const codeBox = el("div.kicode", { hidden: true }, el("span", { text: T("Zeigt der Browser einen Code? Dann füge ihn hier ein.") }), el("div.zeile", {}, code, senden));
    const ab = el("button.btn", { text: T("Abbrechen") }), wieder = el("button.btn.pri", { text: T("Browser noch einmal öffnen"), disabled: true });
    const schluss = gut => { if (ende) return; ende = true; clearTimeout(uhr); if (!gut) invoke("ki_anmelden", { schritt: "abbrechen" }).catch(() => {}); anmeldungOffen = null; fertig(gut); };
    const zu = fensterchen(T("Bei {0} anmelden", a.name), [
      el("div.kikopf", { "data-ki": wer }, kiZeichen(a), el("div", {}, el("b", { text: T("Einmal anmelden, dann kann {0} für dich lernen.", a.name) }),
        el("span", { text: T("Das gilt für {0} auf diesem PC.", a.programm) + (wer === "claude" ? " " + T("Die Anmeldung in der Claude-App zählt dafür nicht.") : "") }))),
      el("ol.kistufen", { "data-ki": wer }, ...stufen), pult, codeBox], [ab, wieder], () => schluss(drin));
    pult.dataset.ki = wer;
    const setze = (nr, text, art = "") => {
      stufen.forEach((s, i) => { s.className = i < nr ? "fertig" : i === nr ? "an" : ""; });
      zeile.textContent = text; pult.dataset.art = art;
    };
    const gescheitert = text => {
      setze(-1, text, "fehler");
      codeBox.hidden = true; wieder.disabled = false; wieder.textContent = T("Noch einmal versuchen"); wieder.onclick = los;
    };
    async function los() {
      setze(0, T("Startet die Anmeldung …"));
      codeBox.hidden = true; code.value = "";
      wieder.disabled = true; wieder.textContent = T("Browser noch einmal öffnen");
      wieder.onclick = () => invoke("ki_anmelden", { schritt: "browser" }).catch(e => melde(TF(String(e)), true));
      try { await invoke("ki_anmelden", { schritt: "start", wert: wer }); } catch (e) { return ende || gescheitert(TF(String(e))); }
      schauen();
    }
    async function schauen() {
      const s = await invoke("ki_anmelden", { schritt: "stand" }).catch(() => null);
      if (ende) return;
      if (s?.fertig) {
        drin = true;
        setze(3, T("Angemeldet. Alles bereit."), "gut");
        codeBox.hidden = true; ab.hidden = true; wieder.hidden = true;
        uhr = setTimeout(zu, 1400);
        return;
      }
      if (s && !s.laeuft) return gescheitert(T("Die Anmeldung wurde nicht abgeschlossen."));
      if (s?.browser) { setze(1, T("Wartet auf den Browser …")); wieder.disabled = false; codeBox.hidden = !s.code; }
      uhr = setTimeout(schauen, 600);
    }
    senden.onclick = () => code.value.trim() && invoke("ki_anmelden", { schritt: "code", wert: code.value }).then(() => { zeile.textContent = T("Prüft den Code …"); }).catch(e => melde(TF(String(e)), true));
    code.onkeydown = e => { if (e.key === "Enter") { e.preventDefault(); senden.click(); } };
    ab.onclick = zu;
    los();
  });
}
