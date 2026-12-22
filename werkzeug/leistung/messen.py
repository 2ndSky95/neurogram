#!/usr/bin/env python3
"""Measures what the README states under "Leistung": tokens, hits and response time.

Usage: messen.py <path to ngr> --modelle <folder> [--modell bge-m3] [--leistung leise|kurz|voll] [--fragen fragen-2.json]
                 [--gespraeche 1833] [--karte] [--json file]
       --modell ""  = keyword search only

On Linux it also measures the load: processor seconds the service takes per question.

Everything runs in a temporary folder with made-up notes (notizen.txt, plus generated ones up to
156 as in the measurement of 0.2); no real notes, no Claude settings are touched. The questions go
the way an assistant asks them: through the MCP tool `erinnern` and through the prompt hook.
Tokens are characters / 4, the measure the program itself uses. An answer counts as right only if
the exact detail stands in the text that is handed over.
"""
import argparse, json, os, random, re, shutil, statistics, subprocess, sys, tempfile, time
from pathlib import Path

HIER = Path(__file__).resolve().parent
NOTIZEN = 156
ABSCHNITTE_JE_GESPRAECH = 52  # 95,600 sections in 1,833 conversations

# Generated notes: they only have to be there and be plausible, no question asks for them.
FUELL = {
    "Protokolle": (["Runde Planung", "Runde Einkauf", "Runde Betrieb", "Elternabend", "Vereinssitzung", "Hausversammlung"], ["Anwesend", "Besprochen", "Beschlossen", "Offen"], [
        "Anwesend waren {n} Personen, {name} hat das Protokoll geführt.", "Der Termin am {tag} wurde um {n} Tage verschoben, weil zwei Zusagen fehlten.",
        "{name} kümmert sich um das Angebot und meldet sich bis zum {tag}.", "Über den Vorschlag mit {n} Plätzen wurde lange gesprochen, eine Mehrheit fand er nicht.",
        "Beschlossen wurde, die Kosten von {preis} Euro auf zwei Jahre zu verteilen.", "Die Liste der offenen Punkte ist auf {n} geschrumpft, der älteste stammt vom {tag}.",
        "{name} hat Bedenken wegen des Zeitplans und möchte erst die Lieferung abwarten.", "Der Schlüssel zum Lagerraum bleibt bei {name}, eine Kopie wird nachgemacht."]),
    "Bücher": (["Der lange Weg", "Stille Wasser", "Kleine Geschichte der Zeit", "Das Haus am Hang", "Wolken lesen", "Handbuch der Knoten"], ["Inhalt", "Zitate", "Gedanken"], [
        "Das Kapitel ab Seite {n} erklärt den Hintergrund am besten.", "{name} hat das Buch empfohlen, gelesen im Urlaub bis zum {tag}.",
        "Der Anfang zieht sich, ab der Mitte liest es sich in einem Rutsch.", "Die Hauptfigur trifft eine Entscheidung, die man ihr erst am Ende glaubt.",
        "Gebunden kostete es {preis} Euro, gebraucht war es deutlich billiger.", "Ein Gedanke daraus: Gewohnheiten ändern sich über die Umgebung, nicht über den Willen.",
        "Verliehen an {name}, bitte bis {tag} zurückholen.", "Beim zweiten Lesen fallen die Hinweise auf, die früh gestreut werden."]),
    "Ausflüge": (["Moorweg", "Burgruine", "Seerunde", "Klamm", "Museumsdorf", "Aussichtsturm"], ["Weg", "Einkehr", "Tipps"], [
        "Der Rundweg ist {n} Kilometer lang und auch mit Kinderwagen machbar.", "Parken kostet {preis} Euro am Tag, ab 16 Uhr ist es frei.",
        "Eingekehrt sind wir bei {name}, der Kuchen war hervorragend.", "Nach Regen sind die Stege rutschig, feste Schuhe lohnen sich.",
        "Am {tag} war es fast leer, am Wochenende darauf überfüllt.", "Der letzte Bus fährt um {uhr} Uhr, den Rückweg also rechtzeitig antreten.",
        "Oben gibt es eine Bank mit Blick über das ganze Tal.", "Für den Aufstieg haben wir {n} Minuten gebraucht, mit vielen Pausen."]),
    "Rezepte": (["Kürbissuppe", "Pfannkuchen", "Kartoffelgratin", "Apfelkuchen", "Bohneneintopf", "Pilzrisotto"], ["Zutaten", "Zubereitung", "Notizen"], [
        "Man braucht {n}0 Gramm Butter, zwei Zwiebeln und etwas Muskat.", "Bei mittlerer Hitze {n} Minuten köcheln lassen und ab und zu umrühren.",
        "Das Rezept stammt von {name} und reicht für vier Personen.", "Beim letzten Mal am {tag} war es zu salzig, also erst am Ende abschmecken.",
        "Reste lassen sich gut einfrieren und halten etwa drei Monate.", "Statt Sahne geht auch Hafercreme, dann wird es etwas dünner.",
        "Den Teig eine halbe Stunde ruhen lassen, sonst reißt er beim Ausrollen.", "Dazu passt ein einfacher grüner Salat mit Senfdressing."]),
    "Technik/Fehler": (["Anzeige flackert", "Update hängt", "Ton fehlt", "Speicher voll", "Verbindung langsam", "Anmeldung scheitert"], ["Beobachtung", "Ursache", "Lösung"], [
        "Der Fehler trat am {tag} zum ersten Mal auf und danach alle {n} Stunden.", "Im Protokoll steht um {uhr} Uhr eine Warnung mit der Nummer {n}7.",
        "Ein Neustart half nur kurz, nach {n} Minuten war alles wie vorher.", "Schuld war eine alte Einstellung, die beim Umzug übernommen wurde.",
        "{name} hatte dasselbe Problem und tauschte am Ende das Kabel.", "Seit der Version {n}.4 ist es nicht mehr vorgekommen.",
        "Zum Prüfen die Ausgabe in eine Datei schreiben und nach dem Zeitstempel suchen.", "Das Ersatzteil kostete {preis} Euro und war nach zwei Tagen da."]),
    "Ideen": (["Regal im Flur", "Tauschbörse", "Lernkarten", "Bienenwiese", "Fotobuch", "Lesekreis"], ["Idee", "Dafür und dagegen", "Nächster Schritt"], [
        "Die Idee kam im Gespräch mit {name} am {tag}.", "Material für ungefähr {preis} Euro, der Rest ist noch vorhanden.",
        "Dagegen spricht der Platz, es fehlen etwa {n} Zentimeter.", "Zuerst ein kleiner Versuch mit {n} Stück, danach entscheiden.",
        "Vorbild ist ein Beitrag aus einer Zeitschrift, der Ausschnitt liegt in der Mappe.", "Wenn es im Frühjahr noch gefällt, wird es umgesetzt.",
        "{name} würde mitmachen, hat aber erst ab {tag} Zeit.", "Wichtig ist, dass es ohne Pflege funktioniert, sonst schläft es wieder ein."]),
}
NAMEN = ["Renate", "Tobias", "Frau Kern", "Herr Albrecht", "Sofia", "Emre", "Lars", "Beate"]


