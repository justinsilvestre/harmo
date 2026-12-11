//! Looks in the beam for the analyst's chord at a frame under a missed chord (see `missed_chord`):
//! whether a hypothesis holds it, how far it falls behind, why it is missing if it is,
//! whether the beam holds a chord boundary at the analyst's onset at all,
//! and which rules hold the analyst's chord behind the best hypothesis.

use crate::differences::layer::rank::{LayerRank, held_readings, rank_among, rank_by};
use crate::differences::missed_chord::ONSET_REACH;
use crate::differences::missing_reading::{MissingReason, missing_reason};
use crate::differences::piece::context::PieceContext;
use crate::offer::layer::OfferLayer;
use crate::runner::EvalConfig;
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::trace::difference::{RuleDifference, trace_difference};
use harmo::heard::lagged_slice;
use harmo::offers::layer::ChordName;
use harmo::offers::layer::heard::layer_offers_at;
use harmo::offers::offered::holders::reading_at;
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;

/// What one beam holds of the analyst's chord at a frame.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct BeamHold {
    /// The analyst's chord (root, quality and inversion) among the beam's distinct chords.
    pub chord: Option<LayerRank>,
    /// The analyst's root among the beam's distinct roots.
    pub root: Option<LayerRank>,
    /// Whether a chord hypothesis kept at the slice begins a segment within a sixteenth of the onset.
    pub chord_boundary: bool,
}

/// What the beams hold of the analyst's chord at one frame under a missed chord.
#[derive(Clone, Debug)]
pub struct BeamFinding {
    /// In the beam two quarter notes later, from which readings are offered.
    pub offer: BeamHold,
    /// In the beam at the frame's own slice.
    pub own: BeamHold,
    /// Whether the analyst's chord is among the chords offered by layer.
    pub offered: bool,
    /// Why the analyst's chord is missing from the offer beam, if it is.
    pub absence: Option<MissingReason>,
    /// Each rule's share of the gap between the offer beam's best hypothesis and its best one
    /// holding the analyst's chord, when that chord is held but not by the best.
    pub evidence: Vec<RuleDifference>,
}

/// Examines the beams at `frame`, under a missed chord whose analyst label begins at frame `onset`.
pub fn examine_frame(
    context: &PieceContext,
    (frame, onset): (usize, usize),
    rules: &RuleSet,
    config: &EvalConfig,
) -> BeamFinding {
    let label = context.main_frames()[frame].expect("a missed chord's frames are labeled");
    let (slices, at) = (&context.piece.slices, context.frame_slices[frame]);
    let onset_time = onset as f64 * harmo::score::frames::FRAME;
    let offer_slice = lagged_slice(slices, at, config.offers.offer_lag);
    let hold = |slice: usize| beam_hold(context, (slice, at), &label, onset_time);
    let (offer, own) = (hold(offer_slice), hold(at));
    let absence = match missing_reason(context, (0, frame), (OfferLayer::Chord, &label), config) {
        MissingReason::BelowCutoff(_) => None,
        reason => Some(reason),
    };
    let is_behind = offer.chord.is_some_and(|rank| rank.rank > 1);
    let evidence = if is_behind { chord_evidence(context, (offer_slice, at), &label, rules) } else { vec![] };
    let offered_chords = layer_offers_at(&context.analysis, slices, at, &config.offers).chords;
    let offered = offered_chords.contains(&ChordName::of(&label));
    BeamFinding { offer, own, offered, absence, evidence }
}

/// Reads what the beam after slice `beam_at` holds for slice `at`.
fn beam_hold(context: &PieceContext, (beam_at, at): (usize, usize), label: &Label, onset: f64) -> BeamHold {
    let (analysis, slices) = (&context.analysis, &context.piece.slices);
    let Some(beam) = analysis.layers.key.ranking(beam_at) else {
        return BeamHold::default();
    };
    let held = held_readings(analysis, beam, at);
    let layers = &analysis.layers;
    let near = |starts: &mut dyn Iterator<Item = usize>| has_boundary_near(starts, slices, onset);
    let chords = layers.chord.ranking(beam_at).into_iter().flat_map(|r| r.iter());
    let chord_start = |last| layers.chord.get(last).unit.start as usize;
    BeamHold {
        chord: rank_among(&held, OfferLayer::Chord, label),
        root: rank_by(&held, |a, b| a.root == b.root, label),
        chord_boundary: chords.into_iter().any(|h| near(&mut layers.chord.path_back(h).map(chord_start))),
    }
}

/// Reports whether a segment begins within a sixteenth of `onset`,
/// given the start slices of a hypothesis's segments, latest first.
pub fn has_boundary_near(starts: &mut dyn Iterator<Item = usize>, slices: &[Slice], onset: f64) -> bool {
    let reach = ONSET_REACH + 1e-6;
    starts
        .map(|start| slices[start].start)
        .take_while(|&time| time >= onset - reach)
        .any(|time| time <= onset + reach)
}

/// Splits the gap between the best hypothesis of the beam after `beam_at`
/// and the best one giving slice `at` the analyst's chord into each rule's share.
fn chord_evidence(
    context: &PieceContext,
    (beam_at, at): (usize, usize),
    label: &Label,
    rules: &RuleSet,
) -> Vec<RuleDifference> {
    let analysis = &context.analysis;
    let Some(beam) = analysis.layers.key.ranking(beam_at) else {
        return vec![];
    };
    let holds = |h: &KeyHypothesisId| {
        reading_at(analysis, *h, at).is_some_and(|r| OfferLayer::Chord.is_same(&r, label))
    };
    let (Some(best), Some(holder)) = (beam.first(), beam.iter().find(holds)) else {
        return vec![];
    };
    trace_difference(analysis, &context.piece.slices, rules, (best, holder)).0
}
