//! One hypothesis per listener state: the first proposed of those that leave a state is held, and the others are
//! kept as its pasts (principle 5 of docs/design/listener-state.md). No score decides which: the search that holds a
//! listener state computes none ("What the model leaves to score"). With `Config::listener_key_set`, hypotheses
//! whose states differ only in their local tonic are one, and the state held holds the local tonics of all as one
//! set (decision 18).

use super::opening::Stated;
use super::order::Order;
use super::state::ListenerState;
use crate::engine::fast_hash::FastHashMap;
use crate::engine::merged::{Merged, merge_key};
use crate::engine::model::KeyHypothesisId;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::memory::key::play::{KeyPlay, Locals};
use std::sync::atomic::{AtomicBool, Ordering};

static KEY_SET: AtomicBool = AtomicBool::new(false);

/// Sets whether the local tonics are held as one set, for the whole process, as the search starts.
pub fn set_key_set(on: bool) {
    KEY_SET.store(on, Ordering::Relaxed);
}

/// Reports whether the local tonics are held as one set.
pub fn is_key_set() -> bool {
    KEY_SET.load(Ordering::Relaxed)
}

/// Returns what tells the state apart from others: all of it, or, with the local tonics held as one set, all but
/// its local tonics.
pub fn identity(state: &ListenerState) -> ListenerState {
    match is_key_set() {
        true => ListenerState { play: KeyPlay { locals: Locals::none(), ..state.play }, ..*state },
        false => *state,
    }
}

/// A hypothesis held for its state, with the pasts merged into it.
pub struct Held {
    pub hypothesis: PendingKeyHypothesis,
    pub state: ListenerState,
    /// Its position among the hypotheses stated.
    pub stated: usize,
    /// The other hypotheses that left the state, each as the hypothesis it grew from at the slice before, in the
    /// order they were stored. A past has no deficit: no score tells it from the one held.
    pub pasts: Vec<Merged>,
}

/// Groups the hypotheses by state and returns one for each, in the order the states were first proposed; the first
/// proposed of each is held. A hypothesis merged away brings its own past and the histories merged into it where
/// its segment opened.
pub fn by_state(pending: &Pending, stated: Vec<Stated>, (order, slice): (Order, usize)) -> Vec<Held> {
    let mut held: Vec<Held> = Vec::new();
    let mut others: Vec<Vec<PendingKeyHypothesis>> = Vec::new();
    let mut index: FastHashMap<ListenerState, usize> = FastHashMap::default();
    for (position, (hypothesis, (state, _))) in stated.into_iter().enumerate() {
        let Some(&at) = index.get(&identity(&state)) else {
            index.insert(identity(&state), held.len());
            held.push(Held { hypothesis, state, stated: position, pasts: Vec::new() });
            others.push(Vec::new());
            continue;
        };
        let first = &mut held[at];
        first.state.play.locals = first.state.play.locals.union(state.play.locals);
        others[at].push(hypothesis);
    }
    for (h, lost) in held.iter_mut().zip(others) {
        h.pasts = pasts_of(pending, &lost);
        order.apply(&mut h.pasts, slice);
    }
    held
}

/// Returns the pasts that the hypotheses merged into one bring to it: the history each grew from and those merged
/// into it where its segment opened, each history once, in the order they were stored.
fn pasts_of(pending: &Pending, lost: &[PendingKeyHypothesis]) -> Vec<Merged> {
    let mut pasts: Vec<KeyHypothesisId> = Vec::new();
    for hypothesis in lost.iter().filter(|h| h.parent != KeyHypothesisId::NONE) {
        pasts.push(hypothesis.parent);
        pasts.extend(opening_merged(pending, hypothesis).iter().map(|merged| merged.hypothesis));
    }
    pasts.sort_unstable_by_key(|past| past.0);
    pasts.dedup();
    pasts.into_iter().map(Merged::unscored).collect()
}

/// Returns the histories merged into a proposed hypothesis where its segment opens at the slice, if it opens one.
pub fn opening_merged<'a>(pending: &'a Pending, hypothesis: &PendingKeyHypothesis) -> &'a [Merged] {
    if hypothesis.parent != hypothesis.previous {
        return &[];
    }
    let chord = pending.chord.get(hypothesis.reads).unit.chord;
    let key = merge_key(hypothesis.parent, false, &hypothesis.unit, &chord);
    pending.merged.get(&key).map_or(&[], Vec::as_slice)
}
