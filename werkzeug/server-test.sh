#!/usr/bin/env bash
# Starts a server in a temporary folder and checks it end to end:
# access tokens and roles, writing, and that the search finds by meaning.
# Usage: server-test.sh <path to ngr> [model]      (model "" = words only, nothing is downloaded)
set -euo pipefail
NGR="$(realpath "$1")"
MODELL="${2-multilingual-e5-small}"
T="$(mktemp -d)"
export NEUROGRAM_DATEN="$T/daten" NEUROGRAM_MODELL="$MODELL" NEUROGRAM_PORT=47811
URL="http://127.0.0.1:$NEUROGRAM_PORT"

"$NGR" server --adresse 127.0.0.1 --name Probe > "$T/aus.log" 2>&1 &
PID=$!
trap 'kill $PID 2>/dev/null || true' EXIT
fehler() { echo "FEHLER: $1"; echo "--- Ausgabe des Servers"; sed 's/ng_[0-9a-f]\{64\}/ng_…/' "$T/aus.log"; exit 1; }

for _ in $(seq 1 900); do
  "$NGR" gesund 2>/dev/null && break
  kill -0 $PID 2>/dev/null || fehler "Der Server ist beendet."
  sleep 1
done
"$NGR" gesund || fehler "Der Server antwortet nicht."

TOKEN="$(grep -o 'ng_[0-9a-f]\{64\}' "$T/aus.log" | head -1)"
[ -n "$TOKEN" ] || fehler "Kein erster Zugang gezeigt."
grep -q "$TOKEN" "$NEUROGRAM_DATEN/zugang.json" && fehler "Der Schlüssel steht im Klartext in zugang.json."

ruf() { curl -sS -X POST "$URL$1" -H "Authorization: Bearer $2" -H 'Content-Type: application/json' -d "$3"; }
code() { curl -sS -o /dev/null -w '%{http_code}' -X POST "$URL$1" -H "Authorization: Bearer $2" -H 'Content-Type: application/json' -d "$3"; }

[ "$(code /status kein-schluessel '{}')" = 401 ] || fehler "Ohne Schlüssel kam kein 401."
[ "$(code /beenden "$TOKEN" '{}')" = 404 ] || fehler "/beenden ist übers Netz erreichbar."

ruf /merken "$TOKEN" '{"titel":"Urlaubsregel","text":"Urlaub wird vier Wochen vorher im Kalender eingetragen.","bereich":"Büro"}' > /dev/null
ruf /merken "$TOKEN" '{"titel":"Kuchen","text":"Für den Kuchen braucht man Mehl, Eier und Zucker.","bereich":"Küche"}' > /dev/null
ruf /merken "$TOKEN" '{"titel":"Sicherung","text":"Das Backup startet jede Nacht um drei Uhr auf dem Server.","bereich":"Technik"}' > /dev/null

LESER="$("$NGR" zugang neu leser lesen | grep -o 'ng_[0-9a-f]\{64\}')"
"$NGR" access add writer write | grep -q 'ng_[0-9a-f]\{64\}' || fehler "Der englische Befehl legt keinen Zugang an."
"$NGR" access list | grep -q "^leser *read " || fehler "Die Rolle wird nicht englisch angezeigt."
grep -q '"rolle": "schreiben"' "$NEUROGRAM_DATEN/zugang.json" || fehler "Die Rolle wird nicht wie bisher gespeichert."
[ "$(code /merken "$LESER" '{"titel":"X","text":"y"}')" = 403 ] || fehler "Ein Leser durfte schreiben."

# notes of another device arrive whole; a path cannot leave the server's own tree
ABL="$(ruf /ablegen "$TOKEN" '{"herkunft":"Laptop","notizen":[{"pfad":"Haus/Heizung.md","titel":"Heizung","inhalt":"# Heizung\n\nTherme: Wartung jedes Jahr im Oktober."},{"pfad":"../../etc/draussen.txt","inhalt":"x"},{"pfad":"leer.md","inhalt":"  "}]}')"
echo "$ABL" | grep -q '"neu":1' || fehler "Ablegen hat die Notiz nicht angenommen: $ABL"
echo "$ABL" | grep -q '"ausgelassen":2' || fehler "Ablegen hat einen unerlaubten Pfad nicht ausgelassen: $ABL"
ruf /ablegen "$TOKEN" '{"notizen":[{"pfad":"Haus/Heizung.md","titel":"Heizung","inhalt":"# Heizung\n\nTherme: Wartung jedes Jahr im Oktober."}]}' | grep -q '"gleich":1' || fehler "Dieselbe Notiz wurde ein zweites Mal abgelegt."
[ "$(code /ablegen "$LESER" '{"notizen":[]}')" = 403 ] || fehler "Ein Leser durfte Notizen ablegen."
[ "$(code /hochladen "$TOKEN" '{}')" = 404 ] || fehler "/hochladen ist übers Netz erreichbar."

erster() { python3 -c 'import json,sys; t=json.load(sys.stdin)["treffer"]; print(t[0]["titel"] if t else "")'; }
[ "$(ruf /suche "$LESER" '{"frage":"Urlaub Kalender","n":1}' | erster)" = Urlaubsregel ] || fehler "Die Wortsuche findet die Notiz nicht."
[ "$(ruf /suche "$LESER" '{"frage":"Therme Wartung","n":1}' | erster)" = Heizung ] || fehler "Die abgelegte Notiz wird nicht gefunden."

if [ -n "$MODELL" ]; then
  # (the Heizung note above shares no word with this question either, not even an article:
  # without a reranker a single common word would outweigh the meaning among four notes)
  # question and note share no word: only a working search model finds this
  ruf /status "$LESER" '{}'; echo
  [ "$(ruf /suche "$LESER" '{"frage":"Wann läuft die Datensicherung?","n":1}' | erster)" = Sicherung ] || fehler "Die Bedeutungssuche findet die Notiz nicht."
  "$NGR" modell "$MODELL" --prozessor
fi
echo "Server-Test bestanden ($(uname -m), Modell: ${MODELL:-ohne})."
