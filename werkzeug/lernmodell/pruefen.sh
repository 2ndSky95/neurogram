#!/usr/bin/env bash
# Fetches a learning model, lets it learn from a sample conversation and checks what it found.
# Usage: pruefen.sh <path to ngr> <model>
set -euo pipefail
NGR="$1"; MODELL="$2"
HIER="$(cd "$(dirname "$0")" && pwd)"
export NEUROGRAM_DATEN="${RUNNER_TEMP:-$(mktemp -d)}/Jörgs Lernmodell"   # umlauts and a space, as in many user names
# the runners have no graphics card; Windows' stand-in for one is no help
"$NGR" einstellen grafikkarte=nein > /dev/null
echo "$(date +%T) Laden"
"$NGR" lernmodell "$MODELL" --holen
echo "$(date +%T) Lernen"
aus="$("$NGR" lernmodell "$MODELL" "$HIER/gespraech.txt")" || { echo "$aus"; tail -40 "$NEUROGRAM_DATEN/lernmodell.log"; exit 1; }
echo "$aus"
for wort in PostgreSQL 9310; do
  grep -q "$wort" <<< "$aus" || { echo "FEHLER: „$wort“ wurde nicht gelernt."; exit 1; }
done
# after the test nothing may keep running
sleep 2
if [ "${RUNNER_OS:-}" = Windows ]; then laeuft="$(tasklist | grep -i llama-server || true)"; else laeuft="$(pgrep -f llama-server || true)"; fi
[ -z "$laeuft" ] || { echo "FEHLER: Das Lernmodell läuft noch."; exit 1; }
echo "--- Protokoll"; head -60 "$NEUROGRAM_DATEN/lernmodell.log"; echo "---"; tail -15 "$NEUROGRAM_DATEN/lernmodell.log"
