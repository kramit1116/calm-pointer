use calm::Point;
use std::f64::consts::TAU;

/// An ordinary mouse that reports 125 times a second.
pub const DT_MS: u64 = 8;
pub const DT: f64 = DT_MS as f64 / 1000.0;

/// xorshift64: small, and the same on every machine.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut r = Self((seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03).max(1));
        for _ in 0..4 {
            r.f();
        }
        r
    }
    /// 0 up to 1.
    pub fn f(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Normally distributed.
    pub fn n(&mut self) -> f64 {
        (-2.0 * (1.0 - self.f()).ln()).sqrt() * (TAU * self.f()).cos()
    }
}

/// Tremor as a displacement: one main beat that wanders a little, a weaker second harmonic, a slowly changing size.
pub struct Tremor {
    hz: f64,
    amp: f64,
    phase: f64,
    drift: f64,
    swell: f64,
    tilt: f64,
    lag: f64,
}

impl Tremor {
    pub fn new(hz: f64, amp: f64, r: &mut Rng) -> Self {
        Self { hz, amp, phase: r.f() * TAU, drift: 0.0, swell: 0.0, tilt: r.f() * TAU, lag: 0.4 + r.f() }
    }

    pub fn step(&mut self, r: &mut Rng) -> Point {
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

/// The smooth course of a reaching movement, 0 to 1.
pub fn jerk(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (10.0 - 15.0 * t + 6.0 * t * t)
}
