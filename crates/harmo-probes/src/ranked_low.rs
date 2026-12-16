//! A probe of expert readings that the search holds but ranks low (round 36): at each slice, for each
//! expert label that the readings offered leave out, the best hypothesis in the pool that reads the slice
//! so, how far it falls below the reading ranked first, and the rules that separate the two.

pub mod contrast;

use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::engine::trace::difference::RuleDifference;
use harmo::heard::Heard;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_holders;
use harmo::score::slicing::measure_at;
use harmo::theory::label::Label;
use harmo_bench::practical::Category;
use harmo_bench::practical::tally::PieceExperts;
use harmo_bench::runner::{BenchPiece, EvalConfig, slice_values_by_frame};
use rayon::prelude::*;
use serde::Serialize;

/// One expert label at one slice that the readings offered leave out.
#[derive(Serialize)]
pub struct RankedLowRecord {
    pub piece: String,
    pub measure: String,
    pub time: f64,
    /// The analysis that gives the label, 0 for the main expert.
    pub expert: usize,
    /// The frames of the slice that the expert labels so.
    pub frames: u64,
    pub label: String,
    pub first: String,
    /// Whether some reading offered is acceptable at these frames (right, written differently or defensible).
    pub offered_acceptable: bool,
    /// The best verdict among the readings offered at the first of these frames.
    pub offered_best: Category,
    /// Whether some hypothesis of the pool reads the slice as the expert does.
    pub held: bool,
    /// The holder's place among the distinct readings of the pool, the first being 0.
    pub rank: usize,
    /// How far the holder scores below the best of the beam.
    pub gap: f32,
    /// When the two hypotheses' readings parted, in quarter notes.
    pub parted: Option<f64>,
    /// The rules that separate the reading ranked first from the holder, positive where they favour the first.
    pub rules: Vec<RuleDifference>,
}

/// A slice, the index of an analysis and that analysis's label there.
type Place = (usize, usize, Label);

pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<RankedLowRecord> {
    pieces.par_iter().flat_map_iter(|piece| probe_piece(piece, rules, config)).collect()
}

fn probe_piece(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Vec<RankedLowRecord> {
    crate::expert_context::install(piece);
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let slices = &piece.slices;
    let count = piece.analyses[0].1.len();
    let offered_per_slice: Vec<Vec<Label>> = (0..slices.len())
        .map(|at| {
            let heard = Heard::at(&analysis, slices, at, config.offers.offer_lag);
            OfferPool::heard(&heard).map_or(vec![], |pool| {
                offered_holders(&heard, &pool, &config.offers).into_iter().map(|(_, l)| l).collect()
            })
        })
        .collect();
    let offered = slice_values_by_frame(slices, count, &offered_per_slice);
    let experts = PieceExperts::new(piece, config);
    let kinds = experts.offered_kinds(&harmo_bench::offered::contexts::Offer::alone(&offered));
    let frame_slices = harmo::score::frames::frame_slices(slices, count);
    // (slice, expert, label) -> (frames, the best verdict among the readings offered at its first frame)
    let mut tally: Vec<(Place, (u64, Category))> = Vec::new();
    for frame in (0..count).filter(|&frame| experts.is_labelled(frame)) {
        let at = frame_slices[frame];
        let best = kinds[frame].iter().map(|kind| kind.category()).min().unwrap_or(Category::Unexplained);
        for (index, (_, labels)) in piece.analyses.iter().enumerate() {
            let Some(label) = labels.get(frame).copied().flatten() else { continue };
            if offered[frame].contains(&label) {
                continue;
            }
            let key = (at, index, label);
            match tally.iter_mut().rev().take_while(|(k, _)| k.0 == at).find(|(k, _)| *k == key) {
                Some((_, entry)) => entry.0 += 1,
                None => tally.push((key, (1, best))),
            }
        }
    }
    let mut records = Vec::new();
    for ((at, expert, label), (frames, best)) in tally {
        let heard = Heard::at(&analysis, slices, at, config.offers.offer_lag);
        let Some(pool) = OfferPool::heard(&heard) else { continue };
        let first = pool.hypotheses[0];
        let first_label = heard.reading_at(first, at);
        let (holder, rank) = holder_of(&heard, &pool, &label, at);
        let time = slices[at].start;
        let measures = &piece.measures;
        let mut record = RankedLowRecord {
            piece: piece.id.clone(),
            measure: measures.get(measure_at(measures, time)).map_or("?".into(), |m| m.number.clone()),
            time,
            expert,
            frames,
            label: name(&label),
            first: first_label.as_ref().map_or("-".into(), name),
            offered_acceptable: best.is_acceptable(),
            offered_best: best,
            held: holder.is_some(),
            rank,
            gap: f32::NAN,
            parted: None,
            rules: vec![],
        };
        if let Some(holder) = holder {
            record.gap = pool.best - heard.score(holder);
            let (rules_apart, parted) = heard.trace_difference(rules, (first, holder));
            record.rules = rules_apart;
            record.parted = parted;
        }
        records.push(record);
    }
    records
}

/// Returns the best hypothesis of the pool that reads slice `at` as `label`, and the place of its reading
/// among the pool's distinct readings.
fn holder_of(heard: &Heard, pool: &OfferPool, label: &Label, at: usize) -> (Option<KeyHypothesisId>, usize) {
    let mut seen: Vec<Label> = Vec::new();
    for &hypothesis in &pool.hypotheses {
        let Some(reading) = heard.reading_at(hypothesis, at) else { continue };
        if reading == *label {
            return (Some(hypothesis), seen.len());
        }
        if !seen.contains(&reading) {
            seen.push(reading);
        }
    }
    (None, seen.len())
}

fn name(label: &Label) -> String {
    format!("{} in {}", label.figure(), label.key.name())
}
