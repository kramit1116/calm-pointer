//! What is measured: rest, lateness, reaching a button, and following the dot.

use crate::ways::Way;
use crate::{DT, DT_MS, Rng, Tremor, jerk};
use calm::{Point, Settings, Shake};

/// A way, the hand that drives it, and the time.
struct Run<'a> {
    way: &'a mut dyn Way,
    now: u64,
}

impl Run<'_> {
    fn step(&mut self, raw: Point) -> [i32; 2] {
        self.now += DT_MS;
        // A mouse counts whole steps.
        self.way.step([raw[0].round() as i32, raw[1].round() as i32], self.now)
    }
}

#[derive(Clone, Copy)]
pub struct Rest {
    /// Shaking of the pointer as a share of the shaking of the hand.
    pub left: f64,
    /// Share of the time in which the pixel did not change for at least half a second.
    pub still: f64,
}

/// 12 seconds with the hand resting on one spot.
pub fn rest(way: &mut dyn Way, hz: f64, amp: f64, seed: u64) -> Rest {
    let r = &mut Rng::new(seed);
    let mut shake = Tremor::new(hz, amp, r);
    let mut run = Run { way, now: 0 };
    for _ in 0..250 {
        run.step(shake.step(r));
    }
    let (mut hand, mut pointer) = (vec![], vec![]);
    let (mut last, mut same, mut still) = ([i32::MIN; 2], 0u32, 0u32);
    const N: u32 = 1250;
    for _ in 0..N {
        let raw = shake.step(r);
        let p = run.step(raw);
        hand.push([raw[0].round(), raw[1].round()]);
        pointer.push([f64::from(p[0]), f64::from(p[1])]);
        if p == last {
            same += 1;
        } else {
            if same >= 62 {
                still += same;
            }
            same = 0;
            last = p;
        }
    }
    if same >= 62 {
        still += same;
    }
    let spread = |v: &[Point]| {
        let n = v.len() as f64;
        let m = v.iter().fold([0.0; 2], |s, q| [s[0] + q[0] / n, s[1] + q[1] / n]);
        (v.iter().map(|q| (q[0] - m[0]).powi(2) + (q[1] - m[1]).powi(2)).sum::<f64>() / n).sqrt()
    };
    let by = spread(&hand);
    Rest { left: if by > 0.0 { spread(&pointer) / by } else { 0.0 }, still: f64::from(still) / f64::from(N) }
}

/// How late the pointer is in a 500 px sweep, in seconds: the delay that best explains its path.
pub fn late(way: &mut dyn Way, hz: f64, amp: f64, seed: u64) -> f64 {
    let r = &mut Rng::new(seed);
    let mut shake = Tremor::new(hz, amp, r);
    let mut run = Run { way, now: 0 };
    for _ in 0..250 {
        run.step(shake.step(r));
    }
    let start = f64::from(run.way.pointer()[0]);
    let path = |t: f64| 500.0 * jerk(t / 0.7);
    let out: Vec<f64> = (0..200)
        .map(|i| {
            let s = shake.step(r);
            f64::from(run.step([s[0] + path(f64::from(i) * DT), s[1]])[0]) - start
        })
        .collect();
    let miss = |late: f64| out.iter().enumerate().map(|(i, x)| (x - path(i as f64 * DT - late)).powi(2)).sum::<f64>();
    (0..120).map(|i| f64::from(i) * 0.004).min_by(|p, q| miss(*p).total_cmp(&miss(*q))).unwrap_or(0.0)
}

pub struct Hit {
    pub seconds: f64,
    pub misses: u32,
    pub hit: bool,
}

/// One target: see (0.2 s late), move in one sweep, look, correct, and press when it seems to be on the target.
pub fn reach(way: &mut dyn Way, hz: f64, amp: f64, far: f64, width: f64, seed: u64) -> Hit {
    let r = &mut Rng::new(seed);
    let mut shake = Tremor::new(hz, amp, r);
    let angle = r.f() * std::f64::consts::TAU;
    let mut run = Run { way, now: 0 };
    // Settle first, so that no way starts with an empty memory.
    for _ in 0..150 {
        run.step(shake.step(r));
    }
    let start = run.way.pointer();
    let goal = [f64::from(start[0]) + far * angle.cos(), f64::from(start[1]) + far * angle.sin()];
    let inside = |p: Point| (p[0] - goal[0]).abs() <= width / 2.0 && (p[1] - goal[1]).abs() <= width / 2.0;
    let float = |p: [i32; 2]| [f64::from(p[0]), f64::from(p[1])];

    let mut hand = [0.0f64; 2];
    let mut seen: Vec<Point> = vec![float(start); 26];
    let (mut from, mut to, mut begun, mut lasts) = (hand, hand, 0.0, 0.0);
    let (mut look_until, mut waited, mut misses) = (0.0, 0.0, 0);
    let mut press: Option<(f64, Point)> = None;
    let mut t = 0.0;
    while t < 30.0 {
        t += DT;
        let k = if lasts > 0.0 { jerk((t - begun) / lasts) } else { 1.0 };
        hand = [from[0] + (to[0] - from[0]) * k, from[1] + (to[1] - from[1]) * k];
        // Pressing pushes the mouse a little.
        let slip = press.map_or(0.0, |(at, _)| 3.0 * jerk((t - at) / 0.1));
        let s = shake.step(r);
        let p = float(run.step([hand[0] + s[0], hand[1] + s[1] + slip]));
        if let Some((at, down)) = press
            && t - at > 0.12
        {
            run.way.release(run.now);
            // Both ends of the click must be on the target.
            if inside(down) && inside(p) {
                return Hit { seconds: t, misses, hit: true };
            }
            misses += 1;
            press = None;
            waited = 0.0;
            look_until = t + 0.3;
        }
        seen.push(p);
        if press.is_some() || t < begun + lasts || t < look_until {
            continue;
        }
        // What the eye knows: 0.15 s of the pointer, as it was 0.2 s ago.
        let now = seen.len() - 25;
        let view = &seen[now.saturating_sub(19)..now];
        let n = view.len() as f64;
        let middle = view.iter().fold([0.0; 2], |s, q| [s[0] + q[0] / n, s[1] + q[1] / n]);
        let off = [goal[0] - middle[0], goal[1] - middle[1]];
        let far_off = off[0].hypot(off[1]);
        waited += DT;
        if view.iter().all(|&q| inside(q)) || (inside(middle) && waited > 0.6) {
            run.way.press(run.now);
            press = Some((t, float(run.way.pointer())));
        } else if far_off > width * 0.3 {
            from = hand;
            to = [
                hand[0] + off[0] * (1.0 + 0.07 * r.n()) + 0.7 * r.n(),
                hand[1] + off[1] * (1.0 + 0.07 * r.n()) + 0.7 * r.n(),
            ];
            begun = t;
            lasts = 0.18 + 0.11 * (far_off / width + 1.0).log2();
            // Look again when what the hand did has been seen.
            look_until = begun + lasts + 0.3;
            waited = 0.0;
        }
    }
    Hit { seconds: 30.0, misses, hit: false }
}

