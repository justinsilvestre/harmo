//! Finds the best division of a piece into phrases, left to right, as Temperley's phrase model does
//! (2001, pp. 72–73): for each candidate, the best division of the music so far whose last phrase ends there.

use super::Evidence;
use super::candidates::Candidate;
use super::repeats::{FirstEnding, heard_length, heard_start, is_replaced};
use super::score::{PIECE_END, Weights, length_score, open_length_score, parallelism_score};

/// The longest phrase, in quarter notes, compared directly with the others. Endings further back are
/// still reached through the best of them.
pub(super) const LONGEST: f64 = 96.0;

/// The phrases the reader may weigh: candidates, the score of ending a phrase at each, and the weights.
pub struct Phrasing<'a> {
    pub candidates: &'a [Candidate],
    pub endings: &'a [f32],
    pub evidence: Evidence,
    pub weights: &'a Weights,
    /// When the music ends, which is when the listener knows that the last candidate ends the piece.
    pub end: f64,
    /// The first endings that later endings replace (`phrase.later_ending`).
    pub first_endings: &'a [FirstEnding],
    /// The candidate that ends the piece, once the listener knows it.
    pub last: Option<usize>,
}

/// For each candidate, the score of the best division whose last phrase ends there,
/// and the ending of the phrase before (`None` when it is the first phrase).
pub struct Division {
    pub best: Vec<f32>,
    pub previous: Vec<Option<usize>>,
}

