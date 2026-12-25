//! The state machine that joins movement, the hold of a click, and the buttons.

use crate::clicks::{Button, Clicks};
use crate::motion::Motion;
use crate::{Bounds, Point, Settings, TICK_MS, Tuning, add, length, sub};

/// What the mouse did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The hand moved by this many pixels from where the pointer is now.
    Move {
        dx: i32,
        dy: i32,
    },
    Press(Button),
    Release(Button),
    /// Time has passed. Needed only while [`Calm::needs_tick`] says so.
    Tick,
}

/// What to do about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Let the event happen as it is (for a tick: do nothing).
    Pass,
    /// Stop the event.
    Swallow,
    /// Stop the event and put the pointer here.
    Place(i32, i32),
}

/// A mouse that has sent nothing for this long is resting; the timer may move the pointer.
const SILENCE_MS: u64 = 24;

/// A press holds the pointer where it stands.
#[derive(Clone, Copy)]
struct Hold {
    at: [i32; 2],
    /// Where the hand was, on average, when the button went down.
    centre: Point,
    /// Set once every button is up again.
    until: Option<u64>,
}

#[derive(Clone)]
pub struct Calm {
    settings: Settings,
    tuning: Tuning,
    bounds: Bounds,
    on: bool,
    /// Where the hand would have the pointer.
    hand: Point,
    /// Where the pointer is.
    placed: [i32; 2],
    motion: Motion,
    clicks: Clicks,
    hold: Option<Hold>,
    /// Time of the last tick.
    clock: u64,
    /// Ticks since the hand last moved.
    quiet: u32,
    /// Time of the last movement.
    moved: u64,
}

fn point(p: [i32; 2]) -> Point {
    [f64::from(p[0]), f64::from(p[1])]
}

fn pixel(p: Point) -> [i32; 2] {
    [p[0].round() as i32, p[1].round() as i32]
}

