#!/usr/bin/env bash
# The Linux package with a real user: the window ends with everything else, an update changes nothing,
# removing the package puts the user's folder back. Makes a user "ngtest". Only for throwaway machines. Root.
# Usage: linux-paket-test.sh <neurogram.deb> [<neurogram.rpm>]
set -euo pipefail
deb="$(readlink -f "$1")"; rpm="${2:-}"
wer=ngtest; heim=/home/$wer; daten=$heim/.local/share/Neurogram
fort() { echo "✗ $*" >&2; ps ax -o pid,user,args | grep -E 'ngr|neurogram' | grep -v grep >&2 || true; tail -20 "$daten/protokoll.log" 2> /dev/null >&2 || true; exit 1; }
gut() { echo "✓ $*"; }
als() { runuser -u $wer -- env -i HOME=$heim USER=$wer PATH=/usr/bin:/bin NEUROGRAM_PORT=47834 ${LD_LIBRARY_PATH:+LD_LIBRARY_PATH="$LD_LIBRARY_PATH"} "$@"; }
laufend() { ps ax -o args= | awk '$1 ~ /\/?(ngr|neurogram)$/' ; }
warte() { for _ in $(seq 1 150); do "$@" && return 0; sleep 0.2; done; return 1; }
keiner() { [ -z "$(laufend)" ]; }
fenster() { als xvfb-run -a neurogram "$@" > /tmp/fenster.log 2>&1 & }

useradd -m $wer
als mkdir -p $heim/.claude $heim/Notizen $daten
echo '{"model": "x"}' | als tee $heim/.claude/settings.json > /dev/null
echo '# Haus' | als tee $heim/Notizen/Haus.md > /dev/null
dpkg -i "$deb"
echo '{"suchmodell": "", "nachsortieren": false, "verlaeufe": false, "eingerichtet": true, "autostart": true, "notizen": "'$heim'/Notizen"}' | als tee $daten/einstellungen.json > /dev/null
als ngr connect claude > /dev/null; als ngr connect cursor > /dev/null
als mkdir -p $heim/.config/autostart; echo '[Desktop Entry]' | als tee $heim/.config/autostart/neurogram.desktop > /dev/null
eingetragen() { grep -q einblenden $heim/.claude/settings.json && grep -q neurogram $heim/.cursor/mcp.json; }
eingetragen || fort "Es wurde nichts eingetragen"

fenster --hintergrund
warte als ngr status > /dev/null 2>&1 || { cat /tmp/fenster.log; fort "Das Programm startet den Dienst nicht"; }
als ngr stop
warte keiner || fort "Nach dem Beenden läuft noch etwas"
gut "Beenden: Fenster, Symbol und Dienst sind weg"
fenster --hintergrund
warte als ngr status > /dev/null 2>&1 || fort "Nach dem Öffnen läuft es nicht wieder"
gut "Neurogram öffnen: alles läuft wieder"

vorher="$(cat $heim/.claude/settings.json $heim/.cursor/mcp.json $daten/einstellungen.json)"
dpkg -i "$deb"
[ "$vorher" = "$(cat $heim/.claude/settings.json $heim/.cursor/mcp.json $daten/einstellungen.json)" ] || fort "Das Update hat Einstellungen verändert"
als ngr status > /dev/null || fort "Das Update hat den Dienst beendet"
gut "Update: nichts verändert"

dpkg -r neurogram
warte keiner || fort "Nach dem Entfernen läuft noch etwas"
[ "$(tr -d ' \n' < $heim/.claude/settings.json)" = '{"model":"x"}' ] || fort "settings.json: $(cat $heim/.claude/settings.json)"
[ -e $heim/.cursor/mcp.json ] && fort "Der Eintrag für Cursor ist noch da"
[ -n "$(find $heim/.config/autostart -name '*eurogram*' 2> /dev/null)" ] && fort "Der Autostart ist noch da"
[ -f $daten/neurogram.ng ] || fort "Das Wissen ist weg"
[ "$(cat $heim/Notizen/Haus.md)" = '# Haus' ] || fort "Eine Notiz ist verändert"
[ -e /usr/bin/ngr ] && fort "Das Programm ist noch da"
gut "Entfernen: Einträge weg, Notizen und Wissen da"

if [ -n "$rpm" ]; then
  rpm -qp --scripts "$rpm" 2> /dev/null | grep -A3 preuninstall | grep -q bin/sh || fort "Im rpm fehlt der Schritt vor dem Entfernen"
  gut "Das rpm hat denselben Schritt"
fi
userdel -r $wer 2> /dev/null || true
