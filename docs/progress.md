# Progress

- Done: milestone 1; milestone 2 confirmed on real Windows (run 51549554081, `results/windows.txt`); milestones 3 and 4 work under Wine.
- Run 51694533808 (2026-12-25, `e53d63a`): every check green, PASS Narrator among them; results in `results/windows.txt`. Its
  fourteen pictures (`SHOT` lines in the job log, English and Hindi) were looked at: nothing cut or overlapping. Next: review.
- Review fixes (2026-12-25): findings 1-11 fixed, with tests in `calm`, `sim` and `drive` (all pass under Wine). 12 (edge of the screen) tried
  and declined: see design.md "As built". **Not yet run on real Windows**: this project's two CI pushes of 2026-12-25 were used before the fixes.
  Push `claude/build:claude/ci` on 2026-12-26 or later, put the log's lines into `results/windows.txt`, and look at the screen pictures. Finding 11
  (no false "mouse taken away" warning over an administrator's window) cannot be shown by `drive`: it has no elevated window.
- Polish (2026-12-25): all nine Experience items and the three notes under Recheck 1 done; wine.sh passes with new checks for the key
  lesson, the key buttons and the double click. **Still not run on real Windows.** Push `claude/build:claude/ci` on 26 December UTC
  or later, update `results/windows.txt` and README's sentence about which screens ran there, replace `docs/screens.png` with the
  Windows pictures (`try` and `main` SHOTs), and look at every SHOT: `learn` is new.
- Not yet checked: high contrast, the tray menu, the drawing of the threads over two seconds, the close-up's feel on real Windows, the window on a small screen at large scaling (arithmetic only).
- Run 51876803684 (2026-12-26, `b408ee2`): every check green on real Windows, `learn` screen among the 16 pictures, all looked at;
  nothing cut or overlapping. `results/windows.txt`, `docs/screens.png` and the README now come from it. Next: final.
- Never tried by a person.
- To run Windows programs in the session: `rustup target add x86_64-pc-windows-gnu; apt-get update; apt-get install -y gcc-mingw-w64-x86-64 wine64 wine xvfb`,
  then `crates/drive/wine.sh`. Wine must get a clean environment (`env -i`), or it aborts with "free(): invalid pointer". For screenshots: `CALM_SHOTS=Z:/dir`
  with the `test-hooks` build (also `CALM_SCALE`, `CALM_LANG=hi`); Wine needs a font stand-in for Nirmala UI.
- CI artifacts cannot be downloaded from a session, logs can: `gh api repos/kramit1116/calm-pointer/actions/jobs/<id>/logs`.
- Known: Wine's processor times are wrong, so only Windows judges the costs.
- Raw input over an administrator's window: whether it arrives is still unknown; the warning is now not counted there either way.
- Under Wine, moving the pointer from outside with xdotool makes the calmed pointer wander (moves queued in X arrive from the old
  place after ours). `drive`, which sends from inside, holds it within 0 px. Real Windows calls the hook before moving, so it has no such queue.
