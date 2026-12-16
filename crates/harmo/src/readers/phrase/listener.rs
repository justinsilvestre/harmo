//! The phrase reader as the listener applies it, moment by moment, to the music heard.
//!
//! The listener adds each candidate once it has heard `LOOK_AHEAD` quarter notes past it, which is as far
//! as the gap rule reads, and extends the best division left to right by that candidate (see `division`).
//! A fermata, a later ending and the end of the piece are taken into account once they are heard.

use super::candidates::{Candidate, Gap};
use super::division::{Division, LONGEST, Phrasing, better, keep_first_best};
use super::findings::findings;
use super::repeats::FirstEnding;
use super::score::{WEIGHTS, Weights, ending_score};
use super::{Evidence, LOOK_AHEAD, PhraseEnding};
use crate::heard::Heard;
use crate::readers::cadence::Cadence;
use crate::readers::cadence::reader::CadenceListener;
use crate::score::slicing::Slice;

/// A phrase ending heard at the moment: the candidate's slice, when it was heard, and what each rule found.
#[derive(Clone, Debug)]
pub struct HeardEnding {
    pub slice: usize,
    pub time: f64,
    pub ending: PhraseEnding,
}

/// What the phrase reader has made of the music heard so far: the candidates heard for long enough, the
/// best division ending at each, and the endings heard at the moment.
pub struct PhraseListener {
    evidence: Evidence,
    weights: Weights,
    candidates: Vec<Candidate>,
    endings: Vec<f32>,
    division: Division,
    /// For each candidate, the best ending further back than `LONGEST` and the first one within it.
    windows: Vec<(Option<usize>, usize)>,
    far: Option<usize>,
    nearest: usize,
    first_endings: Vec<FirstEnding>,
    /// For each first ending, the slice on which its later ending begins.
    later_slices: Vec<usize>,
    /// The fermata ends heard after a candidate that is not yet added, by the candidate's slice.
    fermatas_ahead: Vec<(usize, f64)>,
    /// How many slices have had their candidate added, their later ending marked, and the fermata released
    /// as they begin marked; the last count may reach the slice that begins where the music heard ends.
    added: usize,
    marked: usize,
    fermatas_marked: usize,
    /// The next melody note not yet placed on a slice, and the sum of the intervals between the notes before.
    next_note: usize,
    interval_sums: Vec<f64>,
    /// The candidate that ends the piece and when the music ends, once the piece is over.
    last: Option<usize>,
    end: f64,
    /// The candidates whose endings may still be heard, each with the last time at which it was judged.
    pending: Vec<(usize, f64)>,
    heard: Vec<HeardEnding>,
    /// Whether endings are judged at the moment, which only `endings_now` needs.
    judges: bool,
}

impl PhraseListener {
    /// A listener that keeps the division held, without judging the endings heard at each moment.
    pub fn new(evidence: Evidence) -> PhraseListener {
        PhraseListener::weighing(evidence, WEIGHTS)
    }

    /// A listener like `new` that weighs the rules by `weights`.
    pub fn weighing(evidence: Evidence, weights: Weights) -> PhraseListener {
        PhraseListener {
            evidence,
            weights,
            candidates: Vec::new(),
            endings: Vec::new(),
            division: Division { best: Vec::new(), previous: Vec::new() },
            windows: Vec::new(),
            far: None,
            nearest: 0,
            first_endings: Vec::new(),
            later_slices: Vec::new(),
            fermatas_ahead: Vec::new(),
            added: 0,
            marked: 0,
            fermatas_marked: 0,
            next_note: 0,
            interval_sums: vec![0.0],
            last: None,
            end: f64::INFINITY,
            pending: Vec::new(),
            heard: Vec::new(),
            judges: false,
        }
    }

    /// A listener that also judges, at each moment, which endings are heard (see `endings_now`).
    pub fn judging(evidence: Evidence) -> PhraseListener {
        PhraseListener { judges: true, ..PhraseListener::new(evidence) }
    }

