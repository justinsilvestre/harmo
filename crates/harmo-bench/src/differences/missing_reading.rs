//! Explains why the engine does not offer an analyst's reading of one layer:
//! the key, the chord or the whole reading.

use super::beam::absence::{Absence, find_pruning};
use super::layer::rank::{LayerRank, rank_in_beam};
use super::piece::context::PieceContext;
use crate::offer::layer::OfferLayer;
use crate::runner::EvalConfig;
use harmo::engine::layers::ranking::Ranking;
use harmo::engine::search::candidate_cut::CandidateCut;
use harmo::heard::lagged_slice;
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
        None => {
            let until = lagged_slice(slices, at, config.offers.offer_lag);
            let pruning = find_pruning(analysis, slices, (at, until), |held| layer.is_same(held, label));
            let cut = context.analysis.candidate_cuts.get(at);
            MissingReason::OutsideBeam(pruning.unwrap_or_else(|| unheld_absence(cut, (layer, label))))
        }
    }
}

/// Tells a reading that no hypothesis held and that the limit on candidates dropped at the frame's slice,
/// as `cut` records it, from one that it did not drop there.
fn unheld_absence(cut: Option<&CandidateCut>, (layer, label): (OfferLayer, &Label)) -> Absence {
    if cut.is_some_and(|cut| cut.drops(|reading| layer.is_proposal_of(label, reading))) {
        Absence::CutAtProposal
    } else {
        Absence::NeverHeld
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmo::engine::model::{Function, Reading};
    use harmo::pitch::tpc_from_name;
    use harmo::theory::chord::{Chord, Quality};
    use harmo::theory::key::Key;

    fn reading(key: &str, root: &str) -> Reading {
        let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
        Reading { chord, function: Function::diatonic(Key::parse(key, "major").unwrap()) }
    }

    fn label(key: &str, root: &str) -> Label {
        let reading = reading(key, root);
        Label::new(reading.function.key, None, reading.chord, reading.chord.root)
    }

    /// A cut that kept V in C and dropped I in G.
    fn cut() -> CandidateCut {
        CandidateCut { kept: vec![reading("C", "G")], dropped: vec![reading("G", "G")] }
    }

    #[test]
    fn a_key_only_dropped_readings_hold_was_cut_at_proposal() {
        let absence = unheld_absence(Some(&cut()), (OfferLayer::Key, &label("G", "D")));
        assert_eq!(absence, Absence::CutAtProposal);
    }

    #[test]
    fn a_chord_that_a_kept_reading_holds_was_never_held_rather_than_cut() {
        let absence = unheld_absence(Some(&cut()), (OfferLayer::Chord, &label("G", "G")));
        assert_eq!(absence, Absence::NeverHeld);
    }

    #[test]
    fn a_whole_reading_that_was_dropped_was_cut_at_proposal() {
        let absence = unheld_absence(Some(&cut()), (OfferLayer::Joint, &label("G", "G")));
        assert_eq!(absence, Absence::CutAtProposal);
    }

    #[test]
    fn a_reading_without_a_recorded_cut_was_never_held() {
        assert_eq!(unheld_absence(None, (OfferLayer::Joint, &label("G", "G"))), Absence::NeverHeld);
    }
}