impl Phrasing<'_> {
    pub fn time(&self, ending: Option<usize>) -> f64 {
        ending.map_or(0.0, |index| self.candidates[index].time)
    }

    /// The candidate on which the phrase after `ending` begins, as heard at `time`.
    pub fn start(&self, ending: Option<usize>, time: f64) -> Option<&Candidate> {
        self.candidates.get(heard_start(self.first_endings, ending, time))
    }

    /// The length of the phrase from just after `from` to `time`, as heard then.
    pub fn length(&self, from: Option<usize>, time: f64) -> f64 {
        heard_length(self.first_endings, self.time(from), time)
    }

    /// Returns whether a phrase heard at `time` may begin after the ending at `from`: no later ending has
    /// replaced it by then.
    pub(super) fn may_follow(&self, from: Option<usize>, time: f64) -> bool {
        from.is_none_or(|index| !is_replaced(self.first_endings, index, time))
    }

    /// The score of the phrase from just after `from` to `to`, given the ending before `from`.
    pub fn phrase_score(&self, before: Option<Option<usize>>, from: Option<usize>, to: usize) -> f32 {
        self.endings[to] + self.shape_score(before, from, to)
    }

    /// `phrase.length` and `phrase.parallelism` for the phrase from just after `from` to `to`.
    pub fn shape_score(&self, before: Option<Option<usize>>, from: Option<usize>, to: usize) -> f32 {
        if !self.evidence.shape {
            return 0.0;
        }
        let time = self.candidates[to].time;
        let length = length_score(self.length(from, time), self.weights);
        let previous_start = before.and_then(|before| self.start(before, self.time(from)));
        let parallel = match (self.start(from, time), previous_start) {
            (Some(start), Some(previous)) => parallelism_score(start, previous, self.weights),
            _ => 0.0,
        };
        length + parallel
    }

    /// The score of a division that ended its last phrase at `from` and, at `time`, has not ended the next.
    /// A fermata over the ending that has not ended by `time` is not yet heard, and does not count.
    pub(super) fn open_score(&self, division: &Division, from: Option<usize>, time: f64) -> f32 {
        let best = from.map_or(0.0, |index| division.best[index] - self.unheard_fermata(index, time));
        let length = self.length(from, time);
        let open = if self.evidence.shape { open_length_score(length, self.weights) } else { 0.0 };
        best + open
    }

    /// The score of the fermata over candidate `index` if it ends after `time`, and otherwise nothing.
    fn unheard_fermata(&self, index: usize, time: f64) -> f32 {
        let is_unheard = self.candidates[index].fermata_end.is_some_and(|end| end > time + 1e-6);
        if self.evidence.fermatas && is_unheard { self.weights.fermata } else { 0.0 }
    }

    /// The times at which an ending at candidate `index` is judged, in order: `LOOK_AHEAD` quarter notes
    /// after it, then once a fermata over it has ended, and for the last candidate, which ends the piece,
    /// once the music has ended. An ending in a first ending is judged at the latest just before the later
    /// ending begins, while the listener still hears the first ending as what follows the music before it.
    pub(super) fn judging_times(&self, index: usize) -> Vec<f64> {
        let candidate = &self.candidates[index];
        let first = candidate.time + super::LOOK_AHEAD;
        let is_last = self.last == Some(index);
        let later = candidate.fermata_end.into_iter().chain(is_last.then_some(self.end));
        let mut times = vec![first];
        times.extend(later.filter(|&time| time > first + 1e-6));
        times.sort_by(f64::total_cmp);
        let first_ending = self.first_endings.iter().find(|ending| ending.candidates.contains(&index));
        if let Some(ending) = first_ending {
            times = times.into_iter().map(|time| time.min(ending.last_moment())).collect();
            times.dedup();
        }
        times
    }

    /// The score of the evidence for an ending at candidate `index` that is not yet heard at `time`: a
    /// fermata that has not ended, and the end of the piece before the music has ended.
    pub(super) fn unheard(&self, index: usize, time: f64) -> f32 {
        let is_last = self.last == Some(index);
        let piece_end = if is_last && time < self.end - 1e-6 { PIECE_END } else { 0.0 };
        self.unheard_fermata(index, time) + piece_end
    }

    /// Finds the best division ending at each candidate.
    pub fn divide(&self) -> Division {
        let count = self.candidates.len();
        let mut division = Division { best: Vec::with_capacity(count), previous: Vec::with_capacity(count) };
        let mut far: Option<usize> = None;
        let mut nearest = 0;
        for to in 0..count {
            while self.candidates[to].time - self.candidates[nearest].time > LONGEST {
                far = better(&division, far, Some(nearest));
                nearest += 1;
            }
            let time = self.candidates[to].time;
            let froms = [None].into_iter().chain(far.map(Some)).chain((nearest..to).map(Some));
            let froms = froms.filter(|&from| self.may_follow(from, time));
            let score = |from: Option<usize>| {
                let before = from.map(|index| division.previous[index]);
                from.map_or(0.0, |index| division.best[index]) + self.phrase_score(before, from, to)
            };
            let (from, best) =
                froms.map(|from| (from, score(from))).fold((None, f32::NEG_INFINITY), keep_first_best);
            division.best.push(best);
            division.previous.push(from);
        }
        division
    }

    /// Returns the endings of the best division of the whole piece, which ends with its last candidate,
    /// with the endings in each first ending of the best division heard as the first ending gives way.
    pub fn top_endings(&self, division: &Division) -> Vec<usize> {
        let mut endings = endings_back_from(division, self.candidates.len().checked_sub(1));
        for ending in self.first_endings {
            let froms = [None].into_iter().chain((0..ending.candidates.end).map(Some));
            let time = ending.last_moment();
            let froms = froms.filter(|&from| self.may_follow(from, time));
            let scored = froms.map(|from| (from, self.open_score(division, from, time)));
            let (last, _) = scored.fold((None, f32::NEG_INFINITY), keep_first_best);
            let branch = endings_back_from(division, last);
            endings.extend(branch.into_iter().filter(|index| ending.candidates.contains(index)));
        }
        endings.sort_unstable();
        endings.dedup();
        endings
    }

    /// Returns the endings of the division held at `time`, before the piece is over. Its last ending is
    /// the best of the candidates heard for `LOOK_AHEAD` quarter notes by then, or none of them,
    /// each scored with the phrase left open since.
    pub fn endings_held(&self, division: &Division, time: f64) -> Vec<usize> {
        let heard = self.candidates.partition_point(|c| c.time + super::LOOK_AHEAD <= time + 1e-6);
        let froms = [None].into_iter().chain((0..heard).map(Some));
        let froms = froms.filter(|&from| self.may_follow(from, time));
        let scored = froms.map(|from| (from, self.open_score(division, from, time)));
        let (last, _) = scored.fold((None, f32::NEG_INFINITY), keep_first_best);
        endings_back_from(division, last)
    }

    /// Returns the endings heard at the moment, from the division of the whole piece: each candidate that ends the last phrase of the best
    /// division heard at one of the times it is judged (`judging_times`), with the first such time.
    #[cfg(any(test, feature = "test-support"))]
    pub fn endings_now(&self, division: &Division) -> Vec<(usize, f64)> {
        let mut heard = Vec::new();
        let mut far: Option<usize> = None;
        let mut nearest = 0;
        for to in 0..self.candidates.len() {
            let now = self.candidates[to].time;
            while now - self.candidates[nearest].time > LONGEST {
                far = better(division, far, Some(nearest));
                nearest += 1;
            }
            let froms: Vec<Option<usize>> =
                [None].into_iter().chain(far.map(Some)).chain((nearest..to).map(Some)).collect();
            let is_heard = |time: f64| {
                let froms = froms.iter().filter(|&&from| self.may_follow(from, time));
                let open = froms.map(|&from| self.open_score(division, from, time));
                division.best[to] - self.unheard(to, time) > open.fold(f32::NEG_INFINITY, f32::max)
            };
            if let Some(time) = self.judging_times(to).into_iter().find(|&time| is_heard(time)) {
                heard.push((to, time));
            }
        }
        heard
    }
}

/// Keeps the earlier of two equally good choices, so that a tie favors fewer phrase endings.
pub(super) fn keep_first_best(
    kept: (Option<usize>, f32),
    next: (Option<usize>, f32),
) -> (Option<usize>, f32) {
    if next.1 > kept.1 { next } else { kept }
}

/// Returns the endings of the best division whose last phrase ends at `last`, in time order.
fn endings_back_from(division: &Division, last: Option<usize>) -> Vec<usize> {
    let mut endings = Vec::new();
    let mut at = last;
    while let Some(index) = at {
        endings.push(index);
        at = division.previous[index];
    }
    endings.reverse();
    endings
}

pub(super) fn better(division: &Division, kept: Option<usize>, next: Option<usize>) -> Option<usize> {
    let score = |ending: Option<usize>| ending.map_or(f32::NEG_INFINITY, |index| division.best[index]);
    if score(next) > score(kept) { next } else { kept }
}
