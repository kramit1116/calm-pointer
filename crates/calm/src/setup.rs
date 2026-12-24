//! The parts of setting up that need no window: the dot's way, the hand's record, and the calmed thread.

use crate::{Calm, Input, Point, Settings, TICK_MS, Verdict};
use std::f64::consts::TAU;

/// How long the dot is followed.
pub const FOLLOW_MS: u64 = 20_000;
/// The first moments, while the hand is still finding the dot, are not measured.
pub const LEAD_IN_MS: u64 = 1_500;
/// One round of the dot.
pub const LAP_MS: u64 = 10_000;

/// Where the dot is after `t` ms: a lying-down eight, from -1 to 1 both ways. It starts in the middle.
pub fn dot(t: u64) -> Point {
    let angle = TAU * (t % LAP_MS) as f64 / LAP_MS as f64;
    [angle.sin(), (2.0 * angle).sin()]
}

/// A mouse reports when it likes; this gives where it was every [`TICK_MS`], from `from` up to `to`. Before the first
/// report it was where that report says.
pub fn every_tick(reports: &[(u64, Point)], from: u64, to: u64) -> Vec<Point> {
    let mut next = 0;
    let mut at = reports.first().map_or([0.0; 2], |r| r.1);
    (from..to)
        .step_by(TICK_MS as usize)
        .map(|t| {
            while next < reports.len() && reports[next].0 <= t {
                at = reports[next].1;
                next += 1;
            }
            at
        })
        .collect()
}

/// Where the pointer would have gone with the calm on, given where the hand went, one position each [`TICK_MS`].
pub fn calmed(hand: &[Point], settings: Settings) -> Vec<Point> {
    let pixel = |p: Point| (p[0].round() as i32, p[1].round() as i32);
    let Some(&first) = hand.first() else { return vec![] };
    let mut calm = Calm::new(settings, pixel(first), 0);
    let mut counted = pixel(first);
    hand.iter()
        .enumerate()
        .map(|(i, &p)| {
            let (now, to) = ((i as u64 + 1) * TICK_MS, pixel(p));
            let (dx, dy) = (to.0 - counted.0, to.1 - counted.1);
            counted = to;
            let input = if (dx, dy) == (0, 0) { Input::Tick } else { Input::Move { dx, dy } };
            // At slider 0 movement passes: then the pointer is where the hand is.
            if calm.event(input, now) == Verdict::Pass && settings.level == 0 {
                return p;
            }
            let at = calm.pointer();
            [f64::from(at.0), f64::from(at.1)]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_are_spread_over_the_ticks() {
        let got = every_tick(&[(10, [1.0, 0.0]), (30, [2.0, 0.0])], 0, 48);
        assert_eq!(got.iter().map(|p| p[0]).collect::<Vec<_>>(), [1.0, 1.0, 1.0, 1.0, 2.0, 2.0]);
    }

    #[test]
    fn the_dot_is_an_eight_that_closes() {
        assert_eq!(dot(0), dot(LAP_MS));
        assert!(dot(LAP_MS / 4)[0] > 0.99);
    }

    #[test]
    fn the_calmed_thread_is_smoother_than_the_hand() {
        let hand: Vec<Point> = (0..1000)
            .map(|i| {
                let t = i as f64 * 0.008;
                [200.0 + 40.0 * t + 8.0 * (TAU * 5.0 * t).sin(), 200.0]
            })
            .collect();
        let out = calmed(&hand, Settings::default());
        let turns = |v: &[Point]| v.windows(3).filter(|w| (w[1][0] - w[0][0]) * (w[2][0] - w[1][0]) < 0.0).count();
        assert_eq!(out.len(), hand.len());
        assert!(turns(&hand) > 50 && turns(&out) < 5, "{} {}", turns(&hand), turns(&out));
    }
}
