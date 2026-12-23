//! The history told of a reading offered. Histories that leave one state are one, and which of them the search stored
//! decides nothing (docs/design/listener-state.md, principle 5), so what `harmo explain` tells of the past of a reading
//! cannot be read from the history stored. It is read from the one whose keys best account for the music heard, by the key
//! model that orders the readings (`order::KeyTerms`): "we prefer to remain in the key we are in, unless there is strong
//! and persistent evidence to the contrary" (Temperley 2001, p. 188). The key held, the key before it, the cadences and
//! phrase endings and the goal awaited are all read from that one history. It decides nothing offered, nor its order.

use super::order::KeyTerms;
use crate::engine::model::{KeyHypothesisId, KeySegment};
use crate::heard::Heard;
use crate::memory::key::KeyMemory;
use crate::theory::label::Label;

/// For each stored hypothesis, the likeliest of the histories that left its state. A hypothesis's history depends on
/// nothing heard after it.
pub struct LikeliestHistories {
    steps: Vec<Step>,
}

#[derive(Clone, Copy)]
struct Step {
    /// The log probability of the history's keys and of the music heard in them.
    fit: f64,
    /// The hypothesis before, at the slice before.
    before: KeyHypothesisId,
}

impl LikeliestHistories {
    /// Finds them for every hypothesis stored in the music heard.
    pub fn of(heard: &Heard) -> LikeliestHistories {
        let terms = KeyTerms::of(heard.slices());
        let mut steps: Vec<Step> = Vec::new();
        for at in 0..heard.slices().len() {
            for id in steps.len() as u32..heard.first_stored_after(at) {
                let hypothesis = KeyHypothesisId::new(id);
                let key = heard.segment(hypothesis).function.key;
                let after = |before: KeyHypothesisId| {
                    if before == KeyHypothesisId::NONE {
                        return Step { fit: 0.0, before };
                    }
                    let is_held = heard.segment(before).function.key == key;
                    let change = if is_held { 0.0 } else { KeyTerms::change() };
                    Step { fit: steps[before.0 as usize].fit + change, before }
                };
                let ways = histories_before(heard, hypothesis).map(after);
                let likeliest = ways.reduce(|a, b| if b.fit > a.fit { b } else { a }).expect("a history");
                steps.push(Step { fit: likeliest.fit + terms.at(at, key), ..likeliest });
            }
        }
        LikeliestHistories { steps }
    }

    fn fit(&self, hypothesis: KeyHypothesisId) -> f64 {
        self.steps[hypothesis.0 as usize].fit
    }

    /// The hypotheses of the likeliest history that ends in `last`, from `last` back.
    fn back(&self, last: KeyHypothesisId) -> impl Iterator<Item = KeyHypothesisId> {
        std::iter::successors(Some(last), |h| {
            Some(self.steps[h.0 as usize].before).filter(|&before| before != KeyHypothesisId::NONE)
        })
    }
}

/// The hypotheses, at the slice before, of the histories that left the state of `hypothesis`: its own and its pasts.
fn histories_before(heard: &Heard, hypothesis: KeyHypothesisId) -> impl Iterator<Item = KeyHypothesisId> {
    std::iter::once(heard.parent_of(hypothesis)).chain(heard.merged().pasts_of(hypothesis))
}

/// Whether the history that goes from `before` to `after` goes on with the same chord there.
fn goes_on(heard: &Heard, before: KeyHypothesisId, after: KeyHypothesisId) -> bool {
    if before == heard.parent_of(after) {
        return heard.previous_of(after) != before;
    }
    let named = |hypothesis| {
        let label = heard.segment(hypothesis).label();
        (label.key, label.tonicized, label.root, label.quality.triad())
    };
    named(before) == named(after)
}

/// The history told of a reading: its chords, from the first to the reading's own.
pub struct ToldHistory {
    chords: Vec<KeySegment>,
}

impl ToldHistory {
    /// Returns the likeliest history of those that end in one of `givers`, the hypotheses that a reading is offered from.
    pub fn of(heard: &Heard, givers: &[KeyHypothesisId]) -> ToldHistory {
        let histories = heard.shared_pools().likeliest_histories(heard);
        let likeliest = |a: KeyHypothesisId, b| if histories.fit(b) > histories.fit(a) { b } else { a };
        let last = givers.iter().copied().reduce(likeliest).expect("a reading offered has a giver");
        let mut path: Vec<KeyHypothesisId> = histories.back(last).collect();
        path.reverse();
        let runs = path.chunk_by(|&before, &after| goes_on(heard, before, after));
        ToldHistory { chords: runs.map(|run| chord_of(heard, run)).collect() }
    }

    /// The first slice of the reading's chord in this history.
    pub fn chord_start(&self) -> usize {
        self.chords.last().map_or(0, |chord| chord.heard.start as usize)
    }

    /// What the history remembered as the reading's chord arrived; none where that chord is its first.
    pub fn remembered(&self, heard: &Heard) -> Option<KeyMemory> {
        let slices = heard.slices();
        let (_, before) = self.chords.split_last()?;
        let (first, others) = before.split_first()?;
        let closed = |memory: KeyMemory, chord: &KeySegment| {
            memory.entering(chord.function.key, chord.heard.start).after(chord, slices)
        };
        Some(others.iter().fold(KeyMemory::opening(first).after(first, slices), closed))
    }

    /// The label the history gives slice `at`.
    pub fn label_at(&self, at: usize) -> Option<Label> {
        let begun = self.chords.partition_point(|chord| chord.heard.start as usize <= at);
        self.chords[..begun].last().map(KeySegment::label)
    }
}

/// The chord that the hypotheses of `run` hold, one for each slice, from the slice of the first.
fn chord_of(heard: &Heard, run: &[KeyHypothesisId]) -> KeySegment {
    let (first, last) = (heard.slice_of(run[0]), run[run.len() - 1]);
    let mut chord = heard.segment(last);
    chord.heard.start = first as u32;
    chord.heard.duration =
        heard.slices()[first..=heard.slice_of(last)].iter().map(|slice| slice.duration).sum();
    chord
}
