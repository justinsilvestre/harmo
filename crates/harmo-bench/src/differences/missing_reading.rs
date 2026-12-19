//! Explains why the engine does not offer an analyst's reading of one layer:
//! the key, the chord or the whole reading.

use super::beam::absence::Absence;
use super::layer::rank::{LayerRank, rank_in_beam};
use super::piece::context::PieceContext;
use crate::offer::layer::OfferLayer;
use crate::runner::EvalConfig;
use harmo::engine::layers::ranking::Ranking;
use harmo::offers::offered::holders::lagged_beam;
use harmo::theory::label::Label;

/// Why an analyst's reading is not among the offered readings.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MissingReason {
    Unproducible,
    /// A hypothesis in the beam holds the reading, at this place among the beam's distinct readings.
    BelowCutoff(LayerRank),
    OutsideBeam(Absence),
}

/// Looks for the layer's reading in the whole beam from which readings are offered,
/// and otherwise asks whether the engine could produce it at all, and how the search lost it.
pub fn missing_reason(
    context: &PieceContext,
    (analyst, frame): (usize, usize),
    (layer, label): (OfferLayer, &Label),
    config: &EvalConfig,
) -> MissingReason {
    let (analysis, slices) = (&context.analysis, &context.piece.slices);
    let at = context.frame_slices[frame];
    let beam = lagged_beam(analysis, slices, at, config.offers.offer_lag).unwrap_or(Ranking::EMPTY);
    match rank_in_beam(analysis, beam, at, (layer, label)) {
        Some(rank) => MissingReason::BelowCutoff(rank),
        None if context.gaps[analyst][frame].of(layer).is_some() => MissingReason::Unproducible,
        None => MissingReason::OutsideBeam(Absence::NeverHeld),
    }
}
