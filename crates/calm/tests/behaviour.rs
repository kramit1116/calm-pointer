//! Clicks, buttons, holding, edges and rest.

use calm::{Bounds, Button, Calm, Input, Settings, Verdict};

/// A hand on a mouse: it counts in whole pixels, as a mouse does.
struct Desk {
    calm: Calm,
    now: u64,
    counted: (i32, i32),
}

impl Desk {
    fn new(settings: Settings) -> Self {
        Self { calm: Calm::new(settings, (500, 500), 0), now: 0, counted: (500, 500) }
    }

    /// 8 ms later the hand is at (x, y).
    fn hand(&mut self, x: f64, y: f64) -> (i32, i32) {
        self.now += 8;
        let to = (x.round() as i32, y.round() as i32);
        let (dx, dy) = (to.0 - self.counted.0, to.1 - self.counted.1);
        self.counted = to;
        let input = if (dx, dy) == (0, 0) { Input::Tick } else { Input::Move { dx, dy } };
        self.calm.event(input, self.now);
        self.calm.pointer()
    }

    /// Shaking 8 px at 5 Hz around (x, y) for `ms`.
    fn shake(&mut self, x: f64, y: f64, ms: u64) -> Vec<(i32, i32)> {
        (0..ms / 8)
            .map(|_| {
                let p = std::f64::consts::TAU * 5.0 * (self.now + 8) as f64 / 1000.0;
                self.hand(x + 8.0 * p.sin(), y + 4.0 * p.cos())
            })
            .collect()
    }

    fn press(&mut self) -> Verdict {
        self.calm.event(Input::Press(Button::Left), self.now)
    }

    fn release(&mut self) -> Verdict {
        self.calm.event(Input::Release(Button::Left), self.now)
    }
}

fn apart(a: (i32, i32), b: (i32, i32)) -> f64 {
    f64::from(a.0 - b.0).hypot(f64::from(a.1 - b.1))
}

#[test]
fn a_resting_hand_that_shakes_leaves_the_pointer_still() {
    let mut d = Desk::new(Settings::default());
    d.shake(500.0, 500.0, 2000);
    let path = d.shake(500.0, 500.0, 3000);
    assert!(path.iter().all(|&p| p == path[0]), "moved: {path:?}");
}

#[test]
fn both_clicks_of_a_double_click_land_on_one_spot() {
    let mut d = Desk::new(Settings::default());
    d.shake(500.0, 500.0, 2000);
    let at = d.calm.pointer();
    for _ in 0..2 {
        assert_eq!(d.press(), Verdict::Pass);
        d.shake(500.0, 503.0, 96);
        assert_eq!(d.calm.pointer(), at);
        assert_eq!(d.release(), Verdict::Pass);
        d.shake(500.0, 500.0, 160);
        assert_eq!(d.calm.pointer(), at);
    }
}

#[test]
fn the_end_of_a_hold_never_moves_the_pointer_by_more_than_two_pixels() {
    // The hand settles somewhere a little different during the hold, by every small amount and direction.
    for dx in -8..=8 {
        for dy in -8..=8 {
            let mut d = Desk::new(Settings::default());
            d.shake(500.0, 500.0, 1000);
            d.press();
            d.shake(500.0, 500.0, 96);
            d.release();
            let mut before = d.calm.pointer();
            let mut ended = false;
            for _ in 0..200 {
                d.shake(500.0 + f64::from(dx) * 0.7, 500.0 + f64::from(dy) * 0.7, 8);
                if !d.calm.is_holding() && !ended {
                    ended = true;
                    assert!(
                        apart(before, d.calm.pointer()) <= 2.0,
                        "jumped {dx},{dy}: {before:?} {:?}",
                        d.calm.pointer()
                    );
                }
                before = d.calm.pointer();
            }
            assert!(ended);
        }
    }
}

#[test]
fn a_drag_starts_where_the_button_went_down_and_does_not_jump() {
    let mut d = Desk::new(Settings::default());
    d.shake(500.0, 500.0, 2000);
    let at = d.calm.pointer();
    d.press();
    let mut last = at;
    let mut steps: f64 = 0.0;
    for i in 1..=200 {
        let p = d.hand(500.0 + f64::from(i) * 1.5, 500.0);
        steps = steps.max(apart(last, p));
        last = p;
    }
    d.shake(800.0, 500.0, 1000);
    assert!(!d.calm.is_holding());
    assert!(steps <= 6.0, "a step of {steps} px");
    let travelled = d.calm.pointer().0 - at.0;
    // The hand went 300 px. What the hold swallowed (a few beats' worth) is lost, never made up in a jump.
    assert!((250..=300).contains(&travelled), "travelled {travelled}");
}