def absatz(z, saetze):
    def fuellen(s):
        return s.format(n=z.randint(3, 58), name=z.choice(NAMEN), preis=z.randint(12, 390), uhr=f"{z.randint(6, 21)}:{z.choice(['05', '20', '35', '50'])}",
                        tag=f"{z.randint(1, 28)}.{z.randint(1, 12)}.202{z.randint(3, 6)}")
    return "\n\n".join(" ".join(fuellen(s) for s in z.sample(saetze, z.randint(3, len(saetze)))) for _ in range(z.randint(1, 2)))


def notiz(z, art, titel):
    _, teile, saetze = FUELL[art]
    return f"# {titel}\n" + "\n".join(f"## {t}\n{absatz(z, saetze)}" for t in teile) + "\n"


def bestand(ordner, gespraeche):
    z = random.Random(2026)
    alle = {}
    for nr, block in enumerate((HIER / "notizen.txt").read_text(encoding="utf-8").split("=== ")[1:]):
        pfad, text = block.split("\n", 1)
        # every second note without headings, only bold lines: one long section, as real notes have them too
        alle[pfad.strip()] = re.sub(r"(?m)^## (.*)$", r"\n**\1**", text) if nr % 2 else text
    arten = list(FUELL)
    i = 0
    while len(alle) < NOTIZEN:
        art = arten[i % len(arten)]
        themen = FUELL[art][0]
        titel = f"{themen[(i // len(arten)) % len(themen)]} {i // len(arten) // len(themen) + 1}"
        alle[f"{art}/{titel}.md"] = notiz(z, art, titel)
        i += 1
    # Conversations only make the memory as big as it was; the search leaves them out by default.
    # 20 different ones, repeated: equal title and text share a vector, so the import stays short.
    muster = [f"# Gespräch {k}\n" + "\n".join(f"## Nachricht {m}\n{absatz(z, FUELL[z.choice(arten)][2])}" for m in range(ABSCHNITTE_JE_GESPRAECH)) for k in range(20)]
    for k in range(gespraeche):
        alle[f"claude.ai Export/{k // 20:03}/Gespräch {k % 20}.md"] = muster[k % 20]
    for pfad, text in alle.items():
        p = ordner / pfad
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text, encoding="utf-8")


