//! The bar of the first milestone, on the model: see docs/design.md.

use calm::{Button, Calm, Input, Settings, Verdict};
use sim::trial::{after_setup, follow, landing, late, reach, rest, uneven_errors, uneven_rest};
use sim::ways::{Nothing, Other, Ours, Way};

const HZ: [f64; 5] = [4.0, 5.0, 6.0, 8.0, 10.6];
const PX: [f64; 3] = [3.0, 8.0, 20.0];

fn ours(s: Settings) -> Ours {
    Ours::new(s)
}

#[test]
fn at_rest_the_pointer_stops_and_is_little_late_in_a_sweep() {
    for hz in HZ {
        for amp in PX {
            // 10.6 Hz at 3 px is sometimes found too faint to call a beat; setup then only holds clicks.
            let settings = after_setup(hz, amp, Settings::SUGGESTED_LEVEL);
            assert!(settings.level > 0, "{hz} Hz {amp} px: no beat found");
            let (mut left, mut still, mut delay) = (0.0, 0.0, 0.0);
            for seed in 0..10 {
                let at = rest(&mut ours(settings), hz, amp, 40 + seed);
                left += at.left / 10.0;
                still += at.still / 10.0;
                delay += late(&mut ours(settings), hz, amp, 60 + seed) / 10.0;
            }
            assert!(still >= 0.9, "{hz} Hz {amp} px: still only {:.0}%", still * 100.0);
            assert!(left <= 0.1, "{hz} Hz {amp} px: {:.0}% of the shaking left", left * 100.0);
            assert!(delay <= 0.06, "{hz} Hz {amp} px: {:.0} ms late", delay * 1000.0);
        }
    }
}

#[test]
fn the_end_of_a_sweep_is_not_a_rubber_band() {
    for hz in [4.0, 5.0, 7.0] {
        for amp in PX {
            let settings = after_setup(hz, amp, Settings::SUGGESTED_LEVEL);
            let (mut past, mut back) = (0.0, 0.0);
            for seed in 0..20 {
                let (p, b) = landing(&mut ours(settings), hz, amp, 80 + seed);
                past += f64::from(p) / 20.0;
                back += f64::from(b) / 20.0;
            }
            // Against a hand that itself swings 1.25 × amp to each side.
            assert!(past <= 1.0 + 0.3 * amp, "{hz} Hz {amp} px: goes {past:.1} px past");
            assert!(back <= 4.0 + 0.6 * amp, "{hz} Hz {amp} px: goes {back:.1} px backwards");
        }
    }
}

/// Median time to press a 20 px button, and tries that never made it.
fn press_small(make: impl Fn() -> Box<dyn Way>, hz: f64, amp: f64) -> (f64, usize) {
    let runs: Vec<_> = (0..100u64).map(|i| reach(&mut *make(), hz, amp, 200.0 + 7.0 * i as f64, 20.0, i + 1)).collect();
    let mut t: Vec<f64> = runs.iter().map(|h| h.seconds).collect();
    t.sort_by(f64::total_cmp);
    (t[50], runs.iter().filter(|h| !h.hit).count())
}

#[test]
fn with_a_large_shake_small_buttons_can_be_pressed_at_every_useful_slider_position() {
    for hz in [4.0, 5.0, 7.0] {
        let (without, _) = press_small(|| Box::new(Other::new(Nothing, true)), hz, 20.0);
        for level in [4, 6, 8, 10] {
            let settings = after_setup(hz, 20.0, level);
            let (with, lost) = press_small(|| Box::new(ours(settings)), hz, 20.0);
            assert!(
                with < 3.0 && with < without && lost == 0,
                "{hz} Hz slider {level}: {with:.1} s against {without:.1} s, {lost} lost"
            );
        }
    }
}

#[test]
fn a_hand_without_shaking_is_not_called_shaking() {
    let called = (0..100).filter(|&seed| follow(5.0, 0.0, 5000 + seed).is_some()).count();
    assert!(called <= 8, "{called} of 100 steady hands were given a beat");
}

#[test]
fn the_beat_is_found_by_following_the_dot() {
    for hz in HZ {
        for amp in PX {
            let found: Vec<_> = (0..20).filter_map(|seed| follow(hz, amp, 6000 + seed)?.beat_hz).collect();
            assert!(found.len() >= 14, "{hz} Hz {amp} px: found {} of 20", found.len());
            for f in found {
                assert!((f - hz).abs() / hz < 0.12, "{hz} Hz {amp} px: found {f:.2}");
            }
        }
    }
}

#[test]
fn a_hand_that_shakes_unevenly_is_not_called_steady_and_gets_calm() {
    for (low, high) in [(2.0, 8.0), (1.0, 4.0), (0.5, 3.0)] {
        for px in [8.0, 20.0] {
            let (mut with, mut without) = (0.0, 0.0);
            for seed in 0..10 {
                let shake = calm::measure(&uneven_errors(low, high, px, 20.0, 100 + seed));
                assert!(shake.is_some(), "{low}-{high} Hz {px} px, hand {seed}: called steady");
                let set = Settings::default().suggested(shake);
                assert!(set.level > 0);
                let left = uneven_rest(&mut ours(set), low, high, px, 300 + seed);
                assert!(left < 0.95, "{low}-{high} Hz {px} px, hand {seed}: {left:.2} of the shaking left");
                with += left / 10.0;
                without += uneven_rest(&mut ours(Settings::default()), low, high, px, 300 + seed) / 10.0;
            }
            // Setting up must not leave this hand much worse off than skipping it.
            assert!(with <= without + 0.03, "{low}-{high} Hz {px} px: {with:.2} against {without:.2}");
        }
    }
}

#[test]
fn the_second_press_of_a_shaking_finger_is_ignored() {
    for hz in [4.0, 5.0, 6.0] {
        let settings = after_setup(hz, 8.0, Settings::SUGGESTED_LEVEL);
        let half_beat = (500.0 / hz) as u64;
        let mut calm = Calm::new(settings, (0, 0), 0);
        assert_eq!(calm.event(Input::Press(Button::Left), 1000), Verdict::Pass);
        assert_eq!(calm.event(Input::Release(Button::Left), 1100), Verdict::Pass);
        assert_eq!(calm.event(Input::Press(Button::Left), 1100 + half_beat), Verdict::Swallow, "{hz} Hz");
        assert_eq!(calm.event(Input::Release(Button::Left), 1200 + half_beat), Verdict::Swallow);
        // A double click that the person showed to be quicker than that is kept.
        let mut calm = Calm::new(settings.allow_double(half_beat - 10), (0, 0), 0);
        calm.event(Input::Press(Button::Left), 1000);
        calm.event(Input::Release(Button::Left), 1100);
        assert_eq!(calm.event(Input::Press(Button::Left), 1100 + half_beat - 10), Verdict::Pass, "{hz} Hz");
    }
}
