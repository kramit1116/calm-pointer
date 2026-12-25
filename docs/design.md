# Design: Calm Pointer

Hindi name **शांत पॉइंटर**.

## Who it is for

**A retired schoolteacher of 68 in Gaya, with essential tremor.** The bank, the pension and the grandchildren are all behind small buttons. The little cross in the corner takes a minute, and when somebody is standing behind the chair it takes two. The hand is not weak and the mind is not slow. The pointer will not stay where it is put.

It must be set up without help, because asking for help is the thing this person is tired of. And everybody else who uses the computer must be able to switch it off with one key.

## The moment

The pointer arrives on the button, **and stops**. Not "shakes less": stops, while the hand goes on shaking. The finger presses, nothing slips, and you notice you had been holding your breath.

So the thing we measure first is not how much shaking is removed. It is **how much of the time the pointer does not move at all**.

## What the prototype showed

`prototype/filter` is a filter library with no Windows in it, and a model of a shaking hand steered by an eye that sees 0.2 s late (`cargo run --release`, 4 seconds; output in `results/prototype.txt`). It is a model that I wrote. No person has tried anything.

Tremor in the model: a main beat that wanders by about 6%, a weaker second harmonic, a size that swells and fades. Frequencies are published: 4 to 6 Hz in Parkinson's and 4 to 8 Hz in essential tremor
([table in a review](https://translationalneurodegeneration.biomedcentral.com/articles/10.1186/s40035-017-0086-4/tables/1)); one small comparison is said to have found a mean near 10.6 Hz in essential tremor
(from the summary of a search, which did not say which paper: find it before citing it, or drop the figure and keep the frequency as a hard case). **I found no published size of tremor in pixels.** The sizes 3, 8 and 20 px are ours, and the README must say so.

Pointer at rest, hand still shaking:

| Way | 5 Hz, 8 px: shaking left | fully still | 5 Hz, 20 px: shaking left | fully still | late in a sweep |
|---|---|---|---|---|---|
| nothing | 100% | 0% | 100% | 0% | 0 ms |
| plain mean of 100 ms | 59% | 0% | 60% | 0% | 48 ms |
| [1€ filter](https://cristal.univ-lille.fr/~casiez/1euro), one setting | 19% | 0% | 24% | 0% | 40 ms |
| mean over one beat | 7% | 46% | 7% | 1% | 96 ms |
| **ours** | **3%** | **99%** | **3%** | **97%** | **32 to 44 ms** |
| ours, beat measured 15% wrong | 3% | 97% | 3% | 79% | 40 to 56 ms |

"Fully still": the pixel did not change for at least half a second.

**Time to press a button, and here honesty matters.** With a large tremor (5 Hz, 20 px) and a 20 px button the model needs 20 s without help (98 of 300 tries never succeed in 30 s) and 2.3 s with ours. With a small or middling tremor, or a large button, ours is **no faster than nothing**, and on small buttons sometimes 0.3 s slower,
because the pointer is a little late. A plain mean is as quick there, and at every size the 1€ filter with the pointer held at the press is about as fast as ours (it misses more often). The gain is stillness and fewer wrong clicks, not speed. The model does not know fear, fatigue or embarrassment. The README must show the rows where we do not win.

- **The beat cancels itself.** The mean over exactly one beat of a tremor is nearly zero, and its harmonics go too. That is why we measure *your* beat and why a guess of 100 ms does so much worse.
- **Net travel opens the gate.** The 1€ filter opens with speed, but tremor *is* speed. We compare one beat with the beat before: tremor has no travel from beat to beat, a hand on its way does. So a long sweep goes nearly straight through, and the calm closes in at the end.
- **The leash makes it stop.** The last 3% is taken by a short slack (1 + 0.15 × size): nothing moves until the aim has really left.
- **A long mean is worse than nothing**: 400 ms makes the model overshoot and miss 45%. More calm is not better; the slider must end before that.
- **The beat can be measured by following a dot.** In 20 s: 5.25 Hz for 5, 7.7 for 7, 11.85 for 10.6 (the worst of 20 each). Good enough, as the last row of the table shows; the bias upwards should be understood and removed.

`prototype/hook` is a real low-level mouse hook, built here and run under Wine (`xvfb-run -a -s "-screen 0 1024x768x24" ./try.sh`). It took a movement, put the pointer half as far, and swallowed the event. After `kill -9` the next movement arrived whole. **Wine is not Windows**: CI must show the same there.

- The hook is told where the pointer *would* go. It has not gone yet, so `wanted − where it is` is the hand's step, after Windows' own speed and acceleration. Swallow it, add it to our idea of the hand, place the pointer with `SetCursorPos`.
- `SetCursorPos` did not call the hook again under Wine. Check on Windows; keep a guard.

Others have shown part of this with people. *Steady Clicks* (Trewin, Keates, Moffatt 2006, [Napier](https://napier-repository.worktribe.com/output/1497281/developing-steady-clicks-a-method-of-cursor-assistance-for-people-with-motor-impairments), read as an abstract) froze the pointer during clicks for eleven people with motor impairments:
fewer attempts, and nine of eleven preferred it; dragging could feel harder. Cancelling tremor by its own rhythm goes back at least to [Riviere and others, 1996](https://www.ri.cmu.edu/publications/modeling-and-canceling-tremor-in-human-machine-interfaces).

**Since then** (milestone 1): the prototype became `crates/calm` and `crates/sim`; its filter and `results/prototype.txt` are in the history. Two things changed. The prototype let the raw hand through during a sweep, so at the landing the pointer went past and sprang back (up to 9 px past and 22 px back in the model). Now what the shaking did one and two beats ago is taken off the hand first, which leaves little of it to spring back. And the dot's measurement now refuses a "beat" that is only the slow mistakes of following: a steady hand is given one about 3 times in 100. Current numbers: `results/calm.txt`. At 4 Hz, and for hands that hardly shake, small buttons are still up to 0.5 s slower with the calm than without.

## How it behaves

**Moving.** As above. When the hand stops sending, the pointer must still arrive: a timer finishes the movement, then stops. No timer runs while the mouse lies still.

**Clicking.** At a press the pointer is held where it stands. It stays held through the release and for the time of a double click after it, so both clicks land on one spot. It is let go when the *calmed* hand has travelled further than a tremor could (a drag, or simply moving on), and goes on from where it stood: **it never jumps to catch up**.
A second press of the same button sooner than a person can mean it is ignored together with its release. The time is 80 ms, or a little over
half a beat where setup found one (a finger that beats with the hand presses again after half a beat), at most 180 ms, and never longer than a double click the
person showed on the "Now try" screen. The hold after a click lasts Windows' own double-click time and a little more.

**Never a stuck button.** Whatever we swallow, we swallow in pairs. Switching off in the middle of a press lets the release through. We never invent a press or a release.

**We stand aside** for movements made by programs (the injected flag), touch and pen, a hidden or confined pointer (games), and whenever something else has moved the pointer: we begin again from there. The idea of the hand is kept inside the screens, so that nothing winds up at an edge.

**On and off: one key.** Pause, or any single key the person presses when setup asks "Which key?" (many laptops have no Pause). It is a registered hotkey, not a keyboard hook: we never see what anyone types, and we can say so. If another program owns the key, say it at once and ask for another. On is two soft rising notes, off is two falling, made in code; they can be silenced.

**If anything goes wrong the mouse is an ordinary mouse.** A panic ends the process, and Windows drops the hook with it. The hook thread does arithmetic and nothing else: no files, no locks that wait, no allocation after start. Windows may silently remove a hook that is too slow
([documentation](https://learn.microsoft.com/windows/win32/winmsg/lowlevelmouseproc)); then the mouse is ordinary, but the person believes the calm is on. So we listen to raw input as well: movement without our hook being called for a second means put it back, and if that fails twice, say so.

## Setting up: a dot and a thread

One window, large type, one thing at a time. Enter goes on, Esc goes back, nothing is timed except the dot.

1. **"Let us see how your hand moves."** A round dot, slow, in a wide lying-down eight. "Follow it as well as you can. You cannot do this wrong." 20 seconds; if the hand stops for long, it waits.
2. The path of the hand is drawn as a **thread**: thin and grey as it was, and over it, in indigo, the same path calmed. No number, no score, no word like "severe". Numbers are under "Details" for those who want them.
3. **"Now try."** Three buttons of ordinary size, the last one a small cross in a corner, with the calm on. Beside them one slider, *less calm / more calm*, already standing where we suggest. Move it and try again.
4. **"Which key turns it on and off?"** Then done.

If the hand hardly strays from the dot: "Your pointer is quite steady. We can still hold it still while you click." and only that is switched on. If it
strays but with no steady beat, it is **not** called steady: "Your hand moves in its own way", a usual beat of 5 a second, the measured size, and the slider at 8. Setup can be skipped: then 5 Hz and the middle of the slider, which the table suggests is safe.

Whoever cannot follow the dot, or cannot see it, uses the slider alone: it is an ordinary control with a name and a spoken value ("calm 6 of 10").

**The slider** moves leash, gate and beat length together along one tested line, 0 to 10. 0 is only the hold while clicking. 10 must still pass the simulation without being slower than nothing at large tremor.

**The main window**: on or off, in words and as a big button; the slider; "Follow the dot again"; "Ignore accidental second clicks"; "Start with Windows"; language. That is all. Starting the program again opens this window, because **the icon in the tray is just the kind of small target this person cannot hit**. The tray is an extra.

**As built.** The main window also has "Sounds for on and off" and "Close the program" (the tray is too small a target to be the only way out). On a screen too small for the window, it is drawn smaller. The slider has a large "less calm" and "more calm" button at its ends, because Windows draws its knob small. Only Pause, Scroll Lock and
the F keys can be the on/off key. Tried and not kept: letting our idea of the hand go past the screen's edge by the size of the shaking. The pointer then
rests 3 px from the edge instead of 16 (20 px shake), but coming away from a corner takes up to 30 px more of the hand: it winds up. Milestone 5, the pull towards buttons, was not built: it was the first thing to cut, and nothing has yet shown that the rest wants it.

**After the review.** "Now try" shows the hand's way and the pointer's in a close-up, four times larger, round the newest place of the
pointer. Behind the buttons themselves, as the review asked, the shake at rest would be hidden under the button that the pointer stands
on. All three pressed brings one line, and a button to try once without the calm. A double click is learnt only after "I double-click",
from the middle one of three tries, kept apart from the measurement (`double_ms`), and can be forgotten from the main window. Setup ends
by pressing the key twice, with "Start with Windows" beside it. The key screen has three large keys for keyboards without Pause. The
threads are drawn one after the other unless Windows animations are off.

## Look and sound

Paper `#f6f2ea`, ink `#1d2433`, one indigo `#2b3f8c` for the calmed thread, the dot, the slider and focus, grey `#6c6f78` for the shaken thread. The picture of the whole thing, icon included, is **a tangled line that becomes a straight one**. No hands, no medical blue cross, no brain.
Windows' own controls at 14 pt and above (Segoe UI, Nirmala UI for Hindi), because Narrator, the keyboard and high contrast then work as people expect; only the dot and the threads are drawn by us, and each has a text beside it that says the same. In high contrast the system's colours win. With animations switched off in Windows the threads appear at once.

Words never say patient, disorder, suffer, normal hand, or correct. "Your hand" and "the pointer".

## How it is built

```
crates/calm      the filter, the click rules, the measuring, the slider's line. No Windows, no unsafe, no dependency.
crates/sim       the hand and the eye; writes results/ (not shipped)
crates/app       Windows only: hook, timer, hotkey, window, tray, settings. windows-sys, native controls, panic = "abort"
```

- `calm` is one state machine: `event(Move | Down | Up | Tick, time) -> Place(x, y) | Pass | Swallow`. The app only translates, so that everything that can be wrong is tested here, including the pairs of presses and releases.
- It works on time, not on events: mice send 125 to 1000 a second, and none when still. Resample to 8 ms inside.
- Settings: a small readable text file in `%APPDATA%\calm-pointer`. The measurement stays there too: beat, size, date. The path of the hand is never written down. No network code at all; a test reads the import table of the `.exe` and fails on `ws2_32`, `wininet` or `winhttp`.
- One `.exe`, no installer, no administrator. "Start with Windows" is a value under the user's own Run key, removed when unticked.

## Limits to say aloud

- **Windows run as administrator** (Task Manager, some installers) do not show their mouse to a program that is not. There the pointer shakes as before. A signed program with special rights could help ([Microsoft](https://learn.microsoft.com/windows/win32/winauto/uiauto-securityoverview)); we have no certificate. The sign-in screen is the same.
- Windows will warn about an unknown publisher at the first start. The README shows what it looks like, and how to build the program oneself.
- It does not treat anything. It is not for touch screens or touch pads with gestures (a touch pad's pointer does go through it).

## Choices not taken

- **A driver**: signing, risk, and a crash takes the mouse with it. **Python or a web shell**: too heavy for something that is always there.
- **WFLC, a Kalman filter, a neural network**: they predict the tremor and subtract it, with less delay when they are right. With one beat, a gate and a leash we already reach 3% and stillness, and a person can understand why. Try WFLC in `crates/sim` once, as a rival row in the table; change only if it is still as often.
- **Ignoring clicks made while moving fast** (in Steady Clicks): a click that silently does nothing is frightening. Leave it out.
- **A strength number, profiles, per-program rules**: every choice is one more small thing to hit.
- **The pull towards buttons**: last milestone, off by default, and the first thing to cut. It needs UI Automation, which can be slow in other people's programs, and a pull that is wrong takes the pointer away from someone who has just got it back.

## Risks

| Risk | What we do |
|---|---|
| The model is not a hand; tremor often changes when one moves, aims, or is watched | say it in the README; `for-people.md` asks one person with tremor to try three minutes; the slider beats the measurement |
| The pointer feels as if it were on a rubber band | lateness under 60 ms in a sweep at every slider position; look at recorded paths, not only at sums |
| Slow, fine work (drawing, selecting text) fights the leash | a test with a slow steady movement of 30 px/s: the pointer follows by at most leash + 1 px and does not stutter in steps; one key switches it all off |
| The hook delays the mouse of the whole computer | time in the hook measured in CI: 99 of 100 under 0.2 ms |
| Someone switches it on and cannot get out | the key; Esc in setup; closing the window leaves the state as the button says; ending the process always works |

## Milestones

1. **The calm.** `crates/calm` and `crates/sim`: moving, holding, second clicks, the slider's line, measuring from dot-following. *Check:* at 4, 5, 6, 8 and 10.6 Hz and 3, 8, 20 px, slider at the suggestion: still at least 90% of the time at rest, at most 10% of the shaking left, at most 60 ms late;
   the time table against nothing, a plain mean and 1€ in `results/`, losing rows included; no button left down after 100,000 random events with switching on and off among them; the pointer never jumps more than 2 px when a hold ends.
2. **On a real mouse.** Hook, timer, hotkey, standing aside, putting the hook back; settings file. *Check:* under Wine in the session, and on the Windows runner: movements sent by a helper come out calmed (the helper's events are "injected", so the test build needs a flag that lets them in; the shipped build must not have it); a click arrives as a click;
   killed with a button down and in mid-movement, the next movement is whole; 10 minutes of events with the hook alive at the end; processor time while still is 0.0%, while moving under 1% of one core; time in the hook.
3. **Setting up.** The dot, the threads, "now try", the key; main window; tray; both languages. *Check:* pictures of every screen at 100%, 150% and 200% scaling, in Hindi and English and in high contrast; the whole setup by keyboard alone; UI Automation on the runner lists every control with a name; nothing we can press is smaller than 48 px.
4. **Finished.** Start with Windows, sounds, icon, size (aim under 1 MB), import-table test, artifact from CI, "Done means" in RULES.md, `prototype/` removed.
5. **The pull**, only if 1 to 4 are finished and good. *Check:* in the model it makes no hand slower at any size of target, and never moves a pointer that is being held or is on its way past.

`docs/for-people.md` should ask, of someone with tremor first: did it stop when you wanted it to? Did it ever feel stuck, or late? Did you forget it was there? Did following the dot feel like a test? Did any word make you feel ill? And of anyone with Windows: does Narrator read the setup sensibly? Does the mouse feel ordinary the moment you press the key?
