# Progress

- Done: design and two prototypes (`prototype/filter`, `prototype/hook`). Never tried on Windows, nor by a person.
- Next: milestone 1 of `docs/design.md`.
- To run Windows programs in the session: `rustup target add x86_64-pc-windows-gnu; apt-get update; apt-get install -y gcc-mingw-w64-x86-64 wine64 wine xvfb`,
  then as in `prototype/hook/try.sh`. Wine must get a clean environment (`env -i`), or it aborts with "free(): invalid pointer".
