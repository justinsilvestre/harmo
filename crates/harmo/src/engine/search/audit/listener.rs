//! What the search that holds a listener state (`Config::listener_state`) did after a slice with the hypotheses
//! that came through the tests of evidence: which the opening key ruled out, which state each left, which were
//! held and which were merged into one held for the same state. Tests read it with the stored layers to check
//! the design's properties (see `properties`).

use crate::engine::merged::Merged;
use crate::engine::model::KeyHypothesisId;
use crate::engine::search::listener::merge::opening_merged;
use crate::engine::search::listener::opening::{RuledOut, Stated};
use crate::engine::search::listener::state::ListenerState;
use crate::engine::search::pending::Pending;
use crate::memory::key::play::KeyPlay;

/// A hypothesis that came through the opening key's tests, with the state it leaves.
#[derive(Clone, Debug)]
pub struct StatedRecord {
    pub state: ListenerState,
    /// The keys in play at the slice before.
    pub play_before: KeyPlay,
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
    /// For each hypothesis held, in order, its index in `stated`.
    pub held: Vec<usize>,
    /// For each answer carried beside a hypothesis held (`search::listener::answers`), in order, its index in
    /// `stated` and the position in `held` of the hypothesis held for its state.
    pub answers: Vec<(usize, usize)>,
    /// The hypotheses stored for those held, in the same order, then for the answers carried, once the slice is
    /// committed; shorter where the safety stop cut what was held.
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

    /// Records which of the stated hypotheses are held, in order, by their positions among those stated.
    pub fn record_held(&mut self, held: &[usize]) {
        self.held = held.to_vec();
    }

    /// Records which of the stated hypotheses are carried as answers beside one held, in order, by their positions
    /// among those stated, each with the position in `held` of the one held for its state.
    pub fn record_answers(&mut self, answers: &[(usize, usize)]) {
        self.answers = answers.to_vec();
    }

    /// Returns how many stated hypotheses were merged into one held for the same state, not carried as answers.
    pub fn merged(&self) -> usize {
        self.stated.len() - self.held.len() - self.answers.len()
    }
}

fn stated_record(
    pending: &Pending,
    hypothesis: &crate::engine::search::pending::PendingKeyHypothesis,
    (state, play_before): (ListenerState, KeyPlay),
) -> StatedRecord {
    let opens = hypothesis.parent == hypothesis.previous;
    let opening_merged = opening_merged(pending, hypothesis).to_vec();
    let parent = hypothesis.parent;
    StatedRecord { state, play_before, parent, opens, opening_merged }
}