    /// Hears the music of the moment, with the cadences heard on the slices up to `through`, in order.
    pub fn hear(&mut self, heard: &Heard, cadences: &[Cadence], through: usize) {
        let slices = heard.slices();
        let is_known = |slice: usize| slice <= through;
        let is_over = heard.is_over() && is_known(slices.len() - 1);
        // A fermata end or later ending is marked once it is known whether each slice before it holds
        // a candidate, which needs its cadences.
        while self.marked < slices.len() && (self.marked == 0 || is_known(self.marked - 1)) {
            self.mark_later_ending(heard, self.marked);
            self.marked += 1;
        }
        let phrase_of = |slice: usize| slices.get(slice).map(|s| s.phrase).or(heard.next_phrase());
        while self.fermatas_marked <= slices.len() && is_known(self.fermatas_marked.saturating_sub(1)) {
            let slice = self.fermatas_marked;
            if slice > 0 && phrase_of(slice).is_some_and(|phrase| phrase > slices[slice - 1].phrase) {
                self.mark_fermata(heard, cadences, slice);
            }
            if slice == slices.len() && phrase_of(slice).is_none() {
                break;
            }
            self.fermatas_marked += 1;
        }
        loop {
            let slice = self.added;
            let is_complete = slices.get(slice).is_some_and(|s| s.start + LOOK_AHEAD <= heard.end() + 1e-6);
            if slice >= slices.len() || !is_known(slice) || !(is_over || is_complete) {
                break;
            }
            self.add(heard, cadence_at(cadences, slice), slice);
            self.added += 1;
        }
        if is_over && self.last.is_none() {
            self.finish(heard);
        }
        if self.judges {
            self.judge(heard);
        }
    }

    /// Returns the phrase endings heard so far at each moment, in order.
    pub fn endings_now(mut self) -> Vec<HeardEnding> {
        self.heard.sort_by_key(|ending| ending.slice);
        self.heard
    }

    /// Returns the slices of the phrase endings held at the end of the music heard: the best division
    /// heard, or once the piece is over, the best division of the whole piece.
    pub fn endings_held(&self, heard: &Heard) -> Vec<usize> {
        let phrasing = self.phrasing();
        let endings = if self.last.is_some() {
            phrasing.top_endings(&self.division)
        } else {
            phrasing.endings_held(&self.division, heard.end())
        };
        endings.into_iter().map(|index| self.candidates[index].slice).collect()
    }