#[test]
fn a_press_that_comes_too_soon_is_swallowed_with_its_release() {
    let mut d = Desk::new(Settings::default());
    assert_eq!(d.press(), Verdict::Pass);
    d.now += 100;
    assert_eq!(d.release(), Verdict::Pass);
    d.now += 30;
    assert_eq!(d.press(), Verdict::Swallow);
    d.now += 30;
    assert_eq!(d.release(), Verdict::Swallow);
    d.now += 90;
    assert_eq!(d.press(), Verdict::Pass);
    assert_eq!(d.release(), Verdict::Pass);
}

#[test]
fn another_button_is_not_a_bounce() {
    let mut d = Desk::new(Settings::default());
    d.press();
    d.release();
    assert_eq!(d.calm.event(Input::Press(Button::Right), d.now + 10), Verdict::Pass);
}

#[test]
fn switching_off_in_the_middle_of_a_press_leaves_no_button_stuck() {
    let mut d = Desk::new(Settings::default());
    assert_eq!(d.press(), Verdict::Pass);
    d.calm.set_on(false, (10, 10), d.now);
    assert_eq!(d.release(), Verdict::Pass);

    let mut d = Desk::new(Settings::default());
    d.press();
    d.release();
    assert_eq!(d.press(), Verdict::Swallow);
    d.calm.set_on(false, (10, 10), d.now);
    assert_eq!(d.release(), Verdict::Swallow, "the system never heard of this press");
}

#[test]
fn switched_off_nothing_is_touched() {
    let mut d = Desk::new(Settings::default());
    d.calm.set_on(false, (500, 500), 0);
    assert_eq!(d.calm.event(Input::Move { dx: 3, dy: 1 }, 8), Verdict::Pass);
    for t in [16, 17, 18] {
        assert_eq!(d.calm.event(Input::Press(Button::Left), t), Verdict::Pass);
        assert_eq!(d.calm.event(Input::Release(Button::Left), t), Verdict::Pass);
    }
    assert!(!d.calm.needs_tick());
}

#[test]
fn at_slider_zero_movement_is_left_alone_and_only_clicks_hold() {
    let mut d = Desk::new(Settings { level: 0, ..Settings::default() });
    for i in 1..=100 {
        assert_eq!(d.calm.event(Input::Move { dx: 2, dy: 0 }, i * 8), Verdict::Pass);
    }
    d.now = 800;
    d.counted = d.calm.pointer();
    let at = d.calm.pointer();
    assert_eq!(at, (700, 500));
    d.press();
    assert!(matches!(d.calm.event(Input::Move { dx: 3, dy: 3 }, 808), Verdict::Place(700, 500)));
}

#[test]
fn a_slow_steady_movement_is_followed_in_single_steps() {
    let mut d = Desk::new(Settings::default());
    let mut last = d.calm.pointer();
    for i in 1..=1000 {
        let x = 500.0 + 30.0 * f64::from(i) * 0.008;
        let p = d.hand(x, 500.0);
        assert!((p.0 - last.0).abs() <= 1, "a step of {}", p.0 - last.0);
        // Leash (2.2 px), half a beat of travel (3 px) and rounding.
        assert!((x - f64::from(p.0)).abs() <= 7.0, "behind by {}", x - f64::from(p.0));
        last = p;
    }
}

#[test]
fn when_the_hand_stops_sending_the_timer_brings_the_pointer_in_and_then_stops() {
    let mut d = Desk::new(Settings::default());
    for i in 1..=50 {
        d.hand(500.0 + f64::from(i) * 8.0, 500.0);
    }
    assert!(d.calm.needs_tick() && d.calm.pointer().0 != 900);
    let mut ticks = 0;
    while d.calm.needs_tick() {
        d.now += 8;
        d.calm.event(Input::Tick, d.now);
        ticks += 1;
        assert!(ticks < 500, "the timer never stops");
    }
    assert!((896..=900).contains(&d.calm.pointer().0), "{:?}", d.calm.pointer());
}

