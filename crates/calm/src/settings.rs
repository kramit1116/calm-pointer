use crate::Point;

/// The filter looks at the hand this often, whatever the mouse sends.
pub const TICK_MS: u64 = 8;

/// What is known about one person, and what they chose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Length of one beat of the shaking, in milliseconds.
    pub beat_ms: f64,
    /// Size of the shaking, in pixels.
    pub size_px: f64,
    /// The slider, 0 to [`Settings::MAX_LEVEL`]. 0 only holds the pointer while clicking.
    pub level: u8,
    /// How long the pointer stays after a click, so that a second click lands on the same spot.
    pub hold_ms: u64,
    /// A second press of one button sooner than this after its release is not meant. 0 switches it off.
    pub bounce_ms: u64,
}

impl Settings {
    pub const MAX_LEVEL: u8 = 10;
    /// Where the slider stands after following the dot.
    pub const SUGGESTED_LEVEL: u8 = 6;
}

impl Default for Settings {
    /// What is used when setup is skipped: 5 beats a second, a middling size.
    fn default() -> Self {
        Self { beat_ms: 200.0, size_px: 8.0, level: Self::SUGGESTED_LEVEL, hold_ms: 500, bounce_ms: 80 }
    }
}

/// The numbers the filter runs on: the person's measurement and the slider, along one line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    /// One beat, in ticks (not whole).
    pub beat: f64,
    /// The mean that becomes the pointer, in ticks. One beat cancels the beat; less of it calms less.
    pub window: f64,
    /// Travel (pixels a second) above which the hand is let through.
    pub open: f64,
    /// The pointer stays until the aim is this far away.
    pub leash: f64,
    /// Travel of the calmed hand that ends the hold of a click: further than shaking can go.
    pub breakaway: f64,
}

impl Settings {
    pub fn tuning(&self) -> Tuning {
        let level = f64::from(self.level.min(Self::MAX_LEVEL));
        let beat_ms = if self.beat_ms.is_finite() { self.beat_ms.clamp(70.0, 340.0) } else { 200.0 };
        let size = if self.size_px.is_finite() { self.size_px.clamp(0.0, 60.0) } else { 8.0 };
        let beat = beat_ms / TICK_MS as f64;
        let leash = 1.0 + 0.15 * size;
        // Up to the suggestion the leash grows from nothing; beyond it, to a little under twice.
        let grow = if level <= 6.0 { level / 6.0 } else { 1.0 + (level - 6.0) * 0.2 };
        Tuning {
            beat,
            window: (beat * (level / 4.0).min(1.0)).max(1.0),
            open: (72.0 + 6.0 * size) * (1.0 + 0.1 * (level - 6.0)),
            leash: leash * grow,
            breakaway: 8.0 + 0.6 * size,
        }
    }
}

/// The screens, as one rectangle. The pointer and our idea of the hand stay inside, so nothing winds up at an edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    /// The last pixel column inside.
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    pub const EVERYWHERE: Self = Self { left: -1_000_000, top: -1_000_000, right: 1_000_000, bottom: 1_000_000 };

    pub(crate) fn clamp(&self, p: Point) -> Point {
        [
            p[0].clamp(f64::from(self.left), f64::from(self.right.max(self.left))),
            p[1].clamp(f64::from(self.top), f64::from(self.bottom.max(self.top))),
        ]
    }
}
