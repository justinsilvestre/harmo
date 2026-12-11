//! The phrases a listener hears across a repeat with first and later endings (`phrase.later_ending`).
//!
//! In performance a later ending follows the repeated music in place of the first ending, so the phrase
//! that the later ending closes began where the phrase closed in the first ending began. The reader
//! measures that phrase from there, leaving out the first ending, and keeps the first ending's own
//! endings as they were heard before the repeat.

use super::candidates::Candidate;
use crate::score::slicing::Slice;
use std::ops::Range;

/// A first ending that a later ending replaces.
#[derive(Clone, Debug, PartialEq)]
pub struct FirstEnding {
    /// The candidates that lie in the first ending.
    pub candidates: Range<usize>,
    /// When the first ending begins.
    pub start: f64,
    /// When the later ending begins.
    pub later: f64,
}

impl FirstEnding {
    /// Returns whether the listener at `time` has heard the later ending begin.
    pub fn is_replaced_at(&self, time: f64) -> bool {
        self.later <= time + 1e-6
    }

    /// The last moment at which the listener hears the first ending as what follows the music before it,
    /// just before the later ending begins.
    pub fn last_moment(&self) -> f64 {
        self.later - 1e-3
    }
}

/// Returns the first endings of the piece, one for each later ending, in the candidates' terms.
pub fn first_endings(slices: &[Slice], candidates: &[Candidate]) -> Vec<FirstEnding> {
    let index = |slice: usize| candidates.partition_point(|c| c.slice < slice);
    let marked = slices.iter().enumerate();
    let ending = |(at, slice): (usize, &Slice)| {
        let first = slice.replaces_ending?;
        let start = slices[first].start;
        Some(FirstEnding { candidates: index(first)..index(at), start, later: slice.start })
    };
    marked.filter_map(ending).collect()
}

/// Returns whether the listener at `time` has heard the ending at candidate `index` replaced by a later
/// ending, so that no phrase heard then begins after it.
pub fn is_replaced(first_endings: &[FirstEnding], index: usize, time: f64) -> bool {
    let replaces = |ending: &&FirstEnding| ending.is_replaced_at(time) && ending.candidates.contains(&index);
    first_endings.iter().any(|ending| replaces(&ending))
}

/// Returns the time the listener hears from `from` to `time`: without the first endings between them that
/// a later ending has replaced by `time`.
pub fn heard_length(first_endings: &[FirstEnding], from: f64, time: f64) -> f64 {
    let skipped: f64 = first_endings
        .iter()
        .filter(|ending| ending.is_replaced_at(time) && from < ending.start + 1e-6)
        .map(|ending| ending.later - ending.start)
        .sum();
    time - from - skipped
}

/// Returns the candidate on which the phrase after the ending at `from` begins, as heard at `time`: the
/// next candidate, or, when that lies in a first ending a later ending has replaced, the later ending's first.
pub fn heard_start(first_endings: &[FirstEnding], from: Option<usize>, time: f64) -> usize {
    let next = from.map_or(0, |index| index + 1);
    let replacing = first_endings.iter().find(|e| e.is_replaced_at(time) && e.candidates.contains(&next));
    replacing.map_or(next, |ending| ending.candidates.end)
}

/// Returns, for each ending of a division in time order, the position among them of the ending the
/// listener heard last before it: the last earlier one that no later ending has replaced by then.
pub fn heard_previous(
    first_endings: &[FirstEnding],
    candidates: &[Candidate],
    endings: &[usize],
) -> Vec<Option<usize>> {
    let previous = |k: usize| {
        let time = candidates[endings[k]].time;
        endings[..k].iter().rposition(|&index| !is_replaced(first_endings, index, time))
    };
    (0..endings.len()).map(previous).collect()
}
