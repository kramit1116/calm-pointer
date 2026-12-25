//! Finds the beat and size of a shaking hand from how it followed a moving dot.

use crate::{Point, TICK_MS, add, length, scale, sub};
use std::f64::consts::TAU;

/// What was found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shake {
    /// `None` if the hand shakes without a steady beat.
    pub beat_hz: Option<f64>,
    pub size_px: f64,
}

/// Without a beat, the hand is called shaking when it strays this far from its own mean over [`UNEVEN_MS`]. A model
/// of a steady hand following the dot strays about 4 px: its slow mistakes, which are not shaking.
const UNEVEN_PX: f64 = 5.0;
const UNEVEN_MS: f64 = 600.0;

const WINDOW: usize = 512; // 4 s
const LOW: f64 = 3.0;
const HIGH: f64 = 13.0;
const STEP: f64 = 0.05;

/// `errors` is the hand's position minus the dot's, one every [`TICK_MS`]. `None` if the hand is quite steady (or there
/// is too little to judge by): then the pointer is only held while clicking.
pub fn measure(errors: &[Point]) -> Option<Shake> {
    if errors.len() < 2 * WINDOW {
        return None;
    }
    let dt = TICK_MS as f64 / 1000.0;
    // Steps from one sample to the next take away slow mistakes in following. That favours fast beats, so the
    // favour is divided out again.
    let steps: Vec<Point> = errors.windows(2).map(|w| sub(w[1], w[0])).collect();
    let bins = ((HIGH - LOW) / STEP).round() as usize + 1;
    let mut power = vec![0.0f64; bins];
    let hann: Vec<f64> = (0..WINDOW).map(|i| 0.5 - 0.5 * (TAU * i as f64 / WINDOW as f64).cos()).collect();
    for start in (0..=steps.len() - WINDOW).step_by(WINDOW / 4) {
        let part = &steps[start..start + WINDOW];
        for (k, total) in power.iter_mut().enumerate() {
            let hz = LOW + k as f64 * STEP;
            let gain = 2.0 * (std::f64::consts::PI * hz * dt).sin();
            let (sin, cos) = (TAU * hz * dt).sin_cos();
            let (mut wave, mut re, mut im) = ((1.0, 0.0), [0.0; 2], [0.0; 2]);
            for (step, h) in part.iter().zip(&hann) {
                for axis in 0..2 {
                    re[axis] += step[axis] * h * wave.0;
                    im[axis] += step[axis] * h * wave.1;
                }
                wave = (wave.0 * cos - wave.1 * sin, wave.0 * sin + wave.1 * cos);
            }
            *total += (re[0] * re[0] + im[0] * im[0] + re[1] * re[1] + im[1] * im[1]) / (gain * gain);
        }
    }
    let best = (0..bins).max_by(|&a, &b| power[a].total_cmp(&power[b]))?;
    let peak = power[best];
    let mut sorted = power.clone();
    sorted.sort_by(f64::total_cmp);
    let usual = sorted[bins / 2];
    // Between the bins: the top of the parabola through the three highest.
    let shift = if best > 0 && best + 1 < bins {
        let (a, c) = (power[best - 1], power[best + 1]);
        let bend = a - 2.0 * peak + c;
        if bend < 0.0 { 0.5 * (a - c) / bend } else { 0.0 }
    } else {
        0.0
    };
    let beat_hz = LOW + (best as f64 + shift) * STEP;
    let size_px = size_over(errors, 1000.0 / beat_hz);
    // A beat is a hill of its own: not the end of a slope at the edge of the range (slow mistakes in following make
    // one), and well above what surrounds it or above the spectrum as a whole.
    let around: Vec<f64> = (0..bins)
        .filter(|&k| (0.6..1.5).contains(&((k as f64 - best as f64).abs() * STEP)))
        .map(|k| power[k])
        .collect();
    let above_around = peak * around.len() as f64 > 3.2 * around.iter().sum::<f64>();
    let stands = best > 0 && best + 1 < bins && (above_around || peak > 16.0 * usual);
    if stands && size_px >= 1.2 {
        return Some(Shake { beat_hz: Some(beat_hz), size_px });
    }
    let size_px = size_over(errors, UNEVEN_MS);
    (size_px >= UNEVEN_PX).then_some(Shake { beat_hz: None, size_px })
}

/// How far the hand strays from its own mean over `ms` (root mean square).
fn size_over(errors: &[Point], ms: f64) -> f64 {
    let n = (ms / TICK_MS as f64).round().max(1.0) as usize;
    let (mut total, mut count) = (0.0, 0u32);
    for part in errors.windows(n) {
        let mean = scale(part.iter().fold([0.0; 2], |s, &p| add(s, p)), 1.0 / n as f64);
        total += length(sub(part[n / 2], mean)).powi(2);
        count += 1;
    }
    (total / f64::from(count.max(1))).sqrt()
}
