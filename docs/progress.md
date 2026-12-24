# Progress

- Done: milestone 1. Milestones 2 and 3 work under Wine (`results/wine.txt`): hook, timer, setup by keyboard alone, all screens in English and Hindi.
- Next: read the second Windows run (first run of 2026-12-24: released build ignores sent input on real Windows; the test build was not found by the driver,
  since fixed). Then milestone 4.
- Not yet checked: high contrast (no way to switch it on in the checks so far), the tray menu, the slider thumb on real Windows.
- Never tried by a person.
- To run Windows programs in the session: `rustup target add x86_64-pc-windows-gnu; apt-get update; apt-get install -y gcc-mingw-w64-x86-64 wine64 wine xvfb`,
  then `crates/drive/wine.sh`. Wine must get a clean environment (`env -i`), or it aborts with "free(): invalid pointer". For screenshots: `CALM_SHOTS=Z:/dir`
  with the `test-hooks` build (also `CALM_SCALE`, `CALM_LANG=hi`); Wine needs a font stand-in for Nirmala UI.
- CI artifacts cannot be downloaded from a session, logs can: `gh api repos/kramit1116/calm-pointer/actions/jobs/<id>/logs`.
- Known: Wine's processor times are wrong, so only Windows judges the costs. Linux shows 0 processor time at rest.
- To check on Windows: whether raw input still arrives while an administrator's window has the focus (then the "hook taken away" warning would be a false alarm).