/// The hand against the dot for `seconds`, with the eye's own slow mistakes in it.
pub fn follow_errors(hz: f64, amp: f64, seconds: f64, seed: u64) -> Vec<Point> {
    let r = &mut Rng::new(seed);
    let mut shake = Tremor::new(hz, amp, r);
    let mut wander = [0.0f64; 2];
    (0..(seconds / DT) as usize)
        .map(|_| {
            for w in &mut wander {
                *w += -*w * DT * 2.0 + 12.0 * (4.0 * DT).sqrt() * r.n() * 0.5;
            }
            let s = shake.step(r);
            [(wander[0] + s[0]).round(), (wander[1] + s[1]).round()]
        })
        .collect()
}

/// Following the dot for 20 s, as setup does.
pub fn follow(hz: f64, amp: f64, seed: u64) -> Option<Shake> {
    calm::measure(&follow_errors(hz, amp, 20.0, seed))
}

/// What setup would arrive at for this hand: measured by the dot, the slider where it is put.
pub fn after_setup(hz: f64, amp: f64, level: u8) -> Settings {
    match follow(hz, amp, 31) {
        Some(s) => Settings { level, ..Settings::default().suggested(Some(s)) },
        None => Settings { level: 0, ..Settings::default() },
    }
}

/// Following the dot with shaking that has no beat: forty waves between `low` and `high` a second, `px` root mean
/// square each way, with the eye's own slow mistakes in it.
pub fn uneven_errors(low: f64, high: f64, px: f64, seconds: f64, seed: u64) -> Vec<Point> {
    let r = &mut Rng::new(seed);
    let waves: [Vec<(f64, f64)>; 2] =
        std::array::from_fn(|_| (0..40).map(|_| (low + (high - low) * r.f(), r.f() * std::f64::consts::TAU)).collect());
    let size = px * (2.0f64 / 40.0).sqrt();
    follow_errors(5.0, 0.0, seconds, seed + 999)
        .iter()
        .enumerate()
        .map(|(i, slow)| {
            let t = i as f64 * DT;
            std::array::from_fn(|axis| {
                let shake: f64 = waves[axis].iter().map(|(hz, p)| (std::f64::consts::TAU * hz * t + p).sin()).sum();
                (slow[axis] + size * shake).round()
            })
        })
        .collect()
}

/// Shaking of the pointer as a share of the hand's, for a hand that shakes without a beat.
pub fn uneven_rest(way: &mut dyn Way, low: f64, high: f64, px: f64, seed: u64) -> f64 {
    let hand = uneven_errors(low, high, px, 14.0, seed);
    let mut run = Run { way, now: 0 };
    let pointer: Vec<Point> = hand
        .iter()
        .map(|&p| {
            let q = run.step(p);
            [f64::from(q[0]), f64::from(q[1])]
        })
        .collect();
    let spread = |v: &[Point]| {
        let n = v.len() as f64;
        let m = v.iter().fold([0.0; 2], |s, q| [s[0] + q[0] / n, s[1] + q[1] / n]);
        (v.iter().map(|q| (q[0] - m[0]).powi(2) + (q[1] - m[1]).powi(2)).sum::<f64>() / n).sqrt()
    };
    spread(&pointer[250..]) / spread(&hand[250..])
}

/// The end of a 400 px sweep: how far the pointer goes past the spot, and how far it goes backwards on the way (the
/// feel of a rubber band).
pub fn landing(way: &mut dyn Way, hz: f64, amp: f64, seed: u64) -> (i32, i32) {
    let r = &mut Rng::new(seed);
    let mut shake = Tremor::new(hz, amp, r);
    let mut run = Run { way, now: 0 };
    for _ in 0..150 {
        run.step(shake.step(r));
    }
    let start = run.way.pointer()[0];
    let (mut far, mut back, mut last) = (0, 0, 0);
    for i in 0..250 {
        let s = shake.step(r);
        let p = run.step([s[0] + 400.0 * jerk(f64::from(i) * DT / 0.6), s[1]])[0] - start;
        far = far.max(p);
        back += (last - p).max(0);
        last = p;
    }
    ((far - 400).max(0), back)
}
