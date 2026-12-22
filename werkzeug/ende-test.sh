#!/usr/bin/env bash
# Quitting and removing on Linux and Mac, from beginning to end, in a home folder of its own:
# after quitting nothing runs and no AI tool starts it; after removing the home folder is as before.
# Usage: ende-test.sh <ngr>
set -euo pipefail
ngr="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
t="$(mktemp -d)"
# without Claude Code's own program: it writes things of its own into its files
export PATH=/usr/bin:/bin:/usr/sbin:/sbin HOME="$t/heim" NEUROGRAM_PORT="${NEUROGRAM_PORT:-47833}"
unset XDG_DATA_HOME XDG_CONFIG_HOME XDG_CACHE_HOME NEUROGRAM_DATEN NEUROGRAM_HEIM NEUROGRAM_CLAUDE_ORDNER CODEX_HOME
if [ "$(uname)" = Darwin ]; then daten="$HOME/Library/Application Support/Neurogram"; else daten="$HOME/.local/share/Neurogram"; fi
fort() { echo "✗ $*" >&2; tail -20 "$daten/protokoll.log" 2>/dev/null >&2 || true; exit 1; }
gut() { echo "✓ $*"; }
aufraeumen() { "$ngr" stop > /dev/null 2>&1 || true; rm -rf "$t"; }
trap aufraeumen EXIT
laeuft() { "$ngr" status > /dev/null 2>&1; }
prozesse() { ps ax -o args= | awk -v n="$ngr " 'index($0 " ", n) == 1'; }
warte() { for _ in $(seq 1 100); do "$@" && return 0; sleep 0.2; done; return 1; }
starten() { "$ngr" dienst > /dev/null 2>&1 & warte laeuft || fort "Der Dienst startet nicht"; }
# one question to the tools, as an AI asks it
frage() { printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"recall","arguments":{"query":"Backup"}}}' | "$ngr" mcp; }
hook() { printf '%s' '{"prompt":"Wann läuft das Backup in der Nacht?","session_id":"s1"}' | "$ngr" einblenden; }

# a home folder with settings of the user's own
mkdir -p "$HOME/.claude" "$HOME/.codex" "$HOME/.cursor" "$HOME/.gemini" "$HOME/Notizen/Haus"
echo '{"model": "x", "permissions": {"allow": ["Bash(ls)"]}, "hooks": {"SessionStart": [{"hooks": [{"type": "command", "command": "eigenes.sh"}]}]}}' > "$HOME/.claude/settings.json"
echo '{"mcpServers": {"anderer": {"command": "npx"}}, "zahl": 1}' > "$HOME/.claude.json"
printf '# Meine Regeln\n\n- kurz\n' > "$HOME/.claude/CLAUDE.md"
printf 'model = "x"\n\n[mcp_servers.anderer]\ncommand = "npx"\n' > "$HOME/.codex/config.toml"
printf '# Codex\n' > "$HOME/.codex/AGENTS.md"
echo '{"mcpServers": {"anderer": {"command": "npx"}}}' > "$HOME/.cursor/mcp.json"
echo '{"theme": "dunkel"}' > "$HOME/.gemini/settings.json"
printf '# Backup\n\nDas Backup läuft um 3 Uhr.\n' > "$HOME/Notizen/Haus/Backup.md"
cp -R "$HOME" "$t/vorher"
# JSON files may be written anew: compared is what they say
gleich() {
  python3 -I - "$t/vorher" "$HOME" "$daten" <<'P'
import json, os, sys
alt, neu, daten = sys.argv[1:]
def lies(o):
    m = {}
    for w, _, d in os.walk(o):
        if w.startswith(daten): continue
        for n in d:
            p = os.path.join(w, n); t = open(p, encoding="utf8").read()
            m[os.path.relpath(p, o)] = json.loads(t) if n.endswith(".json") else t
    return m
a, n = lies(alt), lies(neu)
schlecht = [k for k in sorted(set(a) | set(n)) if a.get(k) != n.get(k)]
for k in schlecht: print(k, "\n  vorher:", a.get(k), "\n  jetzt: ", n.get(k))
sys.exit(bool(schlecht))
P
}
einrichten() {
  "$ngr" einstellen notizen="$HOME/Notizen" verlaeufe=nein > /dev/null
  python3 -I - "$daten/einstellungen.json" <<'P'
import json, sys
e = json.load(open(sys.argv[1])); e.update(suchmodell="", nachsortieren=False, eingerichtet=True); json.dump(e, open(sys.argv[1], "w"))
P
  "$ngr" connect claude > /dev/null
  # what `claude mcp add` and "always allow" write
  python3 -I - "$HOME/.claude.json" "$HOME/.claude/settings.json" "$ngr" <<'P'
import json, sys
d, s, ngr = sys.argv[1:]
v = json.load(open(d)); v["mcpServers"]["neurogram"] = {"type": "stdio", "command": ngr, "args": ["werkzeuge"], "env": {}}; json.dump(v, open(d, "w"))
v = json.load(open(s)); v["permissions"]["allow"].append("mcp__neurogram__recall"); json.dump(v, open(s, "w"))
P
  "$ngr" connect codex --hooks --hinweis > /dev/null
  "$ngr" connect gemini --hooks > /dev/null
  "$ngr" connect cursor > /dev/null
}