#[test]
fn the_edge_of_the_screen_winds_nothing_up() {
    let mut d = Desk::new(Settings::default());
    d.calm.set_bounds(Bounds { left: 0, top: 0, right: 999, bottom: 999 });
    // Far past the right edge: the mouse keeps counting, the pointer cannot go.
    for _ in 0..300 {
        d.now += 8;
        d.calm.event(Input::Move { dx: 20, dy: 0 }, d.now);
        assert!(d.calm.pointer().0 <= 999);
    }
    for _ in 0..40 {
        d.now += 8;
        d.calm.event(Input::Move { dx: -10, dy: 0 }, d.now);
    }
    assert!(d.calm.pointer().0 < 700, "stuck at the edge: {:?}", d.calm.pointer());
}

#[test]
fn a_hundred_thousand_random_events_leave_no_button_down() {
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut random = move |n: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % n
    };
    let mut calm = Calm::new(Settings::default(), (0, 0), 0);
    let mut now = 0;
    let mut finger = [false; 5];
    let mut system = [false; 5];
    let tell = |system: &mut [bool; 5], i: usize, down: bool, verdict: Verdict| match verdict {
        Verdict::Pass => system[i] = down,
        Verdict::Swallow => assert!(down || !system[i], "a release was swallowed of a press the system knows"),
        Verdict::Place(..) => panic!("a button was moved"),
    };
    for _ in 0..100_000 {
        now += random(40);
        match random(12) {
            0..=3 => {
                let i = random(5) as usize;
                finger[i] = !finger[i];
                let b = Button::ALL[i];
                let input = if finger[i] { Input::Press(b) } else { Input::Release(b) };
                tell(&mut system, i, finger[i], calm.event(input, now));
                assert!(finger[i] || !system[i], "the system holds a button the finger has let go");
            }
            4 => calm.set_on(random(2) == 0, (random(100) as i32, random(100) as i32), now),
            5 => calm.reset((random(100) as i32, 0), now),
            6 => {
                calm.event(Input::Tick, now);
            }
            _ => {
                calm.event(Input::Move { dx: random(60) as i32 - 30, dy: random(60) as i32 - 30 }, now);
            }
        }
    }
    for (i, down) in finger.into_iter().enumerate() {
        if down {
            tell(&mut system, i, false, calm.event(Input::Release(Button::ALL[i]), now));
        }
    }
    assert_eq!(system, [false; 5]);
}

#[test]
fn odd_settings_do_no_harm() {
    for settings in [
        Settings { beat_ms: f64::NAN, size_px: f64::INFINITY, level: 255, hold_ms: 0, bounce_ms: 0 },
        Settings { beat_ms: -5.0, size_px: -1.0, level: 10, ..Settings::default() },
        Settings { beat_ms: 1e9, size_px: 1e9, level: 1, ..Settings::default() },
    ] {
        let mut d = Desk::new(settings);
        d.shake(500.0, 500.0, 500);
        d.press();
        d.release();
        d.shake(900.0, 500.0, 2000);
        assert!(apart(d.calm.pointer(), (900, 500)) < 80.0, "{settings:?}: {:?}", d.calm.pointer());
    }
}

#[test]
fn the_timer_does_not_move_the_pointer_under_a_mouse_that_is_sending() {
    // A step is measured by the system from where the pointer is. A move by the timer while that step is on its way to
    // us would be taken off it.
    let mut d = Desk::new(Settings::default());
    for i in 1..=100 {
        d.hand(500.0 + f64::from(i) * 8.0, 500.0);
        assert_eq!(d.calm.event(Input::Tick, d.now + 7), Verdict::Pass);
    }
    assert!(matches!(d.calm.event(Input::Tick, d.now + 40), Verdict::Place(..)));
}

/// What "Now try" draws: the hand goes on moving while the pointer stands.
#[test]
fn the_hand_is_still_known_while_the_pointer_stands() {
    let mut desk = Desk::new(Settings::default());
    desk.shake(500.0, 500.0, 2000);
    let (mut hand, mut pointer) = (vec![], vec![]);
    for _ in 0..125 {
        pointer.extend(desk.shake(500.0, 500.0, 8));
        hand.push(desk.calm.hand().0);
    }
    let spread = |v: Vec<i32>| v.iter().max().unwrap() - v.iter().min().unwrap();
    assert!(spread(hand) >= 14, "the hand shakes 16 px");
    assert!(spread(pointer.iter().map(|p| p.0).collect()) <= 1);
}
