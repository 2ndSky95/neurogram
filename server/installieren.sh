#!/usr/bin/env bash
# Neurogram server for Linux and macOS: installs, updates, manages and removes it.
#
#   curl -fsSL https://raw.githubusercontent.com/2ndSky95/neurogram/main/server/installieren.sh | sudo bash
#
# Running it again updates the server; knowledge and access keys stay. Afterwards the same
# script is on the machine as "neurogram-server" (without a command it opens a small menu).
#
# Optional, only read on the first installation:
#   NEUROGRAM_NAME    what the members see (default: name of this machine)
#   NEUROGRAM_PORT    default 47800
#   NEUROGRAM_MODELL  search model from the catalogue; empty = search by words only
#   NEUROGRAM_DOCKER  1 = run in Docker even where the program would run directly
# For tests: NEUROGRAM_PAKET = a local ngr-….tar.gz instead of the download.
#
# Must run with the bash 3.2 of macOS. ${name} always in braces: old versions take the bytes of
# a following „ or … for part of the name.
set -euo pipefail

REPO="https://github.com/2ndSky95/neurogram"
SKRIPT_URL="https://raw.githubusercontent.com/2ndSky95/neurogram/main/server/installieren.sh"
ZIEL=/usr/local/libexec/neurogram-server
BEFEHL=/usr/local/bin/neurogram-server
KONF="$ZIEL/server.conf"
CONTAINER=neurogram-server
MODELL_STANDARD=multilingual-e5-small
SYSTEM="$(uname -s)"
if [ "$SYSTEM" = Darwin ]; then
  NUTZER=_neurogram
  DATEN=/usr/local/var/neurogram
  PLIST=/Library/LaunchDaemons/io.github.2ndsky95.neurogram-server.plist
  DIENST=io.github.2ndsky95.neurogram-server
else
  NUTZER=neurogram
  DATEN=/var/lib/neurogram
  UNIT=/etc/systemd/system/neurogram-server.service
fi

case "${LC_ALL:-${LC_MESSAGES:-${LANG:-}}}" in de*) DEUTSCH=1 ;; *) DEUTSCH=0 ;; esac
s() { if [ "$DEUTSCH" = 1 ]; then printf '%s' "$1"; else printf '%s' "$2"; fi; }
sag() { printf '%s\n' "$(s "$1" "$2")"; }
schritt() { printf '\n> %s\n' "$(s "$1" "$2")"; }
abbruch() { printf '\n%s %s\n' "$(s "Abgebrochen:" "Stopped:")" "$(s "$1" "$2")" >&2; exit 1; }
hat() { command -v "$1" > /dev/null 2>&1; }

# Questions go to the terminal: with "curl | bash" the standard input is this script itself.
frage() { # text -> ANTWORT
  ANTWORT=""
  { printf '%s ' "$1" > /dev/tty && IFS= read -r ANTWORT < /dev/tty; } 2> /dev/null || return 1
}
ja() { frage "$1" || return 1; case "$ANTWORT" in [jJyY]*) return 0 ;; *) return 1 ;; esac; }

# --- settings kept between runs -----------------------------------------------------------

konf() { [ -f "$KONF" ] || return 0; sed -n "s/^$1=//p" "$KONF" | head -1; }
eingerichtet() { [ -f "$KONF" ]; }

