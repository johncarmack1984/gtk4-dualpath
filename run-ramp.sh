#!/bin/bash
# run-ramp.sh NAME BIN [ARGS...] — start BIN under Xvfb+dbus, drive a grow/shrink
# window-size ramp via xdotool (30 px steps, two cycles), report verdict.
set -uxo pipefail
NAME="$1"; shift
export DISPLAY=:99
export RUST_BACKTRACE=1
mkdir -p /work/dualpath-shots
pgrep -x Xvfb >/dev/null || { Xvfb :99 -screen 0 1280x800x24 >/dev/null 2>&1 & sleep 2; }
dbus-run-session -- bash -c "
  set -x
  $* > /work/dualpath-shots/${NAME}-app.log 2>&1 &
  APP=\$!
  sleep 8
  WID=\$(xdotool search --pid \$APP 2>/dev/null | tail -1)
  [ -z \"\$WID\" ] && WID=\$(xdotool search --onlyvisible --name . 2>/dev/null | tail -1)
  echo \"RAMP: app=\$APP wid=\$WID\"
  xwininfo -id \$WID | grep -E 'Width|Height' || true
  SL=\${RAMP_SLEEP:-0.05}
  for cycle in 1 2 3; do
    for s in \$(seq 500 17 920); do
      kill -0 \$APP 2>/dev/null || break 2
      xdotool windowsize \$WID \$s \$s || true
      sleep \$SL
    done
    for s in \$(seq 920 -17 500); do
      kill -0 \$APP 2>/dev/null || break 2
      xdotool windowsize \$WID \$s \$s || true
      sleep \$SL
    done
    for j in \$(seq 1 40); do
      kill -0 \$APP 2>/dev/null || break 2
      xdotool windowsize \$WID 700 700 || true
      xdotool windowsize \$WID 708 708 || true
    done
    echo \"RAMP: cycle \$cycle done\"
  done
  sleep 2
  if kill -0 \$APP 2>/dev/null; then
    echo 'VERDICT: SURVIVED full ramp'
    kill \$APP 2>/dev/null; sleep 1; kill -9 \$APP 2>/dev/null || true
  else
    wait \$APP; EC=\$?
    echo \"VERDICT: DIED during ramp exit=\$EC\"
  fi
"
echo "=== tail of app log ==="
tail -5 /work/dualpath-shots/${NAME}-app.log
grep -c 'panicked' /work/dualpath-shots/${NAME}-app.log || true
exit 0
