//! Explains why the engine does not offer an analyst's reading of one layer:
//! the key, the chord or the whole reading.

use super::piece::context::PieceContext;
use crate::offer::layer::OfferLayer;
use crate::runner::EvalConfig;
use harmo::engine::layers::ranking::Ranking;
use harmo::offers::offered::holders::{lagged_beam, reading_at};
use harmo::theory::label::Label;

/// Why an analyst's reading is not among the offered readings.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MissingReason {
    Unproducible,
    /// A hypothesis held when the readings are offered holds the reading.
    Held,
    NeverHeld,
}

/// Looks for the layer's reading among the hypotheses held when the readings are offered,
/// and otherwise asks whether the engine could produce it at all.
pub fn missing_reason(
    context: &PieceContext,
    (analyst, frame): (usize, usize),
    (layer, label): (OfferLayer, &Label),
    config: &EvalConfig,
) -> MissingReason {
    let (analysis, slices) = (&context.analysis, &context.piece.slices);
    let at = context.frame_slices[frame];
    let held = lagged_beam(analysis, slices, at, config.offers.offer_lag).unwrap_or(Ranking::EMPTY);
    let is_held = |h| reading_at(analysis, h, at).is_some_and(|reading| layer.is_same(&reading, label));
    if held.iter().any(is_held) {
        MissingReason::Held
    } else if context.gaps[analyst][frame].of(layer).is_some() {
        MissingReason::Unproducible
    } else {
        MissingReason::NeverHeld
    }
}
