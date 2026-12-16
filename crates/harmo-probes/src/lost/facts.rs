//! The facts of the probe of readings that the search loses (step 1 of the listener-memory design): for
//! each alternative offered two quarter notes after a moment that no hypothesis holds two bars after it,
//! while the reading ranked first stays the same, the last interpretation so far that still held it, the
//! interpretations that outscored it then, and the facts a listener's memory would hold that favour one
//! or the other (see `memory_facts`). Unexplained alternatives that are lost are listed too, so that a fact
//! that would have kept good readings can be told from one that would have kept any reading.

use crate::memory_facts::{Facts, pair_facts};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Analysis, analyze};
use harmo::heard::{Heard, lagged_slice};
use harmo::offers::config::OfferConfig;
use harmo::offers::label_relation::label_relation;
use harmo::offers::offer::filter::OfferFilter;
use harmo::offers::offer::pool::OfferPool;
use harmo::theory::label::Label;
use harmo_bench::practical::Category;
use harmo_bench::runner::{BenchPiece, EvalConfig, offered_frames, slice_values_by_frame, top_frames};
use rayon::prelude::*;
use serde::Serialize;

/// How many of the distinct readings that outscored a lost reading's last holder are taken.
const OUTSCORER_LIMIT: usize = 8;

/// A lost reading's last holder beside one interpretation that outscored it.
#[derive(Serialize)]
pub struct LostPair {
    pub piece: String,
    pub time: f64,
    /// The frames of the slice, labelled by the main expert, where the reading was lost.
    pub frames: u64,
    /// The practical verdict of the lost reading.
    pub category: &'static str,
    /// The practical verdict of the reading that outscored it.
    pub first_category: &'static str,
    pub label: String,
    pub first: String,
    /// How the lost reading differs from the one that outscored it: in key, in chord, or both.
    pub differs_in: &'static str,
    /// How many quarter notes after the moment the reading was last held.
    pub held_for: f64,
    /// How far the last holder scored below the interpretation that outscored it then.
    pub gap: f32,
    /// The facts that favour the reading that outscored it (`above`) or the lost reading (`below`).
    pub facts: Facts,
}

/// A reading lost at a slice: the slice, the reading, its verdict, its frames and its first frame.
struct Lost {
    at: usize,
    label: Label,
    category: Category,
    frames: u64,
    frame: usize,
}

/// The best hypothesis that held a lost reading the last time any did, the last slice heard then, and the
/// best hypothesis of each other reading of the moment that scored above it, best first.
struct LastHolder {
    holder: KeyHypothesisId,
    heard_by: usize,
    above: Vec<(KeyHypothesisId, Label)>,
}

/// Lists, for every reading lost over every piece, its last holder beside the interpretations that
/// outscored it. The readings lost are those of `lost::probe`.
pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<LostPair> {
    pieces.par_iter().flat_map_iter(|piece| piece_pairs(piece, rules, config)).collect()
}

