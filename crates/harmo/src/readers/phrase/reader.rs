//! Applies the phrase reader to the reading ranked first at the end, with its cadences, which may use hindsight. The
//! readings held and heard at each moment are read by `listener`.

use super::alternatives::alternatives;
use super::candidates::{Candidate, candidates};
use super::division::{Division, Phrasing};
use super::findings::findings;
use super::melody::MelodyNote;
use super::repeats::{FirstEnding, first_endings, heard_previous};
use super::score::{WEIGHTS, ending_scores};
use super::{Evidence, PhraseEnding};
use crate::readers::cadence::Cadence;
use crate::score::slicing::Slice;

/// The music a phrase reader reads: the score's slices and its melody.
#[derive(Clone, Copy)]
pub struct Music<'a> {
    pub slices: &'a [Slice],
    pub melody: &'a [MelodyNote],
}

/// The phrase endings of the reading ranked first at the end, with the alternatives within `margin` of each.
pub fn phrases_top(
    music: &Music,
    cadences: &[Cadence],
    evidence: Evidence,
    margin: f32,
) -> Vec<PhraseEnding> {
    let read = Reading::new(music, cadences, evidence);
    let phrasing = read.phrasing();
    let division = phrasing.divide();
    let endings = phrasing.top_endings(&division);
    let others = alternatives(&phrasing, &endings, margin);
    let previous = heard_previous(phrasing.first_endings, phrasing.candidates, &endings);
    let ending = |(k, (&to, alternatives)): (usize, (&usize, Vec<_>))| {
        let from = previous[k].map(|j| endings[j]);
        let before = previous[k].map(|j| previous[j].map(|i| endings[i]));
        let slice = read.candidates[to].slice;
        PhraseEnding { slice, findings: findings(&phrasing, before, from, to), alternatives }
    };
    endings.iter().zip(others).enumerate().map(ending).collect()
}

/// The slices of the phrase endings of the reading ranked first at the end, without their findings, for measuring.
pub fn ending_slices_top(music: &Music, cadences: &[Cadence], evidence: Evidence) -> Vec<usize> {
    let read = Reading::new(music, cadences, evidence);
    let phrasing = read.phrasing();
    let division: Division = phrasing.divide();
    phrasing.top_endings(&division).into_iter().map(|index| read.candidates[index].slice).collect()
}

/// The candidates of a piece and the score of ending a phrase at each.
pub(super) struct Reading {
    pub(super) candidates: Vec<Candidate>,
    first_endings: Vec<FirstEnding>,
    endings: Vec<f32>,
    evidence: Evidence,
    end: f64,
}

impl Reading {
    pub(super) fn new(music: &Music, cadences: &[Cadence], evidence: Evidence) -> Reading {
        let candidates = candidates(music.slices, music.melody, cadences);
        let first_endings = first_endings(music.slices, &candidates);
        let endings = ending_scores(&candidates, evidence, &WEIGHTS);
        let end = music.slices.last().map_or(0.0, |slice| slice.start + slice.duration);
        Reading { candidates, first_endings, endings, evidence, end }
    }

    pub(super) fn phrasing(&self) -> Phrasing<'_> {
        Phrasing {
            candidates: &self.candidates,
            endings: &self.endings,
            evidence: self.evidence,
            weights: &WEIGHTS,
            end: self.end,
            first_endings: &self.first_endings,
            last: self.candidates.len().checked_sub(1),
        }
    }
}
