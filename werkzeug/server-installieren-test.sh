#!/usr/bin/env bash
# Installs the server with server/installieren.sh on this machine, uses it, updates and removes it.
# Changes the machine: only for throwaway machines.
# Usage: server-installieren-test.sh [ngr-….tar.gz]      (without a file: the latest version from GitHub)
set -euo pipefail
NEUROGRAM_PAKET="${1:+$(cd "$(dirname "$1")" && pwd)/$(basename "$1")}"
SKRIPT="$(cd "$(dirname "$0")/.." && pwd)/server/installieren.sh"
AUS="$(mktemp)"
URL=http://127.0.0.1:47800
SCHLUESSEL='ng_[0-9a-f]\{64\}'
fehler() { echo "FEHLER: $1"; sed "s/$SCHLUESSEL/ng_…/" "$AUS"; exit 1; }
ruf() { curl -sS --fail-with-body -X POST "$URL$1" -H "Authorization: Bearer $2" -d "$3"; }
# the terminal's language must reach the script through sudo; the Mac runners set LC_ALL, which would win over it
lauf() { sudo env -u LC_ALL -u LC_MESSAGES LANG="${SPRACHE:-de_DE.UTF-8}" NEUROGRAM_PAKET="$NEUROGRAM_PAKET" NEUROGRAM_NAME='Büro & "Team"' "$@" > "$AUS" 2>&1; }

echo "== Einrichten"
lauf /bin/bash "$SKRIPT" || fehler "Das Einrichten ist fehlgeschlagen."
sed "s/$SCHLUESSEL/ng_…/" "$AUS"
TOKEN="$(grep -o "$SCHLUESSEL" "$AUS" | head -1)"
[ -n "$TOKEN" ] || fehler "Kein Schlüssel gezeigt."
grep -q 'Adresse: *http://[0-9.]*:47800' "$AUS" || fehler "Keine Adresse gezeigt."
ruf /status "$TOKEN" '{}' | grep -q '"name":"Büro  Team"' || fehler "Der Name stimmt nicht."
ruf /merken "$TOKEN" '{"titel":"Sicherung","text":"Das Backup startet jede Nacht um drei Uhr auf dem Server."}' > /dev/null
# no word in common: only a loaded search model finds it
ruf /suche "$TOKEN" '{"frage":"Wann läuft die Datensicherung?","n":1}' | grep -q Sicherung || fehler "Die Suche findet die Notiz nicht."
if [ -r /var/lib/neurogram/zugang.json ] || [ -r /usr/local/var/neurogram/zugang.json ]; then fehler "Jeder auf dem Rechner kann die Daten lesen."; fi

echo "== Verwalten"
lauf neurogram-server neu anna lesen || fehler "Zugang anlegen ging nicht."
ANNA="$(grep -o "$SCHLUESSEL" "$AUS")"
ruf /suche "$ANNA" '{"frage":"Backup","n":1}' | grep -q Sicherung || fehler "Der neue Zugang geht nicht."
[ "$(curl -s -o /dev/null -w '%{http_code}' -X POST $URL/merken -H "Authorization: Bearer $ANNA" -d '{"titel":"x","text":"y"}')" = 403 ] || fehler "Ein Leser durfte schreiben."
lauf neurogram-server liste && grep -q anna "$AUS" || fehler "anna fehlt in der Liste."
SPRACHE=en_US.UTF-8 lauf neurogram-server status && grep -q 'server is running' "$AUS" || fehler "Der Stand auf Englisch stimmt nicht."
lauf neurogram-server weg anna || fehler "Zugang entfernen ging nicht."

echo "== Absturz"
sudo pkill -9 -x ngr
for _ in $(seq 1 60); do sleep 1; curl -fs "$URL/gesund" > /dev/null && break; done
curl -fsS "$URL/gesund" > /dev/null || fehler "Nach einem Absturz startet der Server nicht wieder."

echo "== Aktualisieren"
lauf /bin/bash "$SKRIPT" || fehler "Das Aktualisieren ist fehlgeschlagen."
if grep -q "$SCHLUESSEL" "$AUS"; then fehler "Beim Aktualisieren entstand ein neuer Schlüssel."; fi
ruf /suche "$TOKEN" '{"frage":"Backup","n":1}' | grep -q Sicherung || fehler "Nach dem Aktualisieren fehlt das Wissen."

echo "== Entfernen"
lauf neurogram-server entfernen --ja || fehler "Das Entfernen ist fehlgeschlagen."
if curl -fs "$URL/gesund" > /dev/null; then fehler "Der Server läuft nach dem Entfernen noch."; fi
[ ! -e /usr/local/bin/neurogram-server ] || fehler "Der Befehl ist noch da."
sudo test -s /var/lib/neurogram/neurogram.ng || sudo test -s /usr/local/var/neurogram/neurogram.ng || fehler "Das Wissen wurde gelöscht."

echo "== Noch einmal einrichten: das alte Wissen gilt weiter"
lauf /bin/bash "$SKRIPT" || fehler "Das zweite Einrichten ist fehlgeschlagen."
ruf /suche "$TOKEN" '{"frage":"Backup","n":1}' | grep -q Sicherung || fehler "Das alte Wissen ist nicht mehr da."
echo "Bestanden."
