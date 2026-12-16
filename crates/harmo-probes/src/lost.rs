//! A probe of acceptable readings that the search loses (round 35): between the readings offered
//! two quarter notes after a moment and those offered two bars after it, how often an acceptable
//! alternative drops out while the reading ranked first stays the same, and how often it then
//! drops out of the search altogether, so that no hypothesis held two bars on reads the moment so.

pub mod causes;
pub mod facts;

use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::offers::offer::filter::OfferFilter;
use harmo::theory::label::Label;
use harmo_bench::practical::tally::{OfferedVerdict, PieceExperts};
use harmo_bench::runner::{BenchPiece, EvalConfig, offered_frames, top_frames};
use rayon::prelude::*;
use serde::Serialize;

/// Frames that the main expert labels, counted over pieces.
#[derive(Clone, Copy, Default, Serialize)]
pub struct LostCounts {
    pub frames: u64,
    /// Frames where the reading ranked first is the same at both times, and an acceptable alternative
    /// offered at the first time is not offered at the second.
    pub lost: u64,
    /// Of those, the frames where no such alternative is held by any hypothesis at the second time,
    /// whatever its score, beside the beam or in it.
    pub absent: u64,
    /// Frames where no hypothesis held at the second time reads the moment acceptably.
    pub none_held: u64,
    /// Frames where no reading offered at the first time is acceptable.
    pub none_offered_early: u64,
}

impl LostCounts {
    fn merge(mut self, other: LostCounts) -> LostCounts {
        self.frames += other.frames;
        self.lost += other.lost;
        self.absent += other.absent;
        self.none_held += other.none_held;
        self.none_offered_early += other.none_offered_early;
        self
    }
}

/// Counts the readings lost over every piece. The first time is `EvalConfig::offer_lag` after each moment,
/// the second `EvalConfig::settled_lag`.
pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> LostCounts {
    let counts = pieces.par_iter().map(|piece| piece_counts(piece, rules, config));
    counts.reduce(LostCounts::default, LostCounts::merge)
}

fn piece_counts(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> LostCounts {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let count = top_frames(&analysis, piece).len();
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
    let early = offered_frames(&analysis, piece, count, config);
    let late = offered_frames(&analysis, piece, count, &settled);
    let held = offered_frames(&analysis, piece, count, &held);
    let experts = PieceExperts::new(piece, config);
    let (early_verdicts, held_verdicts) = (
        experts.offered_verdicts(&harmo_bench::offered::contexts::Offer::alone(&early)),
        experts.offered_verdicts(&harmo_bench::offered::contexts::Offer::alone(&held)),
    );
    let mut counts = LostCounts::default();
    for frame in (0..count).filter(|&frame| experts.is_labelled(frame)) {
        counts.frames += 1;
        counts.none_held += !held_verdicts[frame].iter().any(is_acceptable) as u64;
        counts.none_offered_early += !early_verdicts[frame].iter().any(is_acceptable) as u64;
        if early[frame].is_empty() || early[frame].first() != late[frame].first() {
            continue;
        }
        let alternatives = early[frame].iter().zip(&early_verdicts[frame]).skip(1);
        let gone: Vec<&Label> = alternatives
            .filter(|(label, verdict)| is_acceptable(verdict) && !late[frame].contains(label))
            .map(|(label, _)| label)
            .collect();
        if !gone.is_empty() {
            counts.lost += 1;
            counts.absent += gone.iter().all(|label| !held[frame].contains(label)) as u64;
        }
    }
    counts
}

fn is_acceptable(verdict: &OfferedVerdict) -> bool {
    verdict.kind.category().is_acceptable()
}
