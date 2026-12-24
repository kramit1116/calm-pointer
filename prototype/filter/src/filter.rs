//! Ways of calming a pointer. Positions in pixels, time in seconds, one call every tick.
use std::collections::VecDeque;

pub type P = [f64; 2];
pub fn sub(a: P, b: P) -> P { [a[0] - b[0], a[1] - b[1]] }
pub fn add(a: P, b: P) -> P { [a[0] + b[0], a[1] + b[1]] }
pub fn mul(a: P, k: f64) -> P { [a[0] * k, a[1] * k] }
pub fn len(a: P) -> f64 { a[0].hypot(a[1]) }

pub trait Filter {
    /// The hand is at `raw` now; where should the pointer be?
    fn step(&mut self, raw: P, dt: f64) -> P;
}

pub struct Nothing;
impl Filter for Nothing {
    fn step(&mut self, raw: P, _: f64) -> P { raw }
}

/// The mean of the last `span` seconds.
pub struct Mean { pub span: f64, seen: VecDeque<P> }
impl Mean {
    pub fn new(span: f64) -> Self { Self { span, seen: VecDeque::new() } }
    fn over(&self, n: usize, skip: usize) -> P {
        let have = self.seen.len();
        let mut s = [0.0; 2];
        for i in 0..n { s = add(s, self.seen[have.saturating_sub(1 + skip + i).min(have - 1)]); }
        mul(s, 1.0 / n as f64)
    }
}
impl Filter for Mean {
    fn step(&mut self, raw: P, dt: f64) -> P {
        let n = (self.span / dt).round().max(1.0) as usize;
        self.seen.push_back(raw);
        while self.seen.len() > 3 * n { self.seen.pop_front(); }
        self.over(n, 0)
    }
}

/// The 1€ filter (Casiez, Roussel, Vogel 2012): a low-pass that opens with speed.
pub struct OneEuro { pub min: f64, pub beta: f64, x: Option<P>, v: P, raw: P }
impl OneEuro { pub fn new(min: f64, beta: f64) -> Self { Self { min, beta, x: None, v: [0.0; 2], raw: [0.0; 2] } } }
impl Filter for OneEuro {
    fn step(&mut self, raw: P, dt: f64) -> P {
        let a = |hz: f64| { let r = 2.0 * std::f64::consts::PI * hz * dt; r / (r + 1.0) };
        let Some(x) = self.x else { self.x = Some(raw); self.raw = raw; return raw };
        self.v = add(self.v, mul(sub(mul(sub(raw, self.raw), 1.0 / dt), self.v), a(1.0)));
        self.raw = raw;
        let x = add(x, mul(sub(raw, x), a(self.min + self.beta * len(self.v))));
        self.x = Some(x);
        x
    }
}

/// Ours. The mean over exactly one beat of this person's tremor, in which the beat cancels itself. Far from rest it
/// lets the hand through, judged by travel from beat to beat, which tremor does not have. At rest, a short leash.
pub struct Calm { mean: Mean, pub open: f64, pub leash: f64, out: Option<P>, g: f64 }
impl Calm {
    /// `beat` in seconds; `open`: net speed (px/s) at which the hand is let through; `leash` in pixels.
    pub fn new(beat: f64, open: f64, leash: f64) -> Self { Self { mean: Mean::new(beat), open, leash, out: None, g: 0.0 } }
}
impl Filter for Calm {
    fn step(&mut self, raw: P, dt: f64) -> P {
        let m = self.mean.step(raw, dt);
        let n = (self.mean.span / dt).round().max(1.0) as usize;
        let speed = len(sub(m, self.mean.over(n, n))) / self.mean.span;
        let want = ((speed / self.open - 1.0) / 1.5).clamp(0.0, 1.0);
        // Opens in about 30 ms and closes in about 60, so that neither is seen as a jump.
        self.g += (want - self.g) * (dt / if want > self.g { 0.03 } else { 0.06 }).min(1.0);
        let aim = add(m, mul(sub(raw, m), self.g * 0.85));
        let old = self.out.unwrap_or(aim);
        let d = sub(aim, old);
        let far = len(d);
        // The leash: nothing moves until the aim has really left; then it is drawn along.
        let leash = self.leash * (1.0 - self.g);
        let new = if far <= leash { old } else { add(old, mul(d, (far - leash) / far)) };
        self.out = Some(new);
        new
    }
}
