mod filter;
mod sim;
use filter::*;
use sim::*;
use std::thread;

type Make = Box<dyn Fn() -> Box<dyn Filter> + Sync>;

fn main() {
    // Published ranges: Parkinson's 4 to 6 Hz, essential 4 to 8 Hz; one study has a mean of 10.6. Sizes in pixels are ours.
    let hands = [("no tremor", 6.0, 0.0), ("5 Hz small", 5.0, 3.0), ("5 Hz", 5.0, 8.0), ("5 Hz large", 5.0, 20.0), ("7 Hz", 7.0, 8.0), ("7 Hz large", 7.0, 20.0), ("10.6 Hz", 10.6, 5.0)];
    let n: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    println!("{:<11} {:<24} {:>5} {:>5} {:>5} | time to press a 46 px button, then 20 px: median, slowest tenth, presses that missed", "hand", "way", "left", "late", "still");
    for (name, hz, amp) in hands {
        let beat = 1.0 / hz;
        let ways: Vec<(&str, bool, Make)> = vec![
            ("nothing", false, Box::new(|| Box::new(Nothing))),
            ("nothing + hold", true, Box::new(|| Box::new(Nothing))),
            ("mean 100 ms", false, Box::new(|| Box::new(Mean::new(0.1)))),
            ("mean 400 ms + hold", true, Box::new(|| Box::new(Mean::new(0.4)))),
            ("1 euro + hold", true, Box::new(|| Box::new(OneEuro::new(0.8, 0.004)))),
            ("mean one beat + hold", true, Box::new(move || Box::new(Mean::new(beat)))),
            ("calm + hold", true, Box::new(move || Box::new(Calm::new(beat, 120.0 + 10.0 * amp, 1.0 + 0.15 * amp)))),
            ("calm, beat 15% off", true, Box::new(move || Box::new(Calm::new(beat * 1.15, 120.0 + 10.0 * amp, 1.0 + 0.15 * amp)))),
        ];
        let rows: Vec<String> = thread::scope(|s| {
            let jobs: Vec<_> = ways.iter().map(|(way, hold, make)| s.spawn(move || {
                let (mut left, mut late, mut calm) = (0.0, 0.0, 0.0);
                for i in 0..20 { let (a, b) = still_and_late(&**make, hz, amp.max(0.001), 900 + i); left += a / 20.0; late += b / 20.0; calm += still(&mut *make(), hz, amp, 700 + i) / 20.0; }
                let mut row = format!("{name:<11} {way:<24} {:>4.0}% {:>3.0}ms {:>4.0}%", if amp > 0.0 { left * 100.0 } else { 0.0 }, late * 1000.0, calm * 100.0);
                for width in [46.0, 20.0] {
                    let runs: Vec<Hit> = (0..n).map(|i| reach(&mut *make(), hz, amp, 200.0 + 700.0 * (i as f64 / n as f64), width, *hold, i + 1)).collect();
                    let mut t: Vec<f64> = runs.iter().map(|h| h.seconds).collect();
                    t.sort_by(f64::total_cmp);
                    let miss: u32 = runs.iter().map(|h| h.misses).sum();
                    let lost = runs.iter().filter(|h| !h.hit).count();
                    row += &format!(" | {:>5.2} {:>5.2} s {:>4.0}%{}", t[t.len() / 2], t[t.len() * 9 / 10], 100.0 * miss as f64 / (miss as f64 + n as f64 - lost as f64).max(1.0), if lost > 0 { format!(" lost {lost}") } else { String::new() });
                }
                row
            })).collect();
            jobs.into_iter().map(|j| j.join().unwrap()).collect()
        });
        for r in rows { println!("{r}"); }
    }
    println!("\nfollowing a dot for 20 s: true Hz and px, then found Hz (worst of 20) and the measured size");
    for (_, hz, amp) in &hands[1..] {
        let found: Vec<_> = (0..20).map(|i| measure(*hz, *amp, 20.0, 50 + i)).collect();
        let worst = found.iter().map(|f| f.0).max_by(|a, b| (a - hz).abs().total_cmp(&(b - hz).abs())).unwrap();
        println!("{hz:>5} {amp:>4} -> {worst:.2} Hz, {:.1} px", found.iter().map(|f| f.1).sum::<f64>() / 20.0);
    }
}
