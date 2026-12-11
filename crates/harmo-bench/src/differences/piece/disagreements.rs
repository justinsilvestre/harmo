//! Classifies the frames where a piece's analysts disagree,
//! and checks, on the layer where they differ, why the engine does not offer both of their readings.

use crate::differences::disagreement_class::{DisagreementClass, classify_disagreement};
use crate::differences::missing_reading::{MissingReason, missing_reason};
use crate::differences::piece::context::PieceContext;
use crate::differences::piece::errors::describe;
use crate::differences::spans::{Span, group_spans};
use crate::differences::tally::class::ClassTally;
use crate::differences::tally::{Example, keep_longest};
use crate::layer::frames::layer_frames;
use crate::runner::{EvalConfig, offered_frames};
use harmo::offers::layer::LayerOffers;
use harmo::theory::label::Label;
use harmo::theory::label::matching::is_exact_match;
use std::collections::BTreeMap;

/// A disagreement frame: its class, the two analysts' labels and the reading ranked first at the end.
type DisagreementFrame = (DisagreementClass, Label, Label, Option<Label>);

/// The readings offered at each frame: the joint list of whole readings, and the readings offered by layer.
type FrameOffers<'a> = (&'a [Vec<Label>], &'a [LayerOffers]);

/// How the engine fared on one disagreement frame.
struct Outcome {
    top_matches_either: bool,
    both_offered: bool,
    missing: Vec<MissingReason>,
}

/// Tallies disagreement frames for every pair of analysts, as the benchmark counts them.
pub fn tally_disagreements(context: &PieceContext, config: &EvalConfig) -> BTreeMap<String, ClassTally> {
    let mut tallies: BTreeMap<String, ClassTally> = BTreeMap::new();
    let count = context.piece.analyses.len();
    if count < 2 {
        return tallies;
    }
    let (analysis, frames) = (&context.analysis, context.top.len());
    let joint = offered_frames(analysis, context.piece, frames, config);
    let by_layer = layer_frames(analysis, context.piece, frames, config);
    let pairs = (0..count).flat_map(|first| (first + 1..count).map(move |second| (first, second)));
    for pair in pairs {
        let scanned = scan_pair(context, pair, (&joint, &by_layer), config);
        for (_, (class, ..), outcome) in &scanned {
            let tally = tallies.entry(class.name().to_string()).or_default();
            tally.layer = class.layer().name().to_string();
            add_outcome(tally, outcome);
        }
        let records: Vec<_> = scanned.into_iter().map(|(frame, record, _)| (frame, record)).collect();
        add_examples(context, &records, &mut tallies);
    }
    tallies
}

fn scan_pair(
    context: &PieceContext,
    (first, second): (usize, usize),
    (joint, by_layer): FrameOffers,
    config: &EvalConfig,
) -> Vec<(usize, DisagreementFrame, Outcome)> {
    let analyses = &context.piece.analyses;
    let mut scanned = Vec::new();
    for frame in 0..context.top.len() {
        let (Some(a), Some(b)) = (analyses[first].1[frame], analyses[second].1[frame]) else {
            continue;
        };
        if is_exact_match(&a, &b) {
            continue;
        }
        let (top, class) = (context.top[frame], classify_disagreement(&a, &b));
        let layer = class.layer();
        let is_offered = |label: &Label| layer.is_offered((&joint[frame], &by_layer[frame]), label);
        let missing = [(first, a), (second, b)].into_iter().filter(|(_, label)| !is_offered(label));
        let outcome = Outcome {
            top_matches_either: top.is_some_and(|t| is_exact_match(&t, &a) || is_exact_match(&t, &b)),
            both_offered: is_offered(&a) && is_offered(&b),
            missing: missing
                .map(|(analyst, label)| missing_reason(context, (analyst, frame), (layer, &label), config))
                .collect(),
        };
        scanned.push((frame, (class, a, b, top), outcome));
    }
    scanned
}

fn add_outcome(tally: &mut ClassTally, outcome: &Outcome) {
    tally.frames += 1;
    tally.top_matches_either += outcome.top_matches_either as u64;
    tally.both_offered += outcome.both_offered as u64;
    for reason in &outcome.missing {
        match *reason {
            MissingReason::Unproducible => tally.missing_unproducible += 1,
            MissingReason::OutsideBeam(absence) => tally.add_absence(absence),
            MissingReason::BelowCutoff(place) => {
                tally.missing_below_cutoff += 1;
                tally.below_cutoff_rank += place.rank as u64;
                tally.below_cutoff_gap += place.shortfall as f64;
            }
        }
    }
}

fn add_examples(
    context: &PieceContext,
    records: &[(usize, DisagreementFrame)],
    tallies: &mut BTreeMap<String, ClassTally>,
) {
    for Span { start, frames, value: (class, a, b, top) } in group_spans(records) {
        let example = Example {
            piece: context.piece.id.clone(),
            measure: context.measure_of(start),
            frames: frames as u64,
            expert: format!("{} | {}", describe(Some(&a)), describe(Some(&b))),
            engine: describe(top.as_ref()),
        };
        keep_longest(&mut tallies.entry(class.name().to_string()).or_default().examples, &[example]);
    }
}
