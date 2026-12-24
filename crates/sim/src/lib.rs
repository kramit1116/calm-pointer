//! A hand that shakes and an eye that corrects it. A model, not a person.
#![forbid(unsafe_code)]

mod hand;
pub mod trial;
pub mod ways;

pub use hand::{DT, DT_MS, Rng, Tremor, jerk};
