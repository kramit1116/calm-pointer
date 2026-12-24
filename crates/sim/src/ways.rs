//! The ways of calming that are compared. Each takes what the mouse counts and says where the pointer is.

use crate::DT;
use calm::{Button, Calm, Input, Point, Settings, Verdict};
use std::collections::VecDeque;

pub trait Way {
    /// The mouse has counted up to `raw` (whole pixels from where it began). Returns where the pointer now is.
    fn step(&mut self, raw: [i32; 2], now: u64) -> [i32; 2];
    fn press(&mut self, now: u64);
    fn release(&mut self, now: u64);
    fn pointer(&self) -> [i32; 2];
}

/// Ours, driven exactly as the program drives it: relative movements, presses and releases.
pub struct Ours {
    calm: Calm,
    counted: [i32; 2],
}

impl Ours {
    pub fn new(settings: Settings) -> Self {
        Self { calm: Calm::new(settings, (0, 0), 0), counted: [0, 0] }
    }
}

impl Way for Ours {
    fn step(&mut self, raw: [i32; 2], now: u64) -> [i32; 2] {
        let (dx, dy) = (raw[0] - self.counted[0], raw[1] - self.counted[1]);
        self.counted = raw;
        // A mouse that has not moved says nothing; the timer does.
        let input = if dx == 0 && dy == 0 { Input::Tick } else { Input::Move { dx, dy } };
        let verdict = self.calm.event(input, now);
        debug_assert!(!matches!(verdict, Verdict::Swallow));
        self.pointer()
    }
    fn press(&mut self, now: u64) {
        self.calm.event(Input::Press(Button::Left), now);
    }
    fn release(&mut self, now: u64) {
        self.calm.event(Input::Release(Button::Left), now);
    }
    fn pointer(&self) -> [i32; 2] {
        let p = self.calm.pointer();
        [p.0, p.1]
    }
}

/// Another filter, with or without the pointer kept in place while the button is down.
pub struct Other {
    filter: Box<dyn Filter + Send>,
    hold: bool,
    held: bool,
    pointer: [i32; 2],
}

impl Other {
    pub fn new(filter: impl Filter + Send + 'static, hold: bool) -> Self {
        Self { filter: Box::new(filter), hold, held: false, pointer: [0, 0] }
    }
}

impl Way for Other {
    fn step(&mut self, raw: [i32; 2], _: u64) -> [i32; 2] {
        let p = self.filter.step([raw[0].into(), raw[1].into()]);
        if !self.held {
            self.pointer = [p[0].round() as i32, p[1].round() as i32];
        }
        self.pointer
    }
    fn press(&mut self, _: u64) {
        self.held = self.hold;
    }
    fn release(&mut self, _: u64) {
        self.held = false;
    }
    fn pointer(&self) -> [i32; 2] {
        self.pointer
    }
}

pub trait Filter {
    fn step(&mut self, raw: Point) -> Point;
}

pub struct Nothing;

impl Filter for Nothing {
    fn step(&mut self, raw: Point) -> Point {
        raw
    }
}

/// A plain moving average.
pub struct Mean {
    ticks: usize,
    seen: VecDeque<Point>,
}

impl Mean {
    pub fn new(seconds: f64) -> Self {
        Self { ticks: (seconds / DT).round().max(1.0) as usize, seen: VecDeque::new() }
    }
}

impl Filter for Mean {
    fn step(&mut self, raw: Point) -> Point {
        self.seen.push_back(raw);
        if self.seen.len() > self.ticks {
            self.seen.pop_front();
        }
        let n = self.seen.len() as f64;
        self.seen.iter().fold([0.0; 2], |s, p| [s[0] + p[0] / n, s[1] + p[1] / n])
    }
}

/// The 1€ filter (Casiez, Roussel, Vogel 2012): a low-pass that opens with speed.
pub struct OneEuro {
    min: f64,
    beta: f64,
    out: Option<Point>,
    speed: Point,
    last: Point,
}

impl OneEuro {
    pub fn new(min: f64, beta: f64) -> Self {
        Self { min, beta, out: None, speed: [0.0; 2], last: [0.0; 2] }
    }
}

impl Filter for OneEuro {
    fn step(&mut self, raw: Point) -> Point {
        let alpha = |hz: f64| {
            let r = std::f64::consts::TAU * hz * DT;
            r / (r + 1.0)
        };
        let Some(out) = self.out else {
            self.out = Some(raw);
            self.last = raw;
            return raw;
        };
        for ((speed, now), before) in self.speed.iter_mut().zip(raw).zip(self.last) {
            *speed += ((now - before) / DT - *speed) * alpha(1.0);
        }
        self.last = raw;
        let k = alpha(self.min + self.beta * self.speed[0].hypot(self.speed[1]));
        let out = [out[0] + (raw[0] - out[0]) * k, out[1] + (raw[1] - out[1]) * k];
        self.out = Some(out);
        out
    }
}