class Werkzeug:
    """The MCP server as an assistant starts it."""

    def __init__(self, ngr, umgebung):
        self.p = subprocess.Popen([ngr, "werkzeuge"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env=umgebung, text=True, encoding="utf-8")
        self.nr = 0

    def ruf(self, methode, werte):
        self.nr += 1
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.nr, "method": methode, "params": werte}) + "\n")
        self.p.stdin.flush()
        return json.loads(self.p.stdout.readline())["result"]

    def erinnern(self, frage, **mehr):
        return self.ruf("tools/call", {"name": "erinnern", "arguments": {"frage": frage, **mehr}})["content"][0]["text"]


def gestoppt(f):
    t = time.perf_counter()
    r = f()
    return r, time.perf_counter() - t


def prozessor(pid):
    """Processor seconds a process has used so far (Linux only)."""
    try:
        f = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
        return (int(f[11]) + int(f[12])) / os.sysconf("SC_CLK_TCK")
    except OSError:
        return None


def zahlen(texte):
    t = [len(x) / 4 for x in texte if x]
    return {"mittel": round(statistics.mean(t)), "kleinste": round(min(t)), "groesste": round(max(t))} if t else None


def zeiten(s):
    return {"mitte": round(statistics.median(s), 2), "kuerzeste": round(min(s), 2), "laengste": round(max(s), 2)}


