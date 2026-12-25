# Progress

- Done: milestone 1; milestone 2 confirmed on real Windows (run 51549554081, `results/windows.txt`); milestones 3 and 4 work under Wine.
- Run 51694533808 (2026-12-25, `e53d63a`): every check green, PASS Narrator among them; results in `results/windows.txt`. Its
  fourteen pictures (`SHOT` lines in the job log, English and Hindi) were looked at: nothing cut or overlapping. Next: review.
- Not yet checked: high contrast, the tray menu, the window on a small screen at large scaling (arithmetic only).
- Never tried by a person.
- To run Windows programs in the session: `rustup target add x86_64-pc-windows-gnu; apt-get update; apt-get install -y gcc-mingw-w64-x86-64 wine64 wine xvfb`,
  then `crates/drive/wine.sh`. Wine must get a clean environment (`env -i`), or it aborts with "free(): invalid pointer". For screenshots: `CALM_SHOTS=Z:/dir`
  with the `test-hooks` build (also `CALM_SCALE`, `CALM_LANG=hi`); Wine needs a font stand-in for Nirmala UI.
- CI artifacts cannot be downloaded from a session, logs can: `gh api repos/kramit1116/calm-pointer/actions/jobs/<id>/logs`.
- Known: Wine's processor times are wrong, so only Windows judges the costs.
- To check on Windows: whether raw input still arrives while an administrator's window has the focus (then the "hook taken away" warning would be a false alarm).
