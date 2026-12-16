//! The contrast of the probe of readings ranked low (round 36): every reading that the search holds for a
//! slice but does not offer within the offer margin, up to a number of them, with its practical verdict and the rules that separate
//! it from the reading ranked first, so that the rules that push acceptable readings down can be told
//! from those that push down unexplained ones as much. Each reading also gives the facts a listener's memory
//! would hold that favour it or the reading ranked first.

use crate::memory_facts::{Facts, pair_facts};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::engine::trace::difference::RuleDifference;
use harmo::heard::Heard;
use harmo::offers::label_relation::label_relation;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_holders;
use harmo::theory::label::Label;
use harmo_bench::practical::tally::PieceExperts;
use harmo_bench::runner::{BenchPiece, EvalConfig, slice_values_by_frame};
use rayon::prelude::*;
use serde::Serialize;

/// How many readings held but not offered are taken at each slice.
const HELD_LIMIT: usize = 4;

/// One reading held for a slice but not offered.
#[derive(Serialize)]
pub struct HeldRecord {
    pub piece: String,
    pub time: f64,
    /// The frames of the slice that the main expert labels.
    pub frames: u64,
    /// The place of the reading among the distinct readings of the pool, the first being 0.
    pub rank: usize,
    /// Whether the reading is offered all the same, beyond the offer margin, as a reading in a related key.
    pub offered: bool,
    pub category: &'static str,
    /// The practical verdict of the reading ranked first at the same frames.
    pub first_category: &'static str,
    pub gap: f32,
    pub label: String,
    pub first: String,
    /// How the reading differs from the reading ranked first: in key, in chord, or both, and how.
    pub differs_in: &'static str,
    pub relation: &'static str,
    pub rules: Vec<RuleDifference>,
    /// The gap the reading would have under a trial rule set (`--form`), for the same two hypotheses:
    /// the gap less the rules' differences under the engine's rules plus those under the trial's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form_gap: Option<f32>,
    /// The facts a listener's memory would hold that favour the reading ranked first (`above`) or this
    /// reading (`below`), by name (see `memory_facts`).
    pub facts: Facts,
}

/// Lists the readings held but not offered. With `form`, a trial rule set, each record also gives the gap the
/// reading would have under it, so that a trial can be judged by the readings it would lift into the offer
/// before it is benched.
pub fn probe(
    pieces: &[BenchPiece],
    rules: &RuleSet,
    form: Option<&RuleSet>,
    config: &EvalConfig,
) -> Vec<HeldRecord> {
    pieces.par_iter().flat_map_iter(|piece| probe_piece(piece, rules, form, config)).collect()
}

