//! A hand that shakes and an eye that corrects it. A model, not a person.
use crate::filter::*;
use std::f64::consts::TAU;

pub const DT: f64 = 0.008; // an ordinary 125 Hz mouse

pub struct Rng(u64);
impl Rng {
    pub fn new(s: u64) -> Self { let mut r = Rng(s.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03); for _ in 0..4 { r.f(); } r }
    pub fn f(&mut self) -> f64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn n(&mut self) -> f64 { (-2.0 * (1.0 - self.f()).ln()).sqrt() * (TAU * self.f()).cos() }
}

/// Tremor as a displacement: one main beat that wanders a little, a weaker second harmonic, a slowly changing size.
pub struct Tremor { hz: f64, amp: f64, phase: f64, drift: f64, swell: f64, tilt: f64, lag: f64 }
impl Tremor {
    pub fn new(hz: f64, amp: f64, r: &mut Rng) -> Self { Self { hz, amp, phase: r.f() * TAU, drift: 0.0, swell: 0.0, tilt: r.f() * TAU, lag: 0.4 + r.f() } }
    pub fn step(&mut self, r: &mut Rng) -> P {
        // Both wander over about a second: the beat by some 6%, the size by some 30%.
        self.drift += -self.drift * DT + 0.06 * (2.0 * DT).sqrt() * r.n();
        self.swell += -self.swell * DT + 0.3 * (2.0 * DT).sqrt() * r.n();
        self.phase += TAU * self.hz * (1.0 + self.drift) * DT;
        let a = self.amp * (1.0 + self.swell).clamp(0.2, 2.0);
        let w = |p: f64| a * (p.sin() + 0.25 * (2.0 * p + 1.0).sin());
        let (u, v) = (w(self.phase), 0.45 * w(self.phase + self.lag));
        let (s, c) = self.tilt.sin_cos();
        [u * c - v * s, u * s + v * c]
    }
}

fn jerk(t: f64) -> f64 { let t = t.clamp(0.0, 1.0); t * t * t * (10.0 - 15.0 * t + 6.0 * t * t) }

pub struct Hit { pub seconds: f64, pub misses: u32, pub hit: bool }

/// One target: see (0.2 s late), move in one sweep, look, correct, and press when it seems to be on the target.
/// `hold` keeps the pointer where it was at the press.
pub fn reach(f: &mut dyn Filter, hz: f64, amp: f64, far: f64, width: f64, hold: bool, seed: u64) -> Hit {
    let r = &mut Rng::new(seed);
    let mut shake = Tremor::new(hz, amp, r);
    let a = r.f() * TAU;
    let goal = [far * a.cos(), far * a.sin()];
    let mut hand = [0.0f64; 2];
    // Settle first, so that no way starts with an empty memory.
    for _ in 0..100 { f.step(round(shake.step(r)), DT); }
    let mut seen: Vec<P> = vec![[0.0; 2]; 26];
    let (mut from, mut to, mut begun, mut lasts) = (hand, hand, 0.0, 0.0);
    let mut look_until = 0.0;
    let mut waited = 0.0;
    let mut misses = 0;
    let mut press: Option<(f64, P)> = None;
    let mut t = 0.0;
    let inside = |p: P| (p[0] - goal[0]).abs() <= width / 2.0 && (p[1] - goal[1]).abs() <= width / 2.0;
    while t < 30.0 {
        t += DT;
        hand = add(from, mul(sub(to, from), if lasts > 0.0 { jerk((t - begun) / lasts) } else { 1.0 }));
        // Pressing pushes the mouse a little.
        let slip = press.map_or(0.0, |(at, _)| 3.0 * jerk((t - at) / 0.1));
        let raw = add(add(hand, shake.step(r)), [0.0, slip]);
        let mut p = f.step(round(raw), DT);
        if let Some((at, held)) = press {
            if hold { p = held; }
            if t - at > 0.12 {
                // Both ends of the click must be on the target.
                if inside(held) && inside(p) { return Hit { seconds: t, misses, hit: true }; }
                misses += 1;
                press = None;
                waited = 0.0;
                look_until = t + 0.3;
            }
        }
        seen.push(p);
        if press.is_some() || t < begun + lasts || t < look_until { continue; }
        // What the eye knows: the last 0.15 s, as they were 0.2 s ago.
        let now = seen.len() - 25;
        let view = &seen[now.saturating_sub(19)..now];
        let middle = mul(view.iter().fold([0.0; 2], |s, &q| add(s, q)), 1.0 / view.len() as f64);
        let e = sub(goal, middle);
        waited += DT;
        if view.iter().all(|&q| inside(q)) || (inside(middle) && waited > 0.6) {
            press = Some((t, p));
        } else if len(e) > width * 0.3 {
            from = hand;
            to = add(hand, [e[0] * (1.0 + 0.07 * r.n()) + 0.7 * r.n(), e[1] * (1.0 + 0.07 * r.n()) + 0.7 * r.n()]);
            begun = t;
            lasts = 0.18 + 0.11 * (len(e) / width + 1.0).log2();
            // Look again when what the hand did has been seen.
            look_until = begun + lasts + 0.3;
            waited = 0.0;
        }
    }
    Hit { seconds: 30.0, misses, hit: false }
}
/// A mouse counts whole steps.
fn round(p: P) -> P { [p[0].round(), p[1].round()] }

