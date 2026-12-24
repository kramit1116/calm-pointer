//! Calms a pointer that is moved by a shaking hand.
//!
//! The caller reports what the mouse did ([`Input`]) and is told what to do with it ([`Verdict`]). Nothing here knows
//! about any operating system, allocates, or reads a clock: time is given in milliseconds by the caller.
#![forbid(unsafe_code)]

mod chime;
mod clicks;
mod config;
mod measure;
mod motion;
mod pointer;
mod settings;
pub mod setup;

pub use chime::chime;
pub use clicks::Button;
pub use config::{Config, Language};
pub use measure::{Shake, measure};
pub use pointer::{Calm, Input, Verdict};
pub use settings::{Bounds, Settings, TICK_MS, Tuning};

/// A position or a movement, in pixels.
pub type Point = [f64; 2];

fn add(a: Point, b: Point) -> Point {
    [a[0] + b[0], a[1] + b[1]]
}
fn sub(a: Point, b: Point) -> Point {
    [a[0] - b[0], a[1] - b[1]]
}
fn scale(a: Point, k: f64) -> Point {
    [a[0] * k, a[1] * k]
}
fn length(a: Point) -> f64 {
    a[0].hypot(a[1])
}