einrichten
gleich > /dev/null && fort "Es wurde gar nichts eingetragen"
starten
warte sh -c "'$ngr' suche Backup | grep -q '3 Uhr'" || fort "Die Notiz wird nicht gefunden"
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"remember","arguments":{"title":"Drucker","text":"Der Drucker steht im Keller.","area":"Technik"}}}' | "$ngr" mcp | grep -q '"isError":true' && fort "Merken geht nicht"
[ -n "$(hook)" ] || fort "Der Hook liefert nichts, der Test prüfte so nichts"

"$ngr" stop
laeuft && fort "Der Dienst läuft nach dem Beenden noch"
[ -z "$(prozesse)" ] || fort "Nach dem Beenden läuft noch: $(prozesse)"
gut "Beenden: nichts läuft mehr"
a="$(frage)"
grep -q '"isError":true' <<< "$a" && fort "Das Werkzeug meldet einen Fehler: $a"
grep -qi 'neurogram' <<< "$a" || fort "Das Werkzeug sagt nicht, was los ist: $a"
[ -z "$(hook)" ] || fort "Der Hook schreibt nach dem Beenden etwas in das Gespräch"
"$ngr" kern < /dev/null > "$t/kern.txt" || fort "Der Hook zum Beginn meldet einen Fehler"
[ -s "$t/kern.txt" ] && fort "Der Hook zum Beginn schreibt etwas: $(cat "$t/kern.txt")"
sleep 2
{ laeuft || [ -n "$(prozesse)" ]; } && fort "Eine KI hat den beendeten Dienst wieder gestartet"
gut "Eine KI startet ihn nicht wieder und bekommt keinen Fehler"

for pause in 0 0.05 0.3; do
  "$ngr" dienst > /dev/null 2>&1 & sleep "$pause"
  # stopped before it answers: also then it has to go
  while ! [ -e "$daten/.dienst" ]; do sleep 0.02; done
  "$ngr" stop
  sleep 1.5
  # with no pause at all the start may come after the stop: started by hand it then rightly runs
  [ "$pause" = 0 ] || [ -z "$(prozesse)" ] || fort "Beim Starten beendet, läuft trotzdem ($pause s)"
done
"$ngr" stop
[ -z "$(prozesse)" ] || fort "Läuft noch: $(prozesse)"
gut "Beenden wirkt auch mitten im Start"

"$ngr" stop --update
frage > /dev/null; sleep 1
laeuft && fort "Ein Update hebt das Beenden auf"
starten; "$ngr" stop --update
laeuft && fort "Für ein Update hört der Dienst nicht auf"
frage | grep -q 'Backup' || fort "Nach einem Update startet der Dienst nicht von selbst"
gut "Update: hält nur kurz an, danach geht es weiter, Beendetes bleibt beendet"

"$ngr" cleanup --check || fort "Das Wissen wird nicht erkannt"
"$ngr" cleanup > "$t/weg.txt" 2>&1 || fort "$(cat "$t/weg.txt")"
grep -q 'Not undone' "$t/weg.txt" && fort "$(cat "$t/weg.txt")"
[ -z "$(prozesse)" ] || fort "Nach dem Entfernen läuft noch: $(prozesse)"
gleich || fort "Der Ordner ist nicht wie vorher"
[ -f "$daten/neurogram.ng" ] || fort "Das Wissen ist weg, obwohl es bleiben sollte"
gut "Entfernen: alles wie vorher, Notizen und Wissen sind noch da"

# installed again: the knowledge is there; the notes live in the knowledge file only
einrichten
python3 -I - "$daten/einstellungen.json" <<'P'
import json, sys
e = json.load(open(sys.argv[1])); e.update(wissen_ort="datenbank", notizen=None); json.dump(e, open(sys.argv[1], "w"))
P
starten
"$ngr" suche Drucker | grep -q Keller || fort "Das Wissen von vorher fehlt"
"$ngr" cleanup --knowledge > "$t/weg.txt" 2>&1 || fort "$(cat "$t/weg.txt")"
[ -e "$daten" ] && fort "Übrig geblieben: $(ls -A "$daten")"
rc=0; "$ngr" cleanup --check || rc=$?
[ "$rc" = 3 ] || fort "Es wird noch Wissen gemeldet"
export="$(find "$HOME" -type d -name 'Neurogram-Notizen' | head -1)"
[ -n "$export" ] && grep -rq '3 Uhr' "$export" || fort "Die Notiz, die nur in der Wissensdatei lag, ist verloren"
rm -rf "$export"; rmdir "$HOME/Documents" 2> /dev/null || true
gleich || fort "Der Ordner ist nicht wie vorher"
gut "Entfernen samt Wissen: nichts bleibt übrig, eigene Notizen sind gerettet"
