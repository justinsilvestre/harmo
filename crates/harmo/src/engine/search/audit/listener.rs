//! What the search that holds a listener state (`Config::listener_state`) did after a slice with the hypotheses
//! that came through the tests of evidence: which the opening key ruled out, which state each left, which were
//! held and which were merged into one held for the same state. Tests read it with the stored layers to check
//! the design's properties (see `properties`).

use crate::engine::merged::{Merged, merge_key};
use crate::engine::model::KeyHypothesisId;
use crate::engine::search::listener::opening::{RuledOut, Stated};
use crate::engine::search::listener::state::ListenerState;
use crate::engine::search::pending::Pending;
use crate::memory::key::play::KeyPlay;

/// A hypothesis that came through the opening key's tests, with the state it leaves.
#[derive(Clone, Debug)]
pub struct StatedRecord {
    pub state: ListenerState,
    /// The keys in play before its last segment.
    pub play_before: KeyPlay,
    pub score: f32,
    /// The hypothesis it grew from at the slice before.
    pub parent: KeyHypothesisId,
    /// Whether it opens a segment at the slice.
    pub opens: bool,
    /// The histories merged into it where its segment opens, before it met the others of its state.
    pub opening_merged: Vec<Merged>,
}

/// What the listener-state search did after one slice.
#[derive(Clone, Debug, Default)]
pub struct ListenerRecord {
    /// How many hypotheses came to it from the tests of evidence.
    pub proposed: usize,
    pub ruled: RuledOut,
    /// Those not ruled out, each with its state.
    pub stated: Vec<StatedRecord>,
    /// For each hypothesis held, best first, its index in `stated`.
    pub held: Vec<usize>,
    /// The hypotheses stored for those held, in the same order, once the slice is committed; shorter where the
    /// safety stop cut what was held.
    pub stored: Vec<KeyHypothesisId>,
}

impl ListenerRecord {
    /// Records the hypotheses not ruled out, given how many came from the tests of evidence.
    pub fn record_stated(
        &mut self,
        pending: &Pending,
        stated: &[Stated],
        (proposed, ruled): (usize, RuledOut),
    ) {
        self.proposed = proposed;
        self.ruled = ruled;
        self.stated = stated.iter().map(|(h, states)| stated_record(pending, h, *states)).collect();
    }

    /// Records which of the stated hypotheses are held, best first, from their parents, states and scores.
    pub fn record_held(&mut self, held: &[(KeyHypothesisId, ListenerState, f32)]) {
        let position = |(parent, state, score): &(KeyHypothesisId, ListenerState, f32)| {
            let same = |s: &&StatedRecord| s.parent == *parent && s.state == *state && s.score == *score;
            self.stated.iter().position(|s| same(&s)).expect("a held hypothesis was stated")
        };
        self.held = held.iter().map(position).collect();
    }

    /// Returns how many stated hypotheses were merged into one held for the same state.
    pub fn merged(&self) -> usize {
        self.stated.len() - self.held.len()
    }
}

fn stated_record(
    pending: &Pending,
    hypothesis: &crate::engine::search::pending::PendingKeyHypothesis,
    (state, play_before): (ListenerState, KeyPlay),
) -> StatedRecord {
    let opens = hypothesis.parent == hypothesis.previous;
    let chord = pending.chord.get(hypothesis.reads).unit.chord;
    let key = merge_key(hypothesis.parent, false, &hypothesis.unit, &chord);
    let opening_merged = match opens {
        true => pending.merged.get(&key).cloned().unwrap_or_default(),
        false => Vec::new(),
    };
    let (score, parent) = (pending.score(hypothesis), hypothesis.parent);
    StatedRecord { state, play_before, score, parent, opens, opening_merged }
}
