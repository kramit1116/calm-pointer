//! The moment, drawn: a shaking hand brings the pointer to a small button. `cargo run -p sim -- picture > docs/moment.svg`

use sim::trial::after_setup;
use sim::ways::{Ours, Way};
use sim::{DT, DT_MS, Rng, Tremor, jerk};

pub fn moment() {
    let r = &mut Rng::new(7);
    let mut shake = Tremor::new(5.0, 14.0, r);
    let mut way = Ours::new(after_setup(5.0, 14.0, 6));
    // The sweep: from the lower left to the button, then the hand stays there, shaking.
    let goal = [200.0, -70.0];
    let (mut hand, mut pointer) = (vec![], vec![]);
    let mut now = 0;
    for i in 0..600u32 {
        let k = jerk((f64::from(i) * DT - 1.2) / 0.9);
        let s = shake.step(r);
        let raw = [(goal[0] * k + s[0]).round() as i32, (goal[1] * k + s[1]).round() as i32];
        now += DT_MS;
        let p = way.step(raw, now);
        // The first moment, before the hand sets out, is left out.
        if i >= 125 {
            hand.push(raw);
            pointer.push(p);
        }
    }
    let line = |v: &[[i32; 2]]| v.iter().map(|p| format!("{},{}", p[0], p[1])).collect::<Vec<_>>().join(" ");
    let end = pointer.last().copied().unwrap_or_default();
    println!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-30 -130 280 170" width="840" height="510" role="img" aria-label="A model: the hand's shaking path in grey around a small button, and the pointer's smooth path ending still inside it">
<rect x="-30" y="-130" width="280" height="170" fill="#F6F2EA"/>
<rect x="{}" y="{}" width="20" height="20" rx="2" fill="#fff" stroke="#1D2433" stroke-width="0.8"/>
<polyline fill="none" stroke="#8A8D96" stroke-width="0.6" stroke-linejoin="round" points="{}"/>
<polyline fill="none" stroke="#2B3F8C" stroke-width="2" stroke-linejoin="round" stroke-linecap="round" points="{}"/>
<circle cx="{}" cy="{}" r="3.2" fill="#2B3F8C"/>
<g font-family="system-ui, sans-serif" font-size="7.5" fill="#1D2433">
<text x="-22" y="-114">Thin grey: the hand. Thick blue: the pointer. The square is a 20 px button.</text>
<text x="-22" y="30">A model of a hand that shakes 5 times a second, not a person.</text>
</g>
</svg>"##,
        goal[0] - 10.0,
        goal[1] - 10.0,
        line(&hand),
        line(&pointer),
        end[0],
        end[1],
    );
}
