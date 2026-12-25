//! Writes the measurements: `cargo run --release -p sim > results/calm.txt`

mod picture;

use calm::Settings;
use sim::trial::{Hit, after_setup, follow, late, reach, rest, uneven_errors, uneven_rest};
use sim::ways::{Mean, Nothing, OneEuro, Other, Ours, Way};
use std::thread;

/// Parkinson's shakes at 4 to 6 Hz, essential tremor at 4 to 8. 10.6 is kept as a hard case. Sizes in pixels are ours.
const HANDS: [(f64, f64); 15] = [
    (4.0, 3.0),
    (4.0, 8.0),
    (4.0, 20.0),
    (5.0, 3.0),
    (5.0, 8.0),
    (5.0, 20.0),
    (6.0, 3.0),
    (6.0, 8.0),
    (6.0, 20.0),
    (8.0, 3.0),
    (8.0, 8.0),
    (8.0, 20.0),
    (10.6, 3.0),
    (10.6, 8.0),
    (10.6, 20.0),
];

#[derive(Clone, Copy)]
enum Kind {
    Nothing,
    NothingHold,
    Mean,
    OneEuro,
    Ours(Settings),
}

impl Kind {
    fn make(self) -> Box<dyn Way> {
        match self {
            Self::Nothing => Box::new(Other::new(Nothing, false)),
            Self::NothingHold => Box::new(Other::new(Nothing, true)),
            Self::Mean => Box::new(Other::new(Mean::new(0.1), false)),
            Self::OneEuro => Box::new(Other::new(OneEuro::new(0.8, 0.004), true)),
            Self::Ours(s) => Box::new(Ours::new(s)),
        }
    }
}

const SEEDS: u64 = 20;
const TRIES: u64 = 300;

fn row(kind: Kind, hz: f64, amp: f64) -> String {
    let (mut left, mut still, mut delay) = (0.0, 0.0, 0.0);
    for i in 0..SEEDS {
        let at = rest(&mut *kind.make(), hz, amp, 700 + i);
        left += at.left / SEEDS as f64;
        still += at.still / SEEDS as f64;
        delay += late(&mut *kind.make(), hz, amp, 900 + i) / SEEDS as f64;
    }
    let mut row = format!("{:>4.0}% {:>4.0}% {:>4.0}ms", left * 100.0, still * 100.0, delay * 1000.0);
    for width in [46.0, 20.0] {
        let runs: Vec<Hit> = (0..TRIES)
            .map(|i| reach(&mut *kind.make(), hz, amp, 200.0 + 700.0 * (i as f64 / TRIES as f64), width, i + 1))
            .collect();
        let mut t: Vec<f64> = runs.iter().map(|h| h.seconds).collect();
        t.sort_by(f64::total_cmp);
        let misses: u32 = runs.iter().map(|h| h.misses).sum();
        let hits = runs.iter().filter(|h| h.hit).count() as u32;
        row += &format!(
            " | {:>5.2} {:>5.2} s {:>3.0}% {:>3}",
            t[t.len() / 2],
            t[t.len() * 9 / 10],
            100.0 * f64::from(misses) / f64::from((misses + hits).max(1)),
            TRIES as u32 - hits,
        );
    }
    row
}

