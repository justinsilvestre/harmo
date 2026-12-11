//! Ranks an analyst's reading among the distinct readings that the beam holds for a slice,
//! one layer at a time.

use crate::offer::layer::OfferLayer;
use harmo::engine::layers::ranking::Ranking;
use harmo::engine::model::Function;
use harmo::engine::search::Analysis;
use harmo::offers::offered::holders::reading_at;
use harmo::theory::label::Label;

/// A reading's place among the distinct readings that the beam holds for a slice.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LayerRank {
    /// 1 for the reading of the best hypothesis.
    pub rank: usize,
    /// The best hypothesis's score minus the best score of a hypothesis holding the reading.
    pub shortfall: f32,
}

/// Ranks `label` among the distinct readings of `layer` that the hypotheses of `beam` give slice `at`,
/// or returns `None` if none of them gives it the label's reading.
pub fn rank_in_beam(
    analysis: &Analysis,
    beam: Ranking<Function>,
    at: usize,
    (layer, label): (OfferLayer, &Label),
) -> Option<LayerRank> {
    rank_among(&held_readings(analysis, beam, at), layer, label)
}

/// Returns the score of each hypothesis of `beam`, best first, with the reading it gives slice `at`.
pub fn held_readings(analysis: &Analysis, beam: Ranking<Function>, at: usize) -> Vec<(f32, Label)> {
    let scored = |h| Some((analysis.layers.score(h), reading_at(analysis, h, at)?));
    beam.iter().filter_map(scored).collect()
}

/// Ranks `label` among the distinct readings of `layer` in `held`,
/// a list of scores with the reading of their hypotheses, best first,
/// so that each reading is ranked by the best score that holds it.
pub fn rank_among(held: &[(f32, Label)], layer: OfferLayer, label: &Label) -> Option<LayerRank> {
    rank_by(held, layer.same_reading(), label)
}

/// Ranks `label` as `rank_among` does, among the readings that `is_same` tells apart.
pub fn rank_by(
    held: &[(f32, Label)],
    is_same: impl Fn(&Label, &Label) -> bool,
    label: &Label,
) -> Option<LayerRank> {
    let best = held.first()?.0;
    let mut distinct: Vec<&Label> = Vec::new();
    for (score, reading) in held {
        if is_same(reading, label) {
            return Some(LayerRank { rank: distinct.len() + 1, shortfall: best - score });
        }
        if !distinct.iter().any(|seen| is_same(seen, reading)) {
            distinct.push(reading);
        }
    }
    None
}