def main():
    a = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    a.add_argument("ngr")
    a.add_argument("--modelle", default="")
    a.add_argument("--modell", default="bge-m3")
    a.add_argument("--gespraeche", type=int, default=0)
    a.add_argument("--anzahl", type=int, help="hits asked for by the tool (default: what the program does by itself)")
    a.add_argument("--leistung", choices=["leise", "kurz", "voll"], default="leise", help="how hard the program may work (default: what a new installation has)")
    a.add_argument("--fragen", default="fragen.json", help="file with the questions, next to this script")
    a.add_argument("--karte", action="store_true", help="use the graphics card")
    a.add_argument("--json", help="also write every answer to this file")
    a = a.parse_args()
    ngr = str(Path(a.ngr).resolve())
    t = Path(tempfile.mkdtemp(prefix="neurogram-leistung-"))
    daten = t / "daten" / "Neurogram"
    for o in (daten, t / "heim", t / "leer"):
        o.mkdir(parents=True)
    bestand(t / "notizen", a.gespraeche)
    # up to 0.2 the data folder could only be moved through XDG_DATA_HOME
    umgebung = {**os.environ, "NEUROGRAM_DATEN": str(daten), "XDG_DATA_HOME": str(t / "daten"), "HOME": str(t / "heim"), "NEUROGRAM_VERLAEUFE": str(t / "leer")}
    (daten / "einstellungen.json").write_text(json.dumps({
        "notizen": str(t / "notizen"), "modelle": str(Path(a.modelle).resolve()), "suchmodell": a.modell, "grafikkarte": a.karte, "leistung": a.leistung,
        "verlaeufe": False, "claude": False, "autostart": False, "updates": False, "eingerichtet": True, "port": 0}), encoding="utf-8")
    fragen = json.loads((HIER / a.fragen).read_text(encoding="utf-8"))
    dienst = None
    try:
        _, einlesen = gestoppt(lambda: subprocess.run([ngr, "einlesen"], env=umgebung, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        dienst = subprocess.Popen([ngr, "dienst"], env=umgebung, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

        def stand():
            r = subprocess.run([ngr, "status"], env=umgebung, capture_output=True, text=True, encoding="utf-8")
            return json.loads(r.stdout) if r.returncode == 0 else None
        ende = time.time() + 300
        while not (s := stand()) or not s["letzter_abgleich"]:
            if time.time() > ende or dienst.poll() is not None:
                sys.exit("Der Dienst startet nicht: " + (daten / "protokoll.log").read_text(encoding="utf-8"))
            time.sleep(0.5)
        if a.leistung == "voll" and a.modell and not (s["geladen"] and s["nachsortierer"]):
            sys.exit("Suchmodell oder Nachsortierer fehlt: " + (daten / "protokoll.log").read_text(encoding="utf-8"))

        def einblenden(frage, nr):
            return subprocess.run([ngr, "einblenden"], env=umgebung, input=json.dumps({"prompt": frage, "session_id": f"s{nr}"}), capture_output=True, text=True, encoding="utf-8").stdout
        w = Werkzeug(ngr, umgebung)
        w.ruf("initialize", {"clientInfo": {"name": "leistung"}})
        w.erinnern("Aufwärmen, zählt nicht mit")
        mehr = {"anzahl": a.anzahl} if a.anzahl else {}
        einzeln = []
        for nr, (frage, antwort) in enumerate(fragen["genaue_antwort"]):
            wt, ws = gestoppt(lambda: w.erinnern(frage, **mehr))
            vorher = prozessor(dienst.pid)
            ht, hs = gestoppt(lambda: einblenden(frage, nr))
            last = None if vorher is None else prozessor(dienst.pid) - vorher
            einzeln.append({"frage": frage, "werkzeug": wt, "werkzeug_s": ws, "werkzeug_ok": any(x in wt for x in antwort),
                            "hook": ht, "hook_s": hs, "hook_last": last, "hook_ok": any(x in ht for x in antwort)})
        passend = [einblenden(f, f"p{i}") for i, f in enumerate(fragen["passend"])]
        unpassend = [einblenden(f, f"u{i}") for i, f in enumerate(fragen["unpassend"])]
        w.p.stdin.close()
        erg = {
            "version": s["version"], "modell": a.modell or "ohne", "geraet": s["geraet"], "abschnitte": s["abschnitte"], "einlesen_s": round(einlesen, 1),
            "leistung": a.leistung, "prozessor_s_je_nachricht": zeiten([e["hook_last"] for e in einzeln]) if einzeln[0]["hook_last"] is not None else None,
            "werkzeug": {"richtig": sum(e["werkzeug_ok"] for e in einzeln), "token": zahlen([e["werkzeug"] for e in einzeln]), "sekunden": zeiten([e["werkzeug_s"] for e in einzeln])},
            "hook": {"richtig": sum(e["hook_ok"] for e in einzeln), "token": zahlen([e["hook"] for e in einzeln] + passend), "sekunden": zeiten([e["hook_s"] for e in einzeln]),
                     "passend_eingeblendet": sum(map(bool, passend)), "unpassend_eingeblendet": sum(map(bool, unpassend))},
        }
        print(json.dumps(erg, ensure_ascii=False, indent=1))
        if a.json:
            Path(a.json).write_text(json.dumps({**erg, "einzeln": einzeln, "passend": passend, "unpassend": unpassend}, ensure_ascii=False, indent=1), encoding="utf-8")
    finally:
        if dienst:
            subprocess.run([ngr, "beenden"], env=umgebung, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            try:
                dienst.wait(10)
            except subprocess.TimeoutExpired:
                dienst.kill()
        shutil.rmtree(t, ignore_errors=True)


if __name__ == "__main__":
    main()
