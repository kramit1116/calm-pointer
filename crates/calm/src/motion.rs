//! The calming of movement, one tick at a time.
//!
//! The mean of the hand over exactly one beat of its shaking is nearly free of that beat and of its harmonics. Shaking
//! has no travel from one beat to the next and a hand on its way does, so travel is what lets the hand through. At
//! rest a short leash takes what is left, and the pointer stands still.

use crate::{Point, TICK_MS, Tuning, add, length, scale, sub};

const SIZE: usize = 128;

/// The last positions of the hand, without allocation.
#[derive(Clone)]
struct Trail {
    at: [Point; SIZE],
    head: usize,
}

impl Trail {
    fn push(&mut self, p: Point) {
        self.head = (self.head + 1) % SIZE;
        self.at[self.head] = p;
    }

    fn back(&self, ago: usize) -> Point {
        self.at[(self.head + SIZE - ago.min(SIZE - 1)) % SIZE]
    }

    /// Where the hand was `ago` ticks ago, which need not be whole.
    fn at_ago(&self, ago: f64) -> Point {
        let whole = ago as usize;
        let (a, b) = (self.back(whole), self.back(whole + 1));
        add(a, scale(sub(b, a), ago - whole as f64))
    }

    /// The mean over `span` ticks, which need not be whole, ending `skip` ticks ago.
    fn mean(&self, span: f64, skip: f64) -> Point {
        let span = span.clamp(1.0, (SIZE / 2 - 2) as f64);
        let whole = span as usize;
        let skip = skip.round() as usize;
        let mut sum = [0.0; 2];
        for i in 0..whole {
            sum = add(sum, self.back(skip + i));
        }
        sum = add(sum, scale(self.back(skip + whole), span - whole as f64));
        scale(sum, 1.0 / span)
    }
}

#[derive(Clone)]
pub(crate) struct Motion {
    trail: Trail,
    /// How far the hand is let through, 0 to 1.
    open: f64,
    /// Where the filter puts the pointer.
    pub out: Point,
}

impl Motion {
    pub fn new(at: Point) -> Self {
        Self { trail: Trail { at: [at; SIZE], head: 0 }, open: 0.0, out: at }
    }

    /// The shaking as it was `beats` ago, against a mean centred on that moment, so that travel leaves no trace.
    fn shaking(&self, t: &Tuning, beats: f64) -> Point {
        let ago = t.beat * beats;
        sub(self.trail.at_ago(ago), self.trail.mean(t.beat, ago - t.beat * 0.5))
    }

    pub fn step(&mut self, hand: Point, t: &Tuning) {
        self.trail.push(hand);
        let dt = TICK_MS as f64 / 1000.0;
        let travel = length(sub(self.trail.mean(t.beat, 0.0), self.trail.mean(t.beat, t.beat)));
        let speed = travel / (t.beat * dt);
        let want = ((speed / t.open - 1.0) / 1.5).clamp(0.0, 1.0);
        // Opens in about 30 ms and closes in about 60, so that neither is seen as a jump.
        let pace = if want > self.open { 0.03 } else { 0.06 };
        self.open += (want - self.open) * (dt / pace).min(1.0);

        let mean = self.trail.mean(t.window, 0.0);
        // Where the hand is without its shaking: what the shaking did one and two beats ago is taken off. This follows
        // the hand with little delay while it travels, without handing the shaking through.
        let still_hand = sub(hand, scale(add(self.shaking(t, 1.0), self.shaking(t, 2.0)), 0.5));
        let aim = add(mean, scale(sub(still_hand, mean), self.open * 0.8));
        let away = sub(aim, self.out);
        let far = length(away);
        let leash = t.leash * (1.0 - self.open);
        if far > leash {
            self.out = add(self.out, scale(away, (far - leash) / far));
        }
    }

    /// Where the hand has been on average over the last beat: what "moving on" is judged by.
    pub fn centre(&self, t: &Tuning) -> Point {
        self.trail.mean(t.beat, 0.0)
    }

    /// Moves everything remembered by `by`: the pointer goes on from another place without jumping there.
    pub fn shift(&mut self, by: Point) {
        for p in &mut self.trail.at {
            *p = add(*p, by);
        }
        self.out = add(self.out, by);
    }
}
