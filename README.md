# Calm Pointer · शांत पॉइंटर

A small free Windows program for people whose hands shake: with essential tremor, Parkinson's or cerebral palsy, closing a window can take a minute.
Calm Pointer sits between the mouse and the pointer. You move to a button, and the pointer **stops** on it, while your hand goes on shaking.

![A model: a shaking hand draws a grey tangle round a small button, and the pointer's smooth path ends still inside it](docs/moment.svg)

*The moment it is for, from a model of a hand (`cargo run -p sim -- picture > docs/moment.svg`).*

![Two screens: "Now try", with a close-up where the hand's grey rings go round a still blue dot, and the main window](docs/screens.png)

*The program itself, run under Wine on Linux with made-up shaking.*

It does not treat anything. **No person with tremor has tried it yet.**

## What it does

- Takes the shaking out of movement as you move, with little delay, and holds the pointer still when you rest.
- Holds the pointer while you click, so a press does not slip off the button and both halves of a double click land on one spot.
- Ignores a second click that comes too soon to be meant. How soon that is follows from your shaking's beat. If you double-click,
  say so on "Now try" and do it three times: your own double click then gets through. The main window has a button to forget it.
- Is set up by doing: follow a dot for 20 seconds and it measures your shaking. Then try three buttons, watching a close-up of your
  hand and the pointer, and if you like, try them once without the calm. After that there is one slider, with a large button at each end.
- One key (Pause, Scroll Lock or an F key, as you choose) switches it off and on; you press it twice at the end of setup, so your
  hand knows it. If the program stops for any reason, the mouse is an ordinary mouse at once.
- No driver, no administrator, no installer, no account, no network. Under 1 MB. English and Hindi.

## Get it and run it

There is no published download yet. To build it on Windows with [Rust](https://rustup.rs) 1.97 or newer:

```
cargo run --release -p calm-pointer
```

The file is then `target\release\calm-pointer.exe`; it can be copied anywhere. It is not signed, so Windows may warn that the publisher is unknown when a
downloaded copy is first started ("More info", then "Run anyway").

Settings are kept in `%APPDATA%\calm-pointer\settings.txt`, a small text file: your beat, the size of the shaking, and your choices. The path of your hand
is never written down. To remove the program: untick "Start with Windows", close it, delete the file and the folder.

## Limits

- **Shaking with no steady beat can only be calmed in part**, and slow shaking least. In the model, at rest, it takes off about two thirds of
  uneven shaking between 2 and 8 times a second when it is large (20 px), under half when it is smaller (8 px), and only about a quarter of
  shaking slower than 3 times a second ([`results/calm.txt`](results/calm.txt), last table).
- Against the very edge of the screen a large shake keeps the pointer a little way off it (about 16 px for a 20 px shake), as it does without
  the program.
- **Over windows run as administrator** (Task Manager, some installers) Windows does not show the mouse to other programs: the pointer shakes as before
  there. The same on the sign-in screen.
- A game that hides or boxes in the pointer is left alone. Touch and pen are left alone.
- Small buttons are **not always quicker** with the calm on. In the model, a hand that hardly shakes is up to half a second slower with it. What it gains is
  stillness and fewer wrong clicks. For that hand, move the slider down or switch it off.
- Tried on Windows only by a program on GitHub's test machine, and by no person.

## How well it works, in a model

All of this is from a model of a shaking hand steered by an eye, written for this project (`crates/sim`). The beats are the published ranges for tremor
([table](https://translationalneurodegeneration.biomedcentral.com/articles/10.1186/s40035-017-0086-4/tables/1)); **the sizes in pixels are our own guess**, as
we found none published. `cargo run --release -p sim` makes [`results/calm.txt`](results/calm.txt).

Pointer at rest while the hand goes on shaking, 5 times a second, 20 pixels to each side:

| Way | shaking left | time the pointer is fully still | late in a long sweep | time to press a 20 px button (middle try) |
|---|---|---|---|---|
| nothing | 100% | 0% | 7 ms | 22 s; 111 of 300 tries never succeed |
| moving average, 100 ms | 59% | 0% | 47 ms | 3.4 s |
| 1€ filter, clicks held | 24% | 0% | 40 ms | 2.1 s |
| **Calm Pointer** | **2%** | **98%** | **32 ms** | **2.3 s** |

With no tremor at all the same button takes 1.8 s without the program and 1.9 s with it.

On GitHub's Windows machine ([`results/windows.txt`](results/windows.txt)): a hand swinging 16 px left the pointer within 0 px; no processor time while the
mouse rested; less than 1% of one core while moving; the hook took under 0.2 ms in all 60,429 calls; killed with a button held, the next movement was
whole and the button came up. Windows' accessibility service was told a name for each of the main window's
controls (nobody has yet listened to it with Narrator). That run was made before the newest screens ("Now try" close-up, the key
lesson, the double-click question); those have been run under Wine only.

## How it works

The average of the hand's position over exactly one beat of its own shaking is nearly free of that beat: the swing to one side cancels the swing to the
other. That is why the program measures *your* beat. Travel is told from shaking by comparing one beat with the one before: shaking goes nowhere. While you
travel, what your shaking did one and two beats ago is taken off your hand's position, so the pointer keeps up without being thrown past the target. At rest,
a very short leash takes what is left.

Windows tells the program where the pointer is about to go (a low-level mouse hook). The program stops that movement and places the pointer itself.

```
crates/calm    the filter, the click rules, the measuring. No Windows code, no unsafe, no dependencies.
crates/sim     the hand and the eye; writes results/calm.txt
crates/app     the Windows program
crates/drive   checks the running program with real input, as a mouse would send it
```

## Checking it

```
cargo test                      # the calm, the clicks and the model's bar; runs on any system
crates/drive/wine.sh            # the Windows program under Wine on Linux
python3 scripts/check_exe.py target/release/calm-pointer.exe    # no network library, no administrator, under 1 MB
```

CI does the same on a Windows runner, where it counts.

What only a person can judge is in [`docs/for-people.md`](docs/for-people.md). The thinking is in [`docs/design.md`](docs/design.md). MIT licence.
