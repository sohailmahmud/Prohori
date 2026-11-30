#!/usr/bin/env bash
# Measure the release Linux build: time to window, memory, idle CPU, network.
# Uses a fresh fake HOME (never your real data) and a private X display.
# Requires: Xvfb, xwininfo (x11-utils), strace. Build first:
#   (cd apps/desktop && flutter build linux --release)
set -euo pipefail
cd "$(dirname "$0")/.."
APP="$PWD/apps/desktop/build/linux/x64/release/bundle/prohori"
[[ -x "$APP" ]] || { echo "build the release bundle first"; exit 1; }
DISP=:94
Xvfb $DISP -screen 0 1400x900x24 >/dev/null 2>&1 & XVFB=$!
trap 'kill $XVFB 2>/dev/null || true' EXIT
sleep 1

launch() { # $1: fake home. Sets PID and ELAPSED (seconds to window). No subshell.
  local t0 t1
  t0=$(date +%s.%N)
  env -i DISPLAY=$DISP HOME="$1" PATH=/usr/bin:/bin "$APP" >/dev/null 2>&1 &
  PID=$!
  until DISPLAY=$DISP xwininfo -root -tree 2>/dev/null | grep -q '"Prohori"'; do sleep 0.02; done
  local tw
  tw=$(date +%s.%N)
  # First frame: the top-left corner (navigation rail and shield logo) stops
  # being a blank, uniform area.
  until python3 -c "import sys; sys.exit(0 if float(sys.argv[1]) > 0.01 else 1)" \
      "$(DISPLAY=$DISP import -window root -crop 80x80+0+0 -format '%[fx:standard_deviation]' info: 2>/dev/null || echo 0)"; do
    sleep 0.02
  done
  t1=$(date +%s.%N)
  WINDOW=$(python3 -c "print(f'{$tw - $t0:.2f}')")
  ELAPSED=$(python3 -c "print(f'{$t1 - $t0:.2f}')")
}

echo "== Cold launch: time to window and to first rendered frame (3 launches, fresh fake home each)"
for i in 1 2 3; do
  H=$(mktemp -d -t prohori-fake-home.XXXXXX)
  launch "$H"
  echo "  launch $i: window $WINDOW s, first frame $ELAPSED s"
  kill $PID; wait $PID 2>/dev/null || true; rm -rf "$H"
done

echo "== Memory and idle CPU (60 s idle, includes one scheduler tick)"
echo "  note: without a GPU, Mesa software rendering dominates memory (see docs/testing/PERFORMANCE.md)"
H=$(mktemp -d -t prohori-fake-home.XXXXXX)
launch "$H"
sleep 10
grep -E 'VmRSS|VmHWM' /proc/$PID/status | sed 's/^/  /'
TICKS=$(getconf CLK_TCK)
cpu() { awk '{print $14+$15}' /proc/$PID/stat; }
c0=$(cpu); sleep 60; c1=$(cpu)
python3 -c "print(f'  idle CPU: {($c1-$c0)/$TICKS:.2f} s over 60 s ({($c1-$c0)/$TICKS/60*100:.2f}% of one core)')"
grep VmRSS /proc/$PID/status | sed 's/VmRSS/  VmRSS after idle/'
kill $PID; wait $PID 2>/dev/null || true; rm -rf "$H"

echo "== Network (strace: every socket/connect, 75 s incl. a scheduler tick)"
H=$(mktemp -d -t prohori-fake-home.XXXXXX)
LOG=$(mktemp)
env -i DISPLAY=$DISP HOME="$H" PATH=/usr/bin:/bin strace -f -qq -e trace=socket,connect -o "$LOG" "$APP" >/dev/null 2>&1 &
SPID=$!
sleep 75
# Stop the traced app itself (stopping strace would only detach it).
pkill -TERM -P "$SPID" -x prohori 2>/dev/null || pkill -TERM -x prohori || true
wait $SPID 2>/dev/null || true
echo "  socket families opened: $(grep -oE 'socket\(AF_[A-Z0-9]+' "$LOG" | sort | uniq -c | tr '\n' ' ')"
if grep -qE 'AF_INET6?' "$LOG"; then
  echo "  NETWORK SOCKETS FOUND:"; grep -E 'AF_INET6?' "$LOG" | head
  rm -rf "$H" "$LOG"; exit 1
fi
echo "  no AF_INET/AF_INET6 sockets: zero network."
rm -rf "$H" "$LOG"