    fn phrasing(&self) -> Phrasing<'_> {
        Phrasing {
            candidates: &self.candidates,
            endings: &self.endings,
            evidence: self.evidence,
            weights: &self.weights,
            end: self.end,
            first_endings: &self.first_endings,
            last: self.last,
        }
    }

    /// Marks the fermata whose note is released when `slice` begins (`phrase.fermata`), which belongs to the
    /// last candidate before it.
    fn mark_fermata(&mut self, heard: &Heard, cadences: &[Cadence], slice: usize) {
        let ahead = (self.added..slice).rev().find(|&s| is_candidate(heard, cadences, s));
        let end = heard.slices().get(slice).map_or(heard.end(), |s| s.start);
        match ahead {
            Some(candidate) => {
                if !self.fermatas_ahead.iter().any(|&(s, _)| s == candidate) {
                    self.fermatas_ahead.push((candidate, end));
                }
            }
            None => {
                if let Some(last) = self.candidates.len().checked_sub(1)
                    && self.candidates[last].fermata_end.is_none()
                {
                    self.candidates[last].fermata_end = Some(end);
                    self.endings[last] = self.score_of(last);
                    self.divide(last);
                }
            }
        }
    }

    /// Marks the later ending that begins on `slice` (`phrase.later_ending`), if one does.
    fn mark_later_ending(&mut self, heard: &Heard, slice: usize) {
        let slices = heard.slices();
        if let Some(first) = slices[slice].replaces_ending {
            let from = self.candidates.partition_point(|c| c.slice < first);
            let later = slices[slice].start;
            self.first_endings.push(FirstEnding {
                candidates: from..self.candidates.len(),
                start: slices[first].start,
                later,
            });
            self.later_slices.push(slice);
        }
    }

    /// Adds the candidate on `slice`, if there is one: a melody note begins there or a cadence arrives.
    fn add(&mut self, heard: &Heard, cadence: Option<Cadence>, slice: usize) {
        let slices = heard.slices();
        let note = self.note_on(heard, slice);
        if note.is_none() && cadence.is_none() {
            return;
        }
        let bar = &heard.bars()[slices[slice].measure];
        let fermata_end = self.fermatas_ahead.iter().find(|&&(s, _)| s == slice).map(|&(_, end)| end);
        let candidate = Candidate {
            slice,
            time: slices[slice].start,
            gap: note.flatten(),
            cadence,
            fermata_end,
            before_barline: bar.start + bar.duration - slices[slice].start,
        };
        self.push(candidate);
    }

    fn push(&mut self, candidate: Candidate) {
        let slice = candidate.slice;
        self.candidates.push(candidate);
        let index = self.candidates.len() - 1;
        for (ending, &later) in self.first_endings.iter_mut().zip(&self.later_slices) {
            if slice < later {
                ending.candidates.end = index + 1;
            }
        }
        self.endings.push(0.0);
        self.endings[index] = self.score_of(index);
        let time = self.candidates[index].time;
        while time - self.candidates[self.nearest].time > LONGEST {
            self.far = better(&self.division, self.far, Some(self.nearest));
            self.nearest += 1;
        }
        self.windows.push((self.far, self.nearest));
        self.division.best.push(f32::NEG_INFINITY);
        self.division.previous.push(None);
        self.divide(index);
        if self.judges {
            self.pending.push((index, f64::NEG_INFINITY));
        }
    }

    fn score_of(&self, index: usize) -> f32 {
        ending_score(&self.candidates[index], self.last == Some(index), self.evidence, &self.weights)
    }

    /// Finds the best division whose last phrase ends at candidate `to`, as `Phrasing::divide` does.
    fn divide(&mut self, to: usize) {
        let (far, nearest) = self.windows[to];
        let phrasing = self.phrasing();
        let time = self.candidates[to].time;
        let froms = [None].into_iter().chain(far.map(Some)).chain((nearest..to).map(Some));
        let froms = froms.filter(|&from| phrasing.may_follow(from, time));
        let division = &self.division;
        let score = |from: Option<usize>| {
            let before = from.map(|index| division.previous[index]);
            from.map_or(0.0, |index| division.best[index]) + phrasing.phrase_score(before, from, to)
        };
        let (from, best) =
            froms.map(|from| (from, score(from))).fold((None, f32::NEG_INFINITY), keep_first_best);
        self.division.best[to] = best;
        self.division.previous[to] = from;
    }

    /// Returns the gap after the melody note that begins on `slice`, if one does (`None` inside when the
    /// note is the first), as `candidates::melody_gaps` finds it.
    fn note_on(&mut self, heard: &Heard, slice: usize) -> Option<Option<Gap>> {
        let slices = heard.slices();
        let maps_before = |onset: f64| slices[slice].start < onset - 1e-6;
        let mut found = None;
        while let Some(note) = heard.melody_note(self.next_note) {
            if maps_before(note.onset) {
                break;
            }
            let n = self.next_note;
            let next = heard.melody_note(n + 1).map(|next| next.onset);
            let next = next.unwrap_or(if heard.is_over() { heard.end() } else { f64::INFINITY });
            while self.interval_sums.len() <= n {
                let m = self.interval_sums.len() - 1;
                let after = heard.melody_note(m + 1).map_or(heard.end(), |next| next.onset);
                let onset = heard.melody_note(m).expect("an earlier note was heard").onset;
                self.interval_sums.push(self.interval_sums[m] + (after - onset));
            }
            let heard_next = next.min(note.onset + LOOK_AHEAD);
            let release = (note.onset + note.duration).min(heard_next);
            let gap = (n > 0).then(|| Gap {
                onset_interval: heard_next - note.onset,
                rest: heard_next - release,
                mean_interval: self.interval_sums[n] / n as f64,
            });
            found = found.or(Some(gap));
            self.next_note += 1;
        }
        found
    }

    /// Once the piece is over: adds the last onset of the piece as a candidate if it is none yet, and
    /// marks the last candidate as the one that ends the piece (`phrase.piece_end`).
    fn finish(&mut self, heard: &Heard) {
        let slices = heard.slices();
        self.end = heard.end();
        let last_attack = slices.iter().rposition(|slice| slice.notes.iter().any(|note| note.attacked));
        let is_new = |slice: usize| self.candidates.last().is_none_or(|c| c.slice < slice);
        if let Some(slice) = last_attack.filter(|&slice| is_new(slice)) {
            let bar = &heard.bars()[slices[slice].measure];
            let fermata_end = self.fermatas_ahead.iter().find(|&&(s, _)| s == slice).map(|&(_, end)| end);
            self.push(Candidate {
                slice,
                time: slices[slice].start,
                gap: None,
                cadence: None,
                fermata_end,
                before_barline: bar.start + bar.duration - slices[slice].start,
            });
            // The last onset is a candidate only because nothing follows it, which is known only now.
            if let Some(pending) = self.pending.last_mut() {
                pending.1 = self.end - 1e-3;
            }
        }
        let Some(last) = self.candidates.len().checked_sub(1) else { return };
        self.last = Some(last);
        self.endings[last] = self.score_of(last);
        self.divide(last);
    }

    /// Judges the candidates whose endings may still be heard, at each of their judging times that the
    /// music heard has passed by `LOOK_AHEAD`, as `Phrasing::endings_now` judges them.
    fn judge(&mut self, heard: &Heard) {
        let frontier = match self.last {
            Some(_) => f64::INFINITY,
            None => heard.slices().get(self.added).map_or(heard.end(), |slice| slice.start),
        };
        let latest = self.candidates.len().checked_sub(1);
        let mut still = Vec::new();
        for &(to, judged) in &self.pending {
            let phrasing = self.phrasing();
            let times: Vec<f64> =
                phrasing.judging_times(to).into_iter().filter(|&time| time > judged).collect();
            let mut judged = judged;
            let mut found = None;
            for time in times.iter().copied() {
                if time + LOOK_AHEAD >= frontier {
                    break;
                }
                if self.is_heard(to, time) {
                    found = Some(time);
                    break;
                }
                judged = time;
            }
            match found {
                Some(time) => self.heard.push(self.heard_ending(to, time)),
                None => {
                    let is_done = times.last().is_none_or(|&time| time <= judged);
                    if !(is_done && (Some(to) != latest || self.last.is_some())) {
                        still.push((to, judged));
                    }
                }
            }
        }
        self.pending = still;
    }

    fn is_heard(&self, to: usize, time: f64) -> bool {
        let (far, nearest) = self.windows[to];
        let phrasing = self.phrasing();
        let froms = [None].into_iter().chain(far.map(Some)).chain((nearest..to).map(Some));
        let froms = froms.filter(|&from| phrasing.may_follow(from, time));
        let open = froms.map(|from| phrasing.open_score(&self.division, from, time));
        self.division.best[to] - phrasing.unheard(to, time) > open.fold(f32::NEG_INFINITY, f32::max)
    }

    fn heard_ending(&self, to: usize, time: f64) -> HeardEnding {
        let from = self.division.previous[to];
        let before = from.map(|index| self.division.previous[index]);
        let slice = self.candidates[to].slice;
        let findings = findings(&self.phrasing(), before, from, to);
        HeardEnding { slice, time, ending: PhraseEnding { slice, findings, alternatives: vec![] } }
    }
}

