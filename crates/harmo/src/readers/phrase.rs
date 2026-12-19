//! Phrase endings: whether a reading offered ends a phrase at a moment, by the conditions of `conditions`, which
//! weigh nothing; and the melody of a score (`melody`).

pub mod conditions;
pub mod melody;

use serde::Serialize;

/// What one rule found about a phrase ending, and how much it adds to the ending's score.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Finding {
    pub rule: &'static str,
    pub found: String,
    pub score: f32,
}
