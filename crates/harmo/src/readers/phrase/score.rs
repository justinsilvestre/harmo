//! Scores phrase endings and the phrases they close. Scores are in units of the length rule's penalty:
//! a phrase half or twice the typical length costs one. Each score marks the score guard
//! (`engine::unscored`), so that the listener path fails if it reads these weights.

use super::Evidence;
use super::candidates::Candidate;
use crate::readers::cadence::CadenceKind;

/// The weights of the phrase rules. No source gives values; they were chosen on `tune`
/// by the F1 of the phrase endings, the harmonic mean of precision and recall.
#[derive(Clone, Copy, Debug)]
pub struct Weights {
    /// `phrase.cadence`, for an authentic or half cadence.
    pub cadence: f32,
    /// `phrase.cadence`, for a deceptive cadence, which more often extends a phrase than ends it.
    pub deceptive: f32,
    pub fermata: f32,
    /// `phrase.gap`, per unit of gap above or below `gap_threshold`.
    pub gap: f32,
    pub gap_threshold: f32,
    pub length: f32,
    /// The typical phrase length, in quarter notes.
    pub typical_length: f32,
    pub parallelism: f32,
}

pub const WEIGHTS: Weights = Weights {
    cadence: 3.0,
    deceptive: 1.0,
    fermata: 3.0,
    gap: 0.25,
    gap_threshold: 4.0,
    length: 0.75,
    typical_length: 16.0,
    parallelism: 0.5,
};

/// `phrase.piece_end`: large enough that the last note always ends a phrase.
pub const PIECE_END: f32 = 100.0;

/// The shortest phrase length the length rule measures, in quarter notes, so that a phrase of
/// one short note is penalized but not without limit.
const SHORTEST: f32 = 0.25;

/// Returns the score of ending a phrase at each candidate, from the evidence there alone.
pub fn ending_scores(candidates: &[Candidate], evidence: Evidence, weights: &Weights) -> Vec<f32> {
    let last = candidates.len().saturating_sub(1);
    let score =
        |(index, candidate): (usize, &Candidate)| ending_score(candidate, index == last, evidence, weights);
    candidates.iter().enumerate().map(score).collect()
}

/// The score of ending a phrase at one candidate, which ends the piece when `is_last`.
pub fn ending_score(candidate: &Candidate, is_last: bool, evidence: Evidence, weights: &Weights) -> f32 {
    crate::engine::unscored::touched("phrase ending score");
    let cadence = cadence_score(candidate, evidence, weights);
    let fermata = if evidence.fermatas && candidate.fermata_end.is_some() { weights.fermata } else { 0.0 };
    let piece_end = if is_last { PIECE_END } else { 0.0 };
    cadence + fermata + piece_end + gap_score(candidate, evidence, weights)
}

/// `phrase.cadence`: the score of the cadence that arrives at the candidate, if any.
pub fn cadence_score(candidate: &Candidate, evidence: Evidence, weights: &Weights) -> f32 {
    crate::engine::unscored::touched("phrase cadence score");
    candidate.cadence.filter(|_| evidence.cadences).map_or(0.0, |c| match c.kind {
        CadenceKind::Deceptive => weights.deceptive,
        _ => weights.cadence,
    })
}

/// `phrase.gap`: positive for a gap larger than the threshold, negative for a smaller one.
/// A candidate where no melody note begins counts as no gap.
pub fn gap_score(candidate: &Candidate, evidence: Evidence, weights: &Weights) -> f32 {
    crate::engine::unscored::touched("phrase gap score");
    if !evidence.gaps {
        return 0.0;
    }
    let gap = candidate.gap.map_or(0.0, |g| g.score() as f32);
    weights.gap * (gap - weights.gap_threshold)
}

/// `phrase.length`: the penalty, as a negative score, for a phrase of `length` quarter notes.
pub fn length_score(length: f64, weights: &Weights) -> f32 {
    crate::engine::unscored::touched("phrase length score");
    let ratio = (length as f32).max(SHORTEST) / weights.typical_length;
    -weights.length * ratio.log2().abs()
}

/// `phrase.length` for a phrase not yet ended: the penalty only for having grown longer than typical.
pub fn open_length_score(length: f64, weights: &Weights) -> f32 {
    crate::engine::unscored::touched("phrase length score");
    let ratio = (length as f32).max(SHORTEST) / weights.typical_length;
    -weights.length * ratio.log2().max(0.0)
}

/// `phrase.parallelism`: the penalty, as a negative score, when two successive phrases begin at different
/// distances before the next barline.
pub fn parallelism_score(start: &Candidate, previous_start: &Candidate, weights: &Weights) -> f32 {
    crate::engine::unscored::touched("phrase parallelism score");
    let is_parallel = (start.before_barline - previous_start.before_barline).abs() < 1e-6;
    if is_parallel { 0.0 } else { -weights.parallelism }
}