fn piece_pairs(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Vec<LostPair> {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let lost = lost_readings(&analysis, piece, config);
    let slices = &piece.slices;
    let holders: Vec<Option<LastHolder>> =
        lost.iter().map(|item| last_holder(&analysis, slices, item, config)).collect();
    let mut per_slice: Vec<Vec<Label>> = vec![Vec::new(); slices.len()];
    for (holding, item) in holders.iter().zip(&lost) {
        if let Some(holding) = holding {
            per_slice[item.at].extend(holding.above.iter().map(|(_, label)| *label));
        }
    }
    let count = piece.analyses[0].1.len();
    let experts = harmo_bench::practical::tally::PieceExperts::new(piece, config);
    let kinds = experts.offered_kinds(&harmo_bench::offered::contexts::Offer::alone(&slice_values_by_frame(
        slices, count, &per_slice,
    )));
    let mut taken = vec![0usize; slices.len()];
    let mut pairs = Vec::new();
    for (holding, item) in holders.into_iter().zip(&lost) {
        let Some(LastHolder { holder, heard_by: last, above }) = holding else { continue };
        let heard = Heard::through(&analysis, slices, item.at, last);
        let lost_path = heard.segments_of(holder);
        for (index, (outscorer, label)) in above.iter().enumerate() {
            let Some(kind) = kinds[item.frame].get(taken[item.at] + index) else { continue };
            let path = heard.segments_of(*outscorer);
            pairs.push(LostPair {
                piece: piece.id.clone(),
                time: slices[item.at].start,
                frames: item.frames,
                category: item.category.name(),
                first_category: kind.category().name(),
                label: name(&item.label),
                first: name(label),
                differs_in: label_relation(&item.label, label).0,
                held_for: slices[last].start - slices[item.at].start,
                gap: heard.score(*outscorer) - heard.score(holder),
                facts: pair_facts(heard.slices(), [&path, &lost_path], item.at),
            });
        }
        taken[item.at] += above.len();
    }
    pairs
}

/// Returns the alternatives offered at the first time that no hypothesis holds at the second, where the
/// reading ranked first is the same at both times, each with its verdict, per slice.
fn lost_readings(analysis: &Analysis, piece: &BenchPiece, config: &EvalConfig) -> Vec<Lost> {
    let count = top_frames(analysis, piece).len();
    let settled = config.settled();
    let held = EvalConfig {
        offers: OfferConfig {
            offer_count: usize::MAX,
            offer_margin: f32::INFINITY,
            offer_filter: OfferFilter::Off,
            ..settled.offers.clone()
        },
        ..settled.clone()
    };
    let early = offered_frames(analysis, piece, count, config);
    let late = offered_frames(analysis, piece, count, &settled);
    let held = offered_frames(analysis, piece, count, &held);
    let experts = harmo_bench::practical::tally::PieceExperts::new(piece, config);
    let early_verdicts = experts.offered_verdicts(&harmo_bench::offered::contexts::Offer::alone(&early));
    let frame_slices = harmo::score::frames::frame_slices(&piece.slices, count);
    let mut lost: Vec<Lost> = Vec::new();
    for frame in (0..count).filter(|&frame| experts.is_labelled(frame)) {
        if early[frame].is_empty() || early[frame].first() != late[frame].first() {
            continue;
        }
        let alternatives = early[frame].iter().zip(&early_verdicts[frame]).skip(1);
        for (label, verdict) in alternatives.filter(|(label, _)| !held[frame].contains(label)) {
            let at = frame_slices[frame];
            match lost.iter_mut().rev().take_while(|item| item.at == at).find(|item| item.label == *label) {
                Some(item) => item.frames += 1,
                None => {
                    let category = verdict.kind.category();
                    lost.push(Lost { at, label: *label, category, frames: 1, frame });
                }
            }
        }
    }
    lost
}

/// Returns the last holder of a lost reading, looking back from two bars after the moment.
fn last_holder(
    analysis: &Analysis,
    slices: &[harmo::score::slicing::Slice],
    item: &Lost,
    config: &EvalConfig,
) -> Option<LastHolder> {
    let (first, last) = (
        lagged_slice(slices, item.at, config.offers.offer_lag),
        lagged_slice(slices, item.at, config.offers.settled_lag),
    );
    (first..=last).rev().find_map(|heard_by| {
        let heard = Heard::through(analysis, slices, item.at, heard_by);
        let pool = OfferPool::heard(&heard)?;
        let mut above: Vec<(KeyHypothesisId, Label)> = Vec::new();
        for &hypothesis in &pool.hypotheses {
            let Some(reading) = heard.reading_at(hypothesis, item.at) else { continue };
            if reading == item.label {
                above.truncate(OUTSCORER_LIMIT);
                return Some(LastHolder { holder: hypothesis, heard_by, above });
            }
            if !above.iter().any(|(_, label)| *label == reading) {
                above.push((hypothesis, reading));
            }
        }
        None
    })
}

fn name(label: &Label) -> String {
    format!("{} in {}", label.figure(), label.key.name())
}