einstellungen_lesen() {
  if eingerichtet; then
    NAME="$(konf NEUROGRAM_NAME)"; PORT="$(konf NEUROGRAM_PORT)"; MODELL="$(konf NEUROGRAM_MODELL)"; ART="$(konf ART)"
    return
  fi
  local rechner
  rechner="$(hostname 2> /dev/null || uname -n)"
  # the name ends up in a unit file and a plist: nothing in it may mean something there
  NAME="$(printf '%s' "${NEUROGRAM_NAME:-${rechner%%.*}}" | tr -d '"\\$`<>&%'"'" | tr '\n\r\t' '   ')"
  PORT="${NEUROGRAM_PORT:-47800}"
  MODELL="${NEUROGRAM_MODELL-$MODELL_STANDARD}"
  ART=direkt
  case "$PORT" in '' | *[!0-9]*) abbruch "NEUROGRAM_PORT muss eine Zahl sein." "NEUROGRAM_PORT must be a number." ;; esac
  case "$MODELL" in *[!A-Za-z0-9._-]*) abbruch "NEUROGRAM_MODELL enthält unerlaubte Zeichen." "NEUROGRAM_MODELL contains invalid characters." ;; esac
}

konf_schreiben() {
  printf 'NEUROGRAM_NAME=%s\nNEUROGRAM_PORT=%s\nNEUROGRAM_MODELL=%s\nNEUROGRAM_DATEN=%s\nART=%s\n' \
    "$NAME" "$PORT" "$MODELL" "$([ "$ART" = docker ] && echo /daten || echo "$DATEN")" "$ART" > "$KONF"
  chmod 644 "$KONF"
}

# --- running ngr as the server's own user ---------------------------------------------------

ngr() {
  if [ "$ART" = docker ]; then
    docker run --rm --user "$(id -u "$NUTZER"):$(id -g "$NUTZER")" -v "$DATEN:/daten" "$CONTAINER" ngr "$@" < /dev/null
  elif [ "$SYSTEM" = Darwin ]; then
    (cd / && sudo -u "$NUTZER" env NEUROGRAM_DATEN="$DATEN" "$ZIEL/ngr" "$@" < /dev/null)
  else
    (cd / && runuser -u "$NUTZER" -- env NEUROGRAM_DATEN="$DATEN" "$ZIEL/ngr" "$@" < /dev/null)
  fi
}

gesund() { curl -fsS --noproxy '*' --max-time 3 "http://127.0.0.1:$PORT/gesund" > /dev/null 2>&1; }

# --- installing -----------------------------------------------------------------------------

nutzer_anlegen() {
  id "$NUTZER" > /dev/null 2>&1 && return
  if [ "$SYSTEM" = Darwin ]; then
    # system accounts live below 500; take the first number free for both user and group
    local n=300
    while dscl . -list /Users UniqueID | awk '{print $2}' | grep -qx "$n" || dscl . -list /Groups PrimaryGroupID | awk '{print $2}' | grep -qx "$n"; do n=$((n + 1)); done
    dscl . -create "/Groups/$NUTZER" PrimaryGroupID "$n"
    dscl . -create "/Users/$NUTZER" UniqueID "$n"
    dscl . -create "/Users/$NUTZER" PrimaryGroupID "$n"
    dscl . -create "/Users/$NUTZER" UserShell /usr/bin/false
    dscl . -create "/Users/$NUTZER" NFSHomeDirectory "$DATEN"
    dscl . -create "/Users/$NUTZER" RealName "Neurogram Server"
    dscl . -create "/Users/$NUTZER" IsHidden 1
  else
    useradd --system --user-group --home-dir "$DATEN" --no-create-home --shell /usr/sbin/nologin "$NUTZER"
  fi
}

# The ready-made Linux file needs glibc 2.39. Older systems (Ubuntu 22.04, Debian 12) run it in Docker.
art_waehlen() {
  [ "$SYSTEM" = Linux ] || return 0
  if [ "$ART" = docker ]; then :
  elif [ "${NEUROGRAM_DOCKER:-}" = 1 ]; then ART=docker
  else
    local v
    v="$(getconf GNU_LIBC_VERSION 2> /dev/null | awk '{print $2}')"
    if [ -n "$v" ] && [ "$(printf '2.39\n%s\n' "$v" | sort -V | head -1)" = 2.39 ] && [ -d /run/systemd/system ]; then return 0; fi
    ART=docker
    sag "Dieses Linux ist etwas älter oder ungewöhnlich. Der Server läuft hier in Docker." "This Linux is a little older or unusual. The server runs in Docker here."
  fi
  if ! hat docker; then
    hat apt-get || abbruch "Bitte zuerst Docker installieren und diese Zeile noch einmal ausführen: https://docs.docker.com/engine/install/" "Please install Docker first and run this line again: https://docs.docker.com/engine/install/"
    ja "$(s "Dafür fehlt noch Docker. Jetzt installieren? [j/n]" "Docker is missing for that. Install it now? [y/n]")" || abbruch "Ohne Docker geht es auf diesem System nicht." "It does not work on this system without Docker."
    apt-get update -qq < /dev/null && apt-get install -y -qq docker.io < /dev/null
  fi
  docker info > /dev/null 2>&1 || abbruch "Docker ist da, läuft aber nicht. Bitte Docker starten und noch einmal versuchen." "Docker is there but not running. Please start Docker and try again."
}

paket_holen() {
  local rechner paket
  rechner="$(uname -m)"
  case "$SYSTEM-$rechner" in
    Linux-x86_64) paket=linux-x86_64 ;;
    Linux-aarch64 | Linux-arm64) paket=linux-aarch64 ;;
    Darwin-arm64) paket=macos-arm64 ;;
    # a shell started under Rosetta says x86_64 on Apple Silicon too
    Darwin-x86_64)
      [ "$(sysctl -n hw.optional.arm64 2> /dev/null || true)" = 1 ] || abbruch "Der Server braucht einen Mac mit Apple-Chip (M1 oder neuer). Dieser Mac hat einen Intel-Chip." "The server needs a Mac with an Apple chip (M1 or newer). This Mac has an Intel chip."
      paket=macos-arm64 ;;
    *) abbruch "Für dieses System ($SYSTEM, $rechner) gibt es keine fertige Datei." "There is no ready-made file for this system ($SYSTEM, $rechner)." ;;
  esac
  if [ -n "${NEUROGRAM_PAKET:-}" ]; then
    cp "$NEUROGRAM_PAKET" "$TEMP/ngr.tar.gz"
  else
    curl -fL --retry 3 --progress-bar -o "$TEMP/ngr.tar.gz" "$REPO/releases/latest/download/ngr-$paket.tar.gz" ||
      abbruch "Der Download von GitHub hat nicht geklappt. Gibt es eine Internetverbindung?" "The download from GitHub failed. Is there an internet connection?"
  fi
  tar xzf "$TEMP/ngr.tar.gz" -C "$TEMP" ngr
}

# The script stays on the machine as "neurogram-server".
skript_ablegen() {
  local hier="${BASH_SOURCE[0]:-}"
  if [ -n "$hier" ] && [ -f "$hier" ]; then cp "$hier" "$TEMP/skript"
  else curl -fsSL --retry 3 -o "$TEMP/skript" "$SKRIPT_URL"; fi
  mkdir -p /usr/local/bin
  # a new file instead of overwriting: bash may be reading the old one right now
  cp "$TEMP/skript" "$BEFEHL.neu" && chmod 755 "$BEFEHL.neu" && mv -f "$BEFEHL.neu" "$BEFEHL"
}

anhalten() {
  if [ "$ART" = docker ]; then docker rm -f "$CONTAINER" > /dev/null 2>&1 || true
  elif [ "$SYSTEM" = Darwin ]; then
    launchctl bootout "system/$DIENST" > /dev/null 2>&1 || true
    # bootout returns before the program has ended
    local i
    for i in 1 2 3 4 5 6 7 8 9 10; do launchctl print "system/$DIENST" > /dev/null 2>&1 || break; sleep 1; done
  else systemctl stop neurogram-server > /dev/null 2>&1 || true; fi
}

dienst_einrichten() {
  if [ "$ART" = docker ]; then
    docker run -d --name "$CONTAINER" --restart unless-stopped --user "$(id -u "$NUTZER"):$(id -g "$NUTZER")" \
      --env-file "$KONF" -e NEUROGRAM_PORT=47800 -p "$PORT:47800" -v "$DATEN:/daten" "$CONTAINER" ngr server > /dev/null
  elif [ "$SYSTEM" = Darwin ]; then
    cat > "$PLIST" << PLISTE
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>$DIENST</string>
  <key>UserName</key><string>$NUTZER</string>
  <key>ProgramArguments</key><array><string>$ZIEL/ngr</string><string>server</string></array>
  <key>EnvironmentVariables</key><dict>
    <key>NEUROGRAM_DATEN</key><string>$DATEN</string>
    <key>NEUROGRAM_NAME</key><string>$NAME</string>
    <key>NEUROGRAM_PORT</key><string>$PORT</string>
    <key>NEUROGRAM_MODELL</key><string>$MODELL</string>
  </dict>
  <key>WorkingDirectory</key><string>$DATEN</string>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
</dict></plist>
PLISTE
    chmod 644 "$PLIST"
    # the firewall of macOS cannot ask for a program without a window: allow it here
    local fw=/usr/libexec/ApplicationFirewall/socketfilterfw
    if [ -x "$fw" ]; then "$fw" --add "$ZIEL/ngr" > /dev/null 2>&1 || true; "$fw" --unblockapp "$ZIEL/ngr" > /dev/null 2>&1 || true; fi
    launchctl enable "system/$DIENST"
    launchctl bootstrap system "$PLIST"
  else
    cat > "$UNIT" << EINHEIT
[Unit]
Description=Neurogram server
After=network-online.target
Wants=network-online.target

[Service]
User=$NUTZER
EnvironmentFile=$KONF
ExecStart=$ZIEL/ngr server
Restart=on-failure
RestartSec=5
NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
ReadWritePaths=$DATEN

[Install]
WantedBy=multi-user.target
EINHEIT
    systemctl daemon-reload
    systemctl enable --quiet neurogram-server
    systemctl restart neurogram-server
  fi
}

# A running Linux firewall is opened for private networks only: the server speaks http.
NETZE="10.0.0.0/8 172.16.0.0/12 192.168.0.0/16 100.64.0.0/10"
firewall() { # auf | zu
  [ "$SYSTEM" = Linux ] || return 0
  local n
  if hat ufw && ufw status 2> /dev/null | grep -q '^Status: active'; then
    for n in $NETZE; do
      if [ "$1" = auf ]; then ufw allow from "$n" to any port "$PORT" proto tcp > /dev/null; else ufw delete allow from "$n" to any port "$PORT" proto tcp > /dev/null 2>&1; fi || true
    done
  elif hat firewall-cmd && firewall-cmd --state > /dev/null 2>&1; then
    local tun=--add-rich-rule; [ "$1" = auf ] || tun=--remove-rich-rule
    for n in $NETZE; do
      firewall-cmd --quiet --permanent "$tun=rule family=ipv4 source address=$n port port=$PORT protocol=tcp accept" || true
    done
    firewall-cmd --quiet --reload || true
  fi
}

warten() {
  local i=0
  while ! gesund; do
    i=$((i + 1))
    if [ "$i" = 5 ] && [ -n "$MODELL" ]; then sag "  Beim ersten Start wird das Suchmodell geladen. Das dauert ein paar Minuten." "  The first start downloads the search model. This takes a few minutes."; fi
    if [ "$i" -ge 450 ]; then
      tail -n 20 "$DATEN/protokoll.log" 2> /dev/null >&2 || true
      abbruch "Der Server antwortet nicht. Oben stehen die letzten Meldungen." "The server does not answer. Its last messages are above."
    fi
    sleep 2
  done
}

adresse_ip() {
  local ip=""
  if [ "$SYSTEM" = Darwin ]; then
    ip="$(ipconfig getifaddr "$(route -n get default 2> /dev/null | awk '/interface:/{print $2}')" 2> /dev/null || true)"
  elif hat ip; then
    ip="$(ip -4 route get 1.1.1.1 2> /dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p' | head -1 || true)"
  fi
  if [ -z "$ip" ]; then ip="$(hostname -I 2> /dev/null | awk '{print $1}' || true)"; fi
  printf '%s' "${ip:-127.0.0.1}"
}

zeigen() { # address and key, ready to be passed on
  printf '\n    %s  http://%s:%s\n    %s  %s\n\n' "$(s "Adresse:  " "Address:")" "$(adresse_ip)" "$PORT" "$(s "Schlüssel:" "Key:    ")" "$1"
  sag "In Neurogram unter Einstellungen → Server (je nach Version unter „Erweitert“) beides eintragen und auf „Verbindung prüfen“ klicken." "In Neurogram, open Settings → Server (in newer versions under \"Advanced\"), enter both and click \"Check connection\"."
  sag "Der Schlüssel wird nur jetzt gezeigt. Bitte gleich kopieren." "The key is shown only now. Please copy it right away."
}

installieren() {
  local neu=1 schluessel=""
  if eingerichtet; then neu=0; fi
  einstellungen_lesen
  TEMP="$(mktemp -d)"
  UNGEZEIGT=0
  # a key that was made but never shown is of no use to anyone: the next try makes a new one
  trap 'rm -rf "$TEMP"; if [ "$UNGEZEIGT" = 1 ]; then rm -f "$DATEN/zugang.json"; fi' EXIT
  if [ "$neu" = 1 ]; then
    sag "Neurogram-Server wird eingerichtet." "Setting up the Neurogram server."
    if curl -s --noproxy '*' --max-time 3 -o /dev/null "http://127.0.0.1:$PORT/"; then
      abbruch "Auf Port $PORT läuft schon etwas, vielleicht ein früher eingerichteter Neurogram-Server. Bitte zuerst beenden oder einen anderen Port nehmen: … | sudo NEUROGRAM_PORT=47900 bash" "Something already runs on port $PORT, maybe a Neurogram server set up earlier. Stop it first or use another port: … | sudo NEUROGRAM_PORT=47900 bash"
    fi
  else
    sag "Neurogram-Server wird aktualisiert. Wissen und Zugänge bleiben." "Updating the Neurogram server. Knowledge and access keys stay."
  fi
  art_waehlen

  schritt "Programm laden" "Downloading the program"
  paket_holen

  schritt "Einrichten" "Setting up"
  nutzer_anlegen
  mkdir -p "$ZIEL" "$DATEN"
  chown "$NUTZER" "$DATEN"
  chmod 700 "$DATEN"
  if [ "$ART" = docker ]; then
    printf 'FROM debian:trixie-slim\nRUN apt-get update && apt-get install -y --no-install-recommends ca-certificates libstdc++6 && rm -rf /var/lib/apt/lists/*\nCOPY ngr /usr/local/bin/ngr\nRUN chmod 755 /usr/local/bin/ngr\nENV NEUROGRAM_DATEN=/daten\n' > "$TEMP/Dockerfile"
    docker build -q -t "$CONTAINER" "$TEMP" > /dev/null
    anhalten
  else
    anhalten
    cp "$TEMP/ngr" "$ZIEL/ngr.neu" && chmod 755 "$ZIEL/ngr.neu" && mv -f "$ZIEL/ngr.neu" "$ZIEL/ngr"
    if hat restorecon; then restorecon -R "$ZIEL" || true; fi
  fi
  skript_ablegen
  # the first key is made here and not by the server, which would write it into the system's log
  if [ ! -s "$DATEN/zugang.json" ]; then
    schluessel="$(ngr zugang neu verwaltung verwalten | grep -o 'ng_[0-9a-f]\{64\}')"
    UNGEZEIGT=1
  fi
  konf_schreiben
  if [ "$neu" = 1 ]; then firewall auf; fi

  schritt "Server starten" "Starting the server"
  dienst_einrichten
  warten

  printf '\n----------------------------------------------------------------\n'
  if [ "$neu" = 1 ]; then
    sag "Fertig. Der Server läuft und startet mit dem Rechner von selbst." "Done. The server is running and starts with the machine by itself."
  else
    sag "Fertig. Der Server läuft mit der neuen Version." "Done. The server is running with the new version."
  fi
  if [ -n "$schluessel" ]; then
    zeigen "$schluessel"
    UNGEZEIGT=0
    printf '\n'
    sag "Dieser Schlüssel ist für dich. Für jedes weitere Gerät und jeden Kollegen einen eigenen anlegen:" "This key is for you. Create a separate one for every further device and every colleague:"
    printf '    sudo neurogram-server\n'
  fi
  case "$(adresse_ip)" in
    10.* | 127.* | 192.168.* | 172.1[6-9].* | 172.2[0-9].* | 172.3[01].* | 169.254.* | 100.6[4-9].* | 100.[7-9][0-9].* | 100.1[01][0-9].* | 100.12[0-7].*) ;;
    *)
      printf '\n'
      sag "Achtung: Dieser Rechner hängt direkt am Internet. Ohne https können andere mitlesen. Bitte erst https davorsetzen oder ein VPN nutzen: $REPO#https" \
        "Careful: this machine is directly on the internet. Without https others can read along. Put https in front of it or use a VPN first: $REPO#https" ;;
  esac
  if [ "$SYSTEM" = Darwin ]; then
    printf '\n'
    sag "Tipp: Ein Mac im Ruhezustand ist nicht erreichbar. In den Systemeinstellungen unter Energie den Ruhezustand ausschalten." "Tip: a sleeping Mac cannot be reached. Turn off sleep in System Settings → Energy."
  fi
}

# --- managing -------------------------------------------------------------------------------

zugang_neu() { # name [role]
  local aus rolle="${2:-schreiben}"
  case "$rolle" in read) rolle=lesen ;; write) rolle=schreiben ;; manage) rolle=verwalten ;; esac
  if ! aus="$(ngr zugang neu "$1" "$rolle" 2>&1)"; then printf '%s\n' "$aus" >&2; return 1; fi
  sag "Zugang für „$1“ angelegt. Diese Angaben weitergeben:" "Access for \"$1\" created. Pass this on:"
  zeigen "$(printf '%s' "$aus" | grep -o 'ng_[0-9a-f]\{64\}')"
}

stand() {
  if gesund; then sag "Der Server läuft: http://$(adresse_ip):$PORT" "The server is running: http://$(adresse_ip):$PORT"
  else
    sag "Der Server antwortet nicht. Letzte Meldungen:" "The server does not answer. Last messages:"
    tail -n 15 "$DATEN/protokoll.log" 2> /dev/null || true
    return 1
  fi
}

entfernen() {
  if [ "${1:-}" != --ja ]; then
    ja "$(s "Neurogram-Server von diesem Rechner entfernen? Das Wissen bleibt erhalten. [j/n]" "Remove the Neurogram server from this machine? The knowledge stays. [y/n]")" || return 0
  fi
  anhalten
  firewall zu
  if [ "$ART" = docker ]; then docker rmi "$CONTAINER" > /dev/null 2>&1 || true
  elif [ "$SYSTEM" = Darwin ]; then
    rm -f "$PLIST"
    /usr/libexec/ApplicationFirewall/socketfilterfw --remove "$ZIEL/ngr" > /dev/null 2>&1 || true
  else
    systemctl disable --quiet neurogram-server || true
    rm -f "$UNIT"
    systemctl daemon-reload
  fi
  rm -rf "$ZIEL"
  rm -f "$BEFEHL"
  sag "Entfernt. Wissen und Zugänge liegen weiter in $DATEN. Wer sie nicht mehr braucht, löscht diesen Ordner." "Removed. Knowledge and access keys are still in $DATEN. Delete that folder if you no longer need them."
}

aktualisieren() {
  # always with the newest script: it knows what the newest version needs
  local t
  t="$(mktemp)"
  curl -fsSL --retry 3 -o "$t" "$SKRIPT_URL" || abbruch "GitHub ist nicht erreichbar." "GitHub cannot be reached."
  bash "$t" installieren && rm -f "$t"
}

menue() {
  while :; do
    printf '\n%s\n\n' "$(s "Neurogram-Server „${NAME}“" "Neurogram server \"${NAME}\"")"
    sag "  1  Gerät oder Kollegen hinzufügen" "  1  Add a device or a colleague"
    sag "  2  Zugänge anzeigen" "  2  Show who has access"
    sag "  3  Zugang entfernen" "  3  Remove an access"
    sag "  4  Läuft der Server?" "  4  Is the server running?"
    sag "  5  Aktualisieren" "  5  Update"
    sag "  6  Server deinstallieren" "  6  Uninstall the server"
    sag "  0  Beenden" "  0  Quit"
    printf '\n'
    frage "$(s "Nummer:" "Number:")" || exit 0
    case "$ANTWORT" in
      1)
        frage "$(s "Name (zum Beispiel laptop oder anna):" "Name (for example laptop or anna):")" || exit 0
        local n="$ANTWORT"
        [ -n "$n" ] || continue
        if ja "$(s "Darf „${n}“ auch Wissen hinzufügen und ändern? [j/n]" "May \"${n}\" also add and change knowledge? [y/n]")"; then zugang_neu "$n" schreiben || true; else zugang_neu "$n" lesen || true; fi ;;
      2) ngr zugang liste ;;
      3) ngr zugang liste; frage "$(s "Welchen Namen entfernen?" "Which name should be removed?")" || exit 0; if [ -n "$ANTWORT" ]; then ngr zugang weg "$ANTWORT"; fi ;;
      4) stand || true ;;
      5) aktualisieren; exit 0 ;;
      6) entfernen; exit 0 ;;
      0 | '') exit 0 ;;
    esac
  done
}

haupt() {
  local wahl="${1:-}"
  if [ "$(id -u)" != 0 ]; then abbruch "Bitte mit sudo davor ausführen, zum Beispiel: sudo neurogram-server" "Please run it with sudo, for example: sudo neurogram-server"; fi
  case "$SYSTEM" in Linux | Darwin) ;; *) abbruch "Dieses Skript ist für Linux und macOS. Für Windows gibt es Neurogram-Server-Setup.exe: $REPO/releases/latest" "This script is for Linux and macOS. For Windows there is Neurogram-Server-Setup.exe: $REPO/releases/latest" ;; esac
  # called as "neurogram-server" it manages, called from the internet it installs
  if [ -z "$wahl" ]; then case "${BASH_SOURCE[0]:-}" in "$BEFEHL" | */neurogram-server) wahl=menue ;; *) wahl=installieren ;; esac; fi
  if [ "$wahl" = installieren ] || [ "$wahl" = install ]; then installieren; return; fi
  eingerichtet || abbruch "Auf diesem Rechner ist kein Neurogram-Server eingerichtet." "No Neurogram server is set up on this machine."
  einstellungen_lesen
  case "$wahl" in
    menue) menue ;;
    neu | add) [ -n "${2:-}" ] || abbruch "Bitte einen Namen angeben: neurogram-server neu anna" "Please give a name: neurogram-server add anna"; zugang_neu "$2" "${3:-}" ;;
    liste | list) ngr zugang liste ;;
    weg | remove) [ -n "${2:-}" ] || abbruch "Bitte einen Namen angeben." "Please give a name."; ngr zugang weg "$2" ;;
    stand | status) stand ;;
    aktualisieren | update) aktualisieren ;;
    entfernen | uninstall) entfernen "${2:-}" ;;
    *) sag "neurogram-server [neu <name> [lesen|schreiben|verwalten] | liste | weg <name> | stand | aktualisieren | entfernen]" "neurogram-server [add <name> [read|write|manage] | list | remove <name> | status | update | uninstall]" ;;
  esac
}

haupt "$@"; exit