impl Calm {
    pub fn new(settings: Settings, pointer: (i32, i32), now: u64) -> Self {
        let at = [pointer.0, pointer.1];
        Self {
            settings,
            tuning: settings.tuning(),
            bounds: Bounds::EVERYWHERE,
            on: true,
            hand: point(at),
            placed: at,
            motion: Motion::new(point(at)),
            clicks: Clicks::default(),
            hold: None,
            clock: now,
            quiet: u32::MAX,
            moved: 0,
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings
    }

    pub fn set_settings(&mut self, settings: Settings) {
        self.settings = settings;
        self.tuning = settings.tuning();
    }

    pub fn set_bounds(&mut self, bounds: Bounds) {
        self.bounds = bounds;
    }

    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Switches calming on or off. Buttons hidden before stay hidden until released.
    pub fn set_on(&mut self, on: bool, pointer: (i32, i32), now: u64) {
        self.on = on;
        self.reset(pointer, now);
    }

    /// Something else has put the pointer elsewhere: begin again from there.
    pub fn reset(&mut self, pointer: (i32, i32), now: u64) {
        self.placed = [pointer.0, pointer.1];
        self.hand = point(self.placed);
        self.motion = Motion::new(self.hand);
        self.hold = None;
        self.clock = now;
        self.quiet = u32::MAX;
    }

    /// The system put the pointer somewhere else than asked (a gap between two screens): go on from there, keeping
    /// what is known of the hand.
    pub fn corrected(&mut self, pointer: (i32, i32)) {
        let by = sub(point([pointer.0, pointer.1]), point(self.placed));
        self.motion.shift(by);
        self.hand = add(self.hand, by);
        self.placed = [pointer.0, pointer.1];
        if let Some(hold) = &mut self.hold {
            hold.at = self.placed;
            hold.centre = add(hold.centre, by);
        }
    }

    /// Where we believe the pointer to be.
    pub fn pointer(&self) -> (i32, i32) {
        (self.placed[0], self.placed[1])
    }

    /// Where the hand alone would have the pointer now: what the calm takes the shaking out of.
    pub fn hand(&self) -> (i32, i32) {
        let p = pixel(self.hand);
        (p[0], p[1])
    }

    /// Whether a click is holding the pointer where it is.
    pub fn is_holding(&self) -> bool {
        self.hold.is_some()
    }

    /// Whether something is still on its way. False while the mouse lies still: no timer is needed then.
    pub fn needs_tick(&self) -> bool {
        let settling = self.quiet < 2 * self.tuning.beat as u32 + 40;
        self.on && (settling || self.hold.is_some_and(|h| h.until.is_some()))
    }

    pub fn event(&mut self, input: Input, now: u64) -> Verdict {
        match input {
            Input::Move { dx, dy } => {
                if !self.on {
                    return Verdict::Pass;
                }
                let wanted = [f64::from(self.placed[0]) + f64::from(dx), f64::from(self.placed[1]) + f64::from(dy)];
                // The step the hand made, added to our idea of the hand.
                let hand = add(self.hand, sub(wanted, point(self.placed)));
                self.advance(now, self.bounds.clamp(hand));
                self.quiet = 0;
                self.moved = now;
                if self.settings.level == 0 && self.hold.is_none() {
                    // Only the clicks are cared for: the mouse moves as it always does.
                    self.hand = self.bounds.clamp(wanted);
                    self.placed = pixel(self.hand);
                    return Verdict::Pass;
                }
                self.show();
                Verdict::Place(self.placed[0], self.placed[1])
            }
            Input::Tick => {
                if !self.on {
                    return Verdict::Pass;
                }
                let before = self.placed;
                self.advance(now, self.hand);
                // While the mouse is sending, only its own events move the pointer. A step is measured from where the
                // pointer is, so a move of ours between the mouse's event and our hearing of it would be lost.
                if self.settings.level == 0 || now.saturating_sub(self.moved) < SILENCE_MS {
                    return Verdict::Pass;
                }
                self.show();
                if self.placed == before { Verdict::Pass } else { Verdict::Place(self.placed[0], self.placed[1]) }
            }
            Input::Press(button) => {
                if self.on {
                    self.expire(now);
                }
                let bounce = if self.on { self.settings.bounce_ms } else { 0 };
                if !self.clicks.press(button, now, bounce) {
                    return Verdict::Swallow;
                }
                if self.on {
                    match &mut self.hold {
                        Some(hold) => hold.until = None,
                        None => {
                            self.hold =
                                Some(Hold { at: self.placed, centre: self.motion.centre(&self.tuning), until: None });
                        }
                    }
                }
                Verdict::Pass
            }
            Input::Release(button) => {
                if !self.clicks.release(button, now) {
                    return Verdict::Swallow;
                }
                if !self.clicks.any_down()
                    && let Some(hold) = &mut self.hold
                {
                    hold.until = Some(now + self.settings.hold_ms);
                }
                Verdict::Pass
            }
        }
    }

    /// Runs the ticks up to `now`. The hand stood where it was until the newest of them.
    fn advance(&mut self, now: u64, hand: Point) {
        if now.saturating_sub(self.clock) > 1000 {
            // A long rest: a second of standing still is all that matters of it.
            self.clock = now - 1000;
        }
        while self.clock + TICK_MS <= now {
            self.clock += TICK_MS;
            let newest = self.clock + TICK_MS > now;
            self.motion.step(if newest { hand } else { self.hand }, &self.tuning);
            self.quiet = self.quiet.saturating_add(1);
            self.follow_hold();
        }
        self.hand = hand;
        self.expire(now);
    }

    /// The hold ends when the hand has travelled further than shaking can.
    fn follow_hold(&mut self) {
        if let Some(hold) = self.hold
            && length(sub(self.motion.centre(&self.tuning), hold.centre)) > self.tuning.breakaway
        {
            self.let_go(hold.at);
        }
    }

    fn expire(&mut self, now: u64) {
        if let Some(hold) = self.hold
            && hold.until.is_some_and(|until| now >= until)
        {
            self.let_go(hold.at);
        }
    }

    /// Goes on from where the pointer stood. It never jumps to catch up.
    fn let_go(&mut self, at: [i32; 2]) {
        self.hold = None;
        if self.settings.level == 0 {
            self.hand = point(at);
            self.motion = Motion::new(self.hand);
            return;
        }
        let by = sub(point(at), self.motion.out);
        self.motion.shift(by);
        self.hand = add(self.hand, by);
    }

    fn show(&mut self) {
        self.placed = match self.hold {
            Some(hold) => hold.at,
            None => pixel(self.bounds.clamp(self.motion.out)),
        };
    }
}
