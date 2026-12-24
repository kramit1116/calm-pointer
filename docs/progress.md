# Progress

- Done: milestone 1 (`crates/calm`, `crates/sim`, numbers in `results/calm.txt`). Milestone 2 (`crates/app`, `crates/drive`): passes under Wine (`results/wine.txt`).
- Next: the Windows run of milestone 2 (push to `claude/ci`, at most twice a day; save its `windows.txt` in `results/`). Then milestone 3: the dot, the threads, main window, tray, two languages.
- Never tried on real Windows yet, nor by a person.
- To run Windows programs in the session: `rustup target add x86_64-pc-windows-gnu; apt-get update; apt-get install -y gcc-mingw-w64-x86-64 wine64 wine xvfb`,
  then `crates/drive/wine.sh`. Wine must get a clean environment (`env -i`), or it aborts with "free(): invalid pointer".
- Known: Wine's processor times are wrong, so only Windows judges the costs. Linux shows 0 processor time at rest.
- To check on Windows: whether raw input still arrives while an administrator's window has the focus (then the "hook taken away" warning would be a false alarm).