/// Returns whether a candidate stands on `slice`: a melody note begins there or a cadence arrives.
fn is_candidate(heard: &Heard, cadences: &[Cadence], slice: usize) -> bool {
    let slices: &[Slice] = heard.slices();
    let start = slices[slice].start;
    let before = slice.checked_sub(1).map(|earlier| slices[earlier].start);
    let maps_here = |onset: f64| onset - 1e-6 <= start && before.is_none_or(|before| before < onset - 1e-6);
    let mut index = 0;
    while let Some(note) = heard.melody_note(index) {
        if maps_here(note.onset) {
            return true;
        }
        if start < note.onset - 1e-6 {
            break;
        }
        index += 1;
    }
    cadence_at(cadences, slice).is_some()
}

/// Returns the cadence arriving on `slice`, from cadences in order of arrival.
fn cadence_at(cadences: &[Cadence], slice: usize) -> Option<Cadence> {
    cadences
        .get(cadences.partition_point(|cadence| cadence.slice < slice))
        .filter(|c| c.slice == slice)
        .copied()
}

/// What the listener hears at each moment: the cadences, and the phrase endings under each kind of evidence.
pub struct HeardNow {
    /// The cadences heard, as `cadence::reader::cadences_now` gives them.
    pub cadences: Vec<Cadence>,
    /// The phrase endings heard at each moment, for each kind of evidence asked for.
    pub endings: Vec<Vec<HeardEnding>>,
}

/// Listens to the music moment by moment, each moment heard `lag` quarter notes after it begins: the cadence
/// detector hears the cadences, and a phrase reader for each kind of evidence hears the phrase endings
/// from them.
pub fn hear_now<'a>(moments: impl Iterator<Item = Heard<'a>>, lag: f64, evidences: &[Evidence]) -> HeardNow {
    let mut cadence_listener = CadenceListener::default();
    let mut listeners: Vec<PhraseListener> = evidences.iter().map(|&e| PhraseListener::judging(e)).collect();
    let mut cadences = Vec::new();
    for heard in moments {
        cadences.extend(cadence_listener.hear(&heard, lag));
        for listener in &mut listeners {
            listener.hear(&heard, &cadences, heard.now());
        }
    }
    HeardNow { cadences, endings: listeners.into_iter().map(PhraseListener::endings_now).collect() }
}