/// One row each, worked on side by side.
fn rows(jobs: &[(String, Kind, f64, f64)]) {
    let done: Vec<String> = thread::scope(|s| {
        let running: Vec<_> = jobs
            .iter()
            .map(|(name, kind, hz, amp)| s.spawn(move || format!("{name} {}", row(*kind, *hz, *amp))))
            .collect();
        running.into_iter().map(|j| j.join().unwrap_or_else(|_| "failed".into())).collect()
    });
    for line in done {
        println!("{line}");
    }
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("picture") {
        return picture::moment();
    }
    println!("A model of a shaking hand, not a person. Made by: cargo run --release -p sim");
    println!(
        "left: shaking of the pointer at rest, as a share of the hand's. still: share of the time the pixel did not move"
    );
    println!(
        "for half a second or more. late: delay in a 500 px sweep. Then, for a 46 px and a 20 px button, {TRIES} tries each:"
    );
    println!(
        "median and slowest tenth of the time to press it, share of presses that missed, tries never successful in 30 s.\n"
    );

    println!(
        "== Against other ways. Ours as setup leaves it (beat and size measured by the dot, slider at {})",
        Settings::SUGGESTED_LEVEL
    );
    let head = format!(
        "{:<12} {:<20} {:>5} {:>5} {:>6} | 46 px button             | 20 px button",
        "hand", "way", "left", "still", "late"
    );
    println!("{head}");
    let hands: Vec<(f64, f64)> = std::iter::once((5.0, 0.0)).chain(HANDS).collect();
    for (hz, amp) in hands {
        let name = if amp == 0.0 { "no tremor".to_string() } else { format!("{hz} Hz {amp} px") };
        let ways = [
            ("nothing", Kind::Nothing),
            ("nothing + hold", Kind::NothingHold),
            ("mean 100 ms", Kind::Mean),
            ("1 euro + hold", Kind::OneEuro),
            (
                "ours",
                Kind::Ours(if amp == 0.0 {
                    Settings::default()
                } else {
                    after_setup(hz, amp, Settings::SUGGESTED_LEVEL)
                }),
            ),
        ];
        rows(&ways.map(|(way, kind)| (format!("{name:<12} {way:<20}"), kind, hz, amp)));
    }

    println!("\n== Along the slider");
    println!("{head}");
    for (hz, amp) in [(5.0, 8.0), (5.0, 20.0), (7.0, 8.0)] {
        let jobs: Vec<_> = [0, 2, 4, 6, 8, 10]
            .map(|level| {
                (
                    format!("{:<12} {:<20}", format!("{hz} Hz {amp} px"), format!("slider {level}")),
                    Kind::Ours(after_setup(hz, amp, level)),
                    hz,
                    amp,
                )
            })
            .into();
        rows(&jobs);
    }

    println!("\n== Following the dot for 20 s, 200 hands of each kind");
    println!("{:<14} {:>9} {:>16} {:>16} {:>9}", "true", "no beat", "Hz off, median", "Hz off, 99th", "size");
    for (hz, amp) in std::iter::once((5.0, 0.0)).chain(HANDS) {
        let found: Vec<_> = (0..200).filter_map(|i| follow(hz, amp, 1000 + i)).collect();
        if found.is_empty() {
            println!("{:<14} {:>8}%", format!("{hz} Hz {amp} px"), 100);
            continue;
        }
        if amp == 0.0 {
            println!("{:<14} {:>8}% {:>16} {:>16} {:>9}", "no tremor", (200 - found.len()) / 2, "-", "-", "-");
            continue;
        }
        let beats: Vec<_> = found.iter().filter_map(|f| f.beat_hz.map(|b| (b, f.size_px))).collect();
        let mut off: Vec<f64> = beats.iter().map(|f| (f.0 - hz).abs()).collect();
        off.sort_by(f64::total_cmp);
        println!(
            "{:<14} {:>8}% {:>16.2} {:>16.2} {:>6.1} px",
            format!("{hz} Hz {amp} px"),
            (200 - beats.len()) / 2,
            off[off.len() / 2],
            off[off.len() * 99 / 100],
            beats.iter().map(|f| f.1).sum::<f64>() / beats.len() as f64,
        );
    }
    uneven();
}

/// Hands that shake without a beat, where the calm can do much less.
fn uneven() {
    println!(
        "\n== Shaking without a beat (forty waves of random phase), 40 hands of each kind. Left: at rest, as setup leaves it"
    );
    println!(
        "{:<18} {:>12} {:>12} {:>6} {:>18}",
        "true", "called steady", "given a beat", "left", "left, without setup"
    );
    for (low, high) in [(2.0, 8.0), (1.0, 4.0), (0.5, 3.0)] {
        for px in [8.0, 20.0] {
            let (mut steady, mut beats, mut left, mut plain) = (0, 0, 0.0, 0.0);
            for i in 0..40 {
                let shake = calm::measure(&uneven_errors(low, high, px, 20.0, 100 + i));
                steady += u32::from(shake.is_none());
                beats += u32::from(shake.is_some_and(|s| s.beat_hz.is_some()));
                let set = Settings::default().suggested(shake);
                left += uneven_rest(&mut Ours::new(set), low, high, px, 300 + i) / 40.0;
                plain += uneven_rest(&mut Ours::new(Settings::default()), low, high, px, 300 + i) / 40.0;
            }
            println!(
                "{:<18} {steady:>12} {beats:>12} {:>5.0}% {:>17.0}%",
                format!("{low}-{high} Hz {px} px"),
                left * 100.0,
                plain * 100.0
            );
        }
    }
}
