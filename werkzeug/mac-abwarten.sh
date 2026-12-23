#!/usr/bin/env bash
# Starts the Mac build (.github/workflows/mac.yml) for a version or commit and waits for it.
# GitHub gives a part up when no Mac was free for 15 minutes. Then nothing is known about the code,
# so that part is started again. Fails only when a part ran and failed. Runs in GitHub Actions and
# needs GH_TOKEN (actions: write, checks: read).
#   bash werkzeug/mac-abwarten.sh v1.2.3
set -uo pipefail

STAND="$1"
KENNUNG="$GITHUB_RUN_ID-$GITHUB_RUN_ATTEMPT"
PAUSE="${PAUSE:-90}"
ENDE=$((SECONDS + ${HOECHSTENS:-19800})) # a part of GitHub Actions may take 6 hours at most
export GH_REPO="$GITHUB_REPOSITORY"
api="repos/$GITHUB_REPOSITORY/actions"

# started by the program and not by a person: GitHub writes its mails to whoever started a run
gh api -X POST "$api/workflows/mac.yml/dispatches" -f ref="$GITHUB_REF_NAME" \
  -f "inputs[stand]=$STAND" -f "inputs[kennung]=$KENNUNG" || { echo "::error::Der Mac-Lauf ließ sich nicht starten."; exit 1; }

lauf=""
for _ in $(seq 1 20); do
  sleep "$((PAUSE / 9))"
  lauf="$(gh api "$api/workflows/mac.yml/runs?event=workflow_dispatch&per_page=50" \
    --jq "[.workflow_runs[] | select(.display_title | contains(\"($KENNUNG)\")) | .id][0] // empty")" || lauf=""
  [ -n "$lauf" ] && break
done
[ -n "$lauf" ] || { echo "::error::Der Mac-Lauf ist nicht aufzufinden."; exit 1; }
echo "Mac-Lauf: $GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$lauf"

# main moved on: the newer run checks its own state, a version is always finished
ueberholt() {
  [ "$GITHUB_REF" = refs/heads/main ] && [[ "$STAND" != v* ]] && [ "$GITHUB_WORKFLOW" = Bau ] || return 1
  local neuester
  neuester="$(gh api "$api/workflows/bau.yml/runs?branch=main&event=push&per_page=1" --jq '.workflow_runs[0].id')" || return 1
  [[ "$neuester" =~ ^[0-9]+$ ]] && [ "$neuester" -gt "$GITHUB_RUN_ID" ]
}

aufhoeren() {
  gh api -X POST "$api/runs/$lauf/cancel" > /dev/null
  echo "::warning::$1"
  exit 0
}

versuch=1
while :; do
  sleep "$PAUSE"
  # GitHub has not answered for a long time: stop before the machine is taken away
  [ "$SECONDS" -lt "$((ENDE + 5 * PAUSE))" ] || aufhoeren "Keine Antwort von GitHub: $STAND ist auf dem Mac NICHT geprüft."
  # an answer that did not come is asked for again in the next round
  read -r stand ergebnis jetzt <<< "$(gh api "$api/runs/$lauf" --jq '"\(.status) \(.conclusion) \(.run_attempt)"')"
  [[ "${jetzt:-}" =~ ^[0-9]+$ ]] && [ "$jetzt" -ge "$versuch" ] || continue

  if [ "$stand" != completed ]; then
    laeuft="$(gh api "$api/runs/$lauf/jobs?per_page=100" --jq 'any(.jobs[]; .status == "in_progress")')" || continue
    if [ "$laeuft" = false ]; then
      ueberholt && aufhoeren "Auf main gibt es einen neueren Stand, der Mac prüft den."
      [ "$SECONDS" -lt "$ENDE" ] || aufhoeren "Kein freier Mac-Rechner bei GitHub: $STAND ist auf dem Mac NICHT geprüft."
    fi
    continue
  fi

  case "$ergebnis" in
    success) echo "Auf dem Mac ist alles in Ordnung."; exit 0 ;;
    cancelled) echo "::warning::Der Mac-Lauf wurde abgebrochen: $STAND ist auf dem Mac NICHT geprüft."; exit 0 ;;
  esac

  offen="$(gh api "$api/runs/$lauf/jobs?per_page=100" \
    --jq '.jobs[] | select(.conclusion != "success" and .conclusion != "skipped") | .id')" || continue
  [ -n "$offen" ] || { echo "::error::Der Mac-Lauf ist fehlgeschlagen."; exit 1; }
  for teil in $offen; do
    ohne="$(gh api "repos/$GITHUB_REPOSITORY/check-runs/$teil/annotations" \
      --jq 'any(.[]; .message | contains("was not acquired by Runner"))')" || continue 2
    if [ "$ohne" != true ]; then
      echo "::error::Auf dem Mac ist etwas fehlgeschlagen: $GITHUB_SERVER_URL/$GITHUB_REPOSITORY/actions/runs/$lauf"
      exit 1
    fi
  done
  ueberholt && aufhoeren "Auf main gibt es einen neueren Stand, der Mac prüft den."
  [ "$SECONDS" -lt "$ENDE" ] || aufhoeren "Kein freier Mac-Rechner bei GitHub: $STAND ist auf dem Mac NICHT geprüft."
  if gh api -X POST "$api/runs/$lauf/rerun-failed-jobs" > /dev/null; then
    versuch=$((jetzt + 1))
    echo "$(date -u +%H:%M) UTC: kein Mac-Rechner frei, Versuch $versuch"
  fi
done
