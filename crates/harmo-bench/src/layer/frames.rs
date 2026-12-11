//! The keys, chords and numerals offered at each frame one layer at a time,
//! as the beam stood a short time later.

use crate::runner::{BenchPiece, EvalConfig, slice_values_by_frame};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::search::Analysis;
use harmo::offers::layer::LayerOffers;
use harmo::offers::layer::heard::layer_offers_at;
use harmo::offers::offered::holders::reading_at;
use harmo::theory::label::Label;

/// Returns, for each frame,
/// the readings offered by layer from the beam a short time later (see `EvalConfig::offer_lag`),
/// ranked by the hypotheses' scores at that time.
pub fn layer_frames(
    analysis: &Analysis,
    piece: &BenchPiece,
    count: usize,
    config: &EvalConfig,
) -> Vec<LayerOffers> {
    let slices = &piece.slices;
    let per_slice: Vec<LayerOffers> =
        (0..slices.len()).map(|at| layer_offers_at(analysis, slices, at, &config.offers)).collect();
    slice_values_by_frame(slices, count, &per_slice)
}

/// Returns each hypothesis's value with its label of slice `at`.
pub(crate) fn held_readings(
    analysis: &Analysis,
    hypotheses: impl Iterator<Item = KeyHypothesisId>,
    at: usize,
    value: impl Fn(KeyHypothesisId) -> f32,
) -> Vec<(f32, Label)> {
    hypotheses.filter_map(|n| Some((value(n), reading_at(analysis, n, at)?))).collect()
}
