#!/bin/sh
# Under Wine with a virtual screen: the hook takes a movement and gives half; killed, the mouse is whole again.
exe=$(dirname "$0")/target/x86_64-pc-windows-gnu/release/hook-probe.exe
# Wine 9 from Ubuntu aborts ("free(): invalid pointer") with this session's environment, so it gets a clean one.
run() { env -i HOME="$HOME" PATH=/usr/bin:/bin DISPLAY="$DISPLAY" XAUTHORITY="$XAUTHORITY" WINEDEBUG=-all WINEPREFIX=/tmp/calm-wine /usr/lib/wine/wine64 "$@"; }
run wineboot -i >/dev/null 2>&1
log=$(mktemp)
run explorer /desktop=calm,1024x768 >/dev/null 2>&1 &
sleep 4
run "$exe" hook >"$log" 2>&1 &
sleep 2
echo "start $(run "$exe" pos)"
run "$exe" send 100 60; echo "hooked, sent 100,60: $(run "$exe" pos)"
run "$exe" send 100 60; echo "again:               $(run "$exe" pos)"
pkill -9 -f 'hook-probe.exe hook'
sleep 1
run "$exe" send 100 60; echo "killed, sent 100,60: $(run "$exe" pos)"
cat "$log"; rm "$log"
pkill -f "desktop=calm" ; env -i HOME="$HOME" WINEPREFIX=/tmp/calm-wine /usr/lib/wine/wineserver -k
