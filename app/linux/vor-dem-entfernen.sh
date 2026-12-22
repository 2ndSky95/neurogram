#!/bin/sh
# Runs before the package is removed (deb: prerm, rpm: %preun). An update only replaces files and
# must change nothing: deb then says "upgrade", rpm says 1 (one version stays).
# For everybody on this computer who uses Neurogram: ends what runs, takes the entries out of the
# AI tools, autostart and models. Notes are never touched, and the learned knowledge stays.
case "$1" in
  remove | 0) ;;
  *) exit 0 ;;
esac

getent passwd | while IFS=: read -r name _ uid _ _ heim _; do
  { [ "$uid" -ge 1000 ] || [ "$uid" -eq 0 ]; } 2>/dev/null || continue
  [ -d "$heim/.local/share/Neurogram" ] || continue
  # in a clean environment, so that nothing of root's points at the wrong folders
  (cd / && timeout 60 runuser -u "$name" -- env -i HOME="$heim" USER="$name" PATH=/usr/bin:/bin /usr/bin/ngr aufraeumen) </dev/null || true
done

# whatever went wrong above: the package can always be removed
exit 0
