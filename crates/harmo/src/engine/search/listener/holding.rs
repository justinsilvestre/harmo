//! What the search that holds a listener state keeps after a slice: one hypothesis for each state, and the
//! answers to the states' open questions carried beside them (`answers`).

use super::answers::Carried;
use crate::engine::merged::Merged;
use crate::engine::model::KeyHypothesisId;
use crate::engine::search::pending::PendingKeyHypothesis;
use crate::memory::key::play::KeysNow;

/// The hypotheses kept after a slice: one for each listener state, in the order the states were first proposed,
/// then the answers carried beside them, in the same order; each with the pasts merged into it and the keys in
/// play in its state.
#[derive(Default)]
pub struct Holding {
    pub kept: Vec<PendingKeyHypothesis>,
    /// For each hypothesis kept, the pasts merged into it.
    pub pasts: Vec<Vec<Merged>>,
    /// For each hypothesis kept, the answers carried beside the histories it and those merged into it open after,
    /// which are recorded among its pasts as any history merged there is.
    pub answers_before: Vec<Vec<Merged>>,
    /// For each hypothesis kept, the keys in play in its state.
    pub keys: Vec<KeysNow>,
    /// How many of the hypotheses kept, from the first, are held for their states.
    pub states: usize,
    /// For each answer carried, after those held for their states, the position of the one held for its state
    /// and how far below that one it scored.
    pub beside: Vec<(usize, f32)>,
}

/// Returns the answers carried beside each hypothesis held for its state, by its stored id, given the ids stored
/// for the hypotheses kept, in order, how many of them are held for their states, and `Holding::beside`.
pub fn carried(stored: &[KeyHypothesisId], states: usize, beside: &[(usize, f32)]) -> Carried {
    let mut carried = Carried::default();
    for (i, &(held, deficit)) in beside.iter().enumerate() {
        let answer = Merged { hypothesis: stored[states + i], deficit };
        carried.entry(stored[held]).or_default().push(answer);
    }
    carried
}
