#!/bin/sh
# Builds the program and runs the checks under Wine on a virtual screen. Needs: the Rust target
# x86_64-pc-windows-gnu, and the packages gcc-mingw-w64-x86-64 wine64 wine xvfb.
# Wine is not Windows: the Windows runner in CI is what counts.
set -e
cd "$(dirname "$0")/../.."
cargo build --release --target x86_64-pc-windows-gnu -p calm-pointer --features test-hooks -p drive
out=$PWD/target/x86_64-pc-windows-gnu/release
export WINEPREFIX="${TMPDIR:-/tmp}/calm-wine"
# Wine 9 from Ubuntu aborts ("free(): invalid pointer") with a large environment, so it gets a clean one.
xvfb-run -a -s "-screen 0 1024x768x24" sh -c '
  run() { env -i HOME="$HOME" PATH=/usr/bin:/bin DISPLAY="$DISPLAY" XAUTHORITY="$XAUTHORITY" WINEDEBUG=-all WINEPREFIX="$WINEPREFIX" /usr/lib/wine/wine64 "$@"; }
  run wineboot -i >/dev/null 2>&1
  run explorer /desktop=calm,1024x768 >/dev/null 2>&1 &
  sleep 4
  run "$1/drive.exe" "$1/calm-pointer.exe" --out "${TMPDIR:-/tmp}/calm-wine-report.txt" 2>"${TMPDIR:-/tmp}/calm-wine-errors.txt"
  status=$?
  env -i HOME="$HOME" WINEPREFIX="$WINEPREFIX" /usr/lib/wine/wineserver -k
  exit $status
' sh "$out"
