//! A probe of how far below the best an interpretation so far can fall and still recover
//! (memory step 4): for each hypothesis in the beam after a slice, by how far its score falls below
//! the best, how often a hypothesis that descends from it, in the beam or beside it, lies within
//! the offer margin of the best two bars later, so that its way of hearing the music up to that slice
//! can still be offered then.

use harmo::engine::layers::Layers;
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::score::slicing::Slice;
use harmo_bench::runner::{BenchPiece, EvalConfig};
use rayon::prelude::*;
use std::collections::HashSet;

/// The width of each band of score gaps, in units of score.
pub const BAND: f32 = 0.5;
/// The number of bands; the last also holds every larger gap.
pub const BANDS: usize = 40;

/// For each band of score gaps, the hypotheses in it and those of them that recovered,
/// and for each rank in the beam (from 1), the sum of the gaps of the hypotheses at that rank and their number.
#[derive(Clone, Default)]
pub struct Recovery {
    pub held: Vec<u64>,
    pub recovered: Vec<u64>,
    pub rank_gaps: Vec<(f64, u64)>,
}

impl Recovery {
    fn new() -> Recovery {
        Recovery { held: vec![0; BANDS], recovered: vec![0; BANDS], rank_gaps: Vec::new() }
    }

    fn merge(mut self, other: Recovery) -> Recovery {
        for band in 0..BANDS {
            self.held[band] += other.held[band];
            self.recovered[band] += other.recovered[band];
        }
        if self.rank_gaps.len() < other.rank_gaps.len() {
            self.rank_gaps.resize(other.rank_gaps.len(), (0.0, 0));
        }
        for (mine, theirs) in self.rank_gaps.iter_mut().zip(other.rank_gaps) {
            *mine = (mine.0 + theirs.0, mine.1 + theirs.1);
        }
        self
    }
}

/// Counts recoveries over every piece, two bars being `EvalConfig::settled_lag` quarter notes
/// and the margin `EvalConfig::offer_margin`.
pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Recovery {
    let counts = pieces.par_iter().map(|piece| piece_recovery(piece, rules, config));
    counts.reduce(Recovery::new, Recovery::merge)
}

fn piece_recovery(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Recovery {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let layers = &analysis.layers;
    let mut counts = Recovery::new();
    for at in 0..piece.slices.len() {
        let later = settled_slice(&piece.slices, at, config.offers.settled_lag);
        let survivors = ancestors_within(layers, later, at, config.offers.offer_margin);
        let beam: Vec<KeyHypothesisId> =
            layers.key.ranking(at).expect("the slice is stored").iter().collect();
        let best = beam.first().map_or(0.0, |&id| layers.score(id));
        for (rank, &id) in beam.iter().enumerate() {
            let gap = best - layers.score(id);
            let band = ((gap / BAND) as usize).min(BANDS - 1);
            counts.held[band] += 1;
            counts.recovered[band] += survivors.contains(&id) as u64;
            if counts.rank_gaps.len() <= rank {
                counts.rank_gaps.resize(rank + 1, (0.0, 0));
            }
            counts.rank_gaps[rank] = (counts.rank_gaps[rank].0 + gap as f64, counts.rank_gaps[rank].1 + 1);
        }
    }
    counts
}

/// Returns the last slice that begins no more than `lag` quarter notes after slice `at` begins.
fn settled_slice(slices: &[Slice], at: usize, lag: f64) -> usize {
    let until = slices[at].start + lag;
    at + slices[at..].iter().skip(1).take_while(|slice| slice.start <= until).count()
}

/// Returns the hypotheses after slice `at` from which descends a hypothesis held after slice `later`,
/// in the beam or beside it at the other level of detail, whose score lies within `margin` of the beam's best.
fn ancestors_within(layers: &Layers, later: usize, at: usize, margin: f32) -> HashSet<KeyHypothesisId> {
    let beam = layers.key.ranking(later).expect("the slice is stored");
    let detail = layers.key.detail(later).expect("the slice is stored");
    let best = beam.iter().next().map_or(0.0, |id| layers.score(id));
    let within = beam.iter().chain(detail.iter()).filter(|&id| best - layers.score(id) <= margin);
    let back = |id: KeyHypothesisId| (0..later - at).fold(id, |id, _| layers.key.get(id).parent);
    within.map(back).collect()
}