/// How much shaking is left while the hand rests (0 to 1), and how late the pointer is in a 500 px sweep (s).
pub fn still_and_late(make: &dyn Fn() -> Box<dyn Filter>, hz: f64, amp: f64, seed: u64) -> (f64, f64) {
    let r = &mut Rng::new(seed);
    let mut shake = Tremor::new(hz, amp, r);
    let mut f = make();
    let (mut a, mut b) = (vec![], vec![]);
    for i in 0..1400 { let raw = round(shake.step(r)); let p = f.step(raw, DT); if i > 150 { a.push(raw); b.push(p); } }
    let spread = |v: &[P]| { let m = mul(v.iter().fold([0.0; 2], |s, &q| add(s, q)), 1.0 / v.len() as f64); (v.iter().map(|&q| len(sub(q, m)).powi(2)).sum::<f64>() / v.len() as f64).sqrt() };
    let left = spread(&b) / spread(&a);
    let mut f = make();
    let mut shake = Tremor::new(hz, amp, r);
    for _ in 0..150 { f.step(round(shake.step(r)), DT); }
    let path = |t: f64| 500.0 * jerk(t / 0.7);
    let out: Vec<f64> = (0..200).map(|i| f.step(round(add(shake.step(r), [path(i as f64 * DT), 0.0])), DT)[0]).collect();
    let miss = |late: f64| out.iter().enumerate().map(|(i, x)| (x - path(i as f64 * DT - late)).powi(2)).sum::<f64>();
    let late = (0..80).map(|i| i as f64 * 0.004).min_by(|p, q| miss(*p).total_cmp(&miss(*q))).unwrap();
    (left, late)
}

/// Follow a dot for `secs`: the beat (Hz) and size (px) found from hand minus dot alone, with the eye's own slow errors in it.
pub fn measure(hz: f64, amp: f64, secs: f64, seed: u64) -> (f64, f64) {
    let r = &mut Rng::new(seed);
    let mut shake = Tremor::new(hz, amp, r);
    let mut wander = [0.0; 2];
    let e: Vec<P> = (0..(secs / DT) as usize).map(|_| {
        for w in &mut wander { *w += -*w * DT * 2.0 + 12.0 * (4.0 * DT).sqrt() * r.n() * 0.5; }
        round(add(wander, shake.step(r)))
    }).collect();
    // Differences take away the slow part (and favour fast beats, so that is divided out); then the strongest beat between 3 and 13 Hz over windows of 2 s.
    let win = (2.0 / DT) as usize;
    let mut best = (0.0, 0.0);
    for k in 0..=200 {
        let f = 3.0 + k as f64 * 0.05;
        let mut power = 0.0;
        for part in e.chunks_exact(win) {
            for ax in 0..2 {
                let (mut c, mut s) = (0.0, 0.0);
                for i in 1..win { let h = 0.5 - 0.5 * (TAU * i as f64 / win as f64).cos(); let d = (part[i][ax] - part[i - 1][ax]) * h; let w = TAU * f * i as f64 * DT; c += d * w.cos(); s += d * w.sin(); }
                power += (c * c + s * s) / (f * f);
            }
        }
        if power > best.1 { best = (f, power); }
    }
    let fast: f64 = { let mut m = Mean::new(1.0 / best.0); let v: Vec<f64> = e.iter().map(|&p| len(sub(p, m.step(p, DT)))).collect(); (v.iter().map(|x| x * x).sum::<f64>() / v.len() as f64).sqrt() };
    (best.0, fast)
}

/// Of 10 s at rest: how much of the time the pointer, in whole pixels, did not move for at least half a second.
pub fn still(f: &mut dyn Filter, hz: f64, amp: f64, seed: u64) -> f64 {
    let r = &mut Rng::new(seed);
    let mut shake = Tremor::new(hz, amp, r);
    for _ in 0..150 { f.step(round(shake.step(r)), DT); }
    let (mut last, mut run, mut good) = ([f64::NAN; 2], 0u32, 0u32);
    for _ in 0..1250 {
        let p = round(f.step(round(shake.step(r)), DT));
        if p == last { run += 1; } else { if run >= 62 { good += run; } run = 0; last = p; }
    }
    if run >= 62 { good += run; }
    good as f64 / 1250.0
}