fn probe_piece(
    piece: &BenchPiece,
    rules: &RuleSet,
    form: Option<&RuleSet>,
    config: &EvalConfig,
) -> Vec<HeldRecord> {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let slices = &piece.slices;
    let count = piece.analyses[0].1.len();
    let held: Vec<Vec<HeldReading>> = (0..slices.len())
        .map(|at| {
            let heard = Heard::at(&analysis, slices, at, config.offers.offer_lag);
            OfferPool::heard(&heard).map_or(vec![], |pool| held_not_offered(&heard, &pool, config))
        })
        .collect();
    let labels: Vec<Vec<Label>> = held.iter().map(|h| h.iter().map(|r| r.label).collect()).collect();
    let by_frame = slice_values_by_frame(slices, count, &labels);
    let experts = PieceExperts::new(piece, config);
    let kinds = experts.offered_kinds(&harmo_bench::offered::contexts::Offer::alone(&by_frame));
    let firsts: Vec<Vec<Label>> = (0..slices.len())
        .map(|at| {
            let heard = Heard::at(&analysis, slices, at, config.offers.offer_lag);
            let first = OfferPool::heard(&heard).map(|pool| pool.hypotheses[0]);
            first.and_then(|f| heard.reading_at(f, at)).into_iter().collect()
        })
        .collect();
    let first_kinds = experts.offered_kinds(&harmo_bench::offered::contexts::Offer::alone(
        &slice_values_by_frame(slices, count, &firsts),
    ));
    let frame_slices = harmo::score::frames::frame_slices(slices, count);
    let mut frames = vec![0u64; slices.len()];
    let mut first_frame = vec![usize::MAX; slices.len()];
    for frame in (0..count).filter(|&frame| experts.is_labelled(frame)) {
        let at = frame_slices[frame];
        frames[at] += 1;
        first_frame[at] = first_frame[at].min(frame);
    }
    let mut records = Vec::new();
    for at in (0..slices.len()).filter(|&at| frames[at] > 0) {
        let heard = Heard::at(&analysis, slices, at, config.offers.offer_lag);
        let Some(pool) = OfferPool::heard(&heard) else { continue };
        let first = pool.hypotheses[0];
        let first_reading = heard.reading_at(first, at);
        let first_label = first_reading.as_ref().map_or("-".into(), name);
        for (index, HeldReading { holder, label, rank, offered }) in held[at].iter().enumerate() {
            let Some(kind) = kinds[first_frame[at]].get(index) else { continue };
            let Some(first_kind) = first_kinds[first_frame[at]].first() else { continue };
            let (rules_apart, _) = heard.trace_difference(rules, (first, *holder));
            let gap = pool.best - heard.score(*holder);
            let form_gap = form.map(|form| {
                let (form_apart, _) = heard.trace_difference(form, (first, *holder));
                let total =
                    |differences: &[RuleDifference]| differences.iter().map(|d| d.amount).sum::<f32>();
                gap - total(&rules_apart) + total(&form_apart)
            });
            let paths = [heard.segments_of(first), heard.segments_of(*holder)];
            let facts = pair_facts(heard.slices(), [&paths[0], &paths[1]], at);
            let (differs_in, relation) =
                first_reading.as_ref().map_or(("-", "-"), |first| label_relation(label, first));
            records.push(HeldRecord {
                piece: piece.id.clone(),
                time: slices[at].start,
                frames: frames[at],
                rank: *rank,
                offered: *offered,
                category: kind.category().name(),
                first_category: first_kind.category().name(),
                gap,
                label: name(label),
                first: first_label.clone(),
                differs_in,
                relation,
                rules: rules_apart,
                form_gap,
                facts,
            });
        }
    }
    records
}

/// A distinct reading of a slice that the pool holds and does not offer within the offer margin.
struct HeldReading {
    /// The best hypothesis holding the reading.
    holder: KeyHypothesisId,
    label: Label,
    /// The reading's place among the pool's distinct readings, the first being 0.
    rank: usize,
    /// Whether the reading is offered beyond the margin, as a reading in a related key.
    offered: bool,
}

/// Returns up to `HELD_LIMIT` distinct readings of the slice heard now that the pool holds and does not offer
/// within the offer margin, best first. A reading offered beyond the margin, in a related key, is among them,
/// so that readings held beside the first are listed alike whether or not that rule offers them.
fn held_not_offered(heard: &Heard, pool: &OfferPool, config: &EvalConfig) -> Vec<HeldReading> {
    let offered = offered_holders(heard, pool, &config.offers);
    let is_within =
        |hypothesis: KeyHypothesisId| pool.best - heard.score(hypothesis) <= config.offers.offer_margin;
    let within: Vec<Label> = offered.iter().filter(|(n, _)| is_within(*n)).map(|(_, l)| *l).collect();
    let mut seen: Vec<Label> = Vec::new();
    let mut held = Vec::new();
    for &hypothesis in &pool.hypotheses {
        let Some(label) = heard.reading_at(hypothesis, heard.now()) else { continue };
        if seen.contains(&label) {
            continue;
        }
        seen.push(label);
        if !within.contains(&label) {
            let offered = offered.iter().any(|(_, l)| *l == label);
            held.push(HeldReading { holder: hypothesis, label, rank: seen.len() - 1, offered });
            if held.len() == HELD_LIMIT {
                break;
            }
        }
    }
    held
}

fn name(label: &Label) -> String {
    format!("{} in {}", label.figure(), label.key.name())
}
