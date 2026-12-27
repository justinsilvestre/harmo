//! One hypothesis per listener state: the first proposed of those that leave a state is held, and the others are
//! kept as its pasts (principle 5 of docs/design/listener-state.md). No score decides which: the search that holds a
//! listener state computes none ("What the model leaves unranked"). Hypotheses
//! whose states differ only in their local tonic are one, and the state held holds the local tonics of all as one
//! set (decision 18).

use super::keys::Named;
use super::order::Order;
use super::state::ListenerState;
use crate::engine::decision::{Decided, Kept};
use crate::engine::fast_hash::FastHashMap;
use crate::engine::merged::merge_key;
use crate::engine::model::KeyHypothesisId;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::memory::key::play::Locals;

/// Returns what tells the state apart from others: all of it but its local tonics, which are held as one set.
pub fn identity(state: &ListenerState) -> ListenerState {
    ListenerState { play: state.play.with_locals(Locals::none()), ..*state }
}

/// A hypothesis held for its state, with the pasts merged into it.
pub struct Held {
    pub hypothesis: PendingKeyHypothesis,
    pub state: ListenerState,
    /// Its position among the hypotheses stated.
    pub stated: usize,
    /// The other hypotheses that left the state, each as the hypothesis it grew from at the slice before, in the
    /// order they were stored.
    pub pasts: Vec<KeyHypothesisId>,
}

/// Why a hypothesis stated is held after the slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// It is the first proposed that leaves its state.
    ForState,
    /// It is the first proposed to give its answer to the open questions of a state, and is carried beside the
    /// hypothesis held for that state (`answers`), at the position given among those held for their states.
    AsAnswer(u32),
}

/// Why a hypothesis stated is not held: another that leaves its state was proposed before it, and it is kept as a past of
/// that one, at the position given among the hypotheses held in the order proposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MergedInto(pub usize);

/// The hypotheses held after a slice, each with the reason.
pub type HeldAfter = Kept<Held, Stands>;

/// Groups the hypotheses by state and answer and returns one for each, in the order they were first proposed; the first
/// proposed of each is held. A hypothesis merged away brings its own past and the histories merged into it where
/// its segment opened. Also returns the hypotheses merged, by their positions among those stated.
pub fn by_state(
    pending: &Pending,
    stated: &Named,
    (order, slice): (Order, usize),
) -> (HeldAfter, Vec<(usize, MergedInto)>) {
    let stated = stated.as_slice();
    let mut merged: Vec<(Locals, Vec<PendingKeyHypothesis>)> = Vec::new();
    let mut index: FastHashMap<ListenerState, usize> = FastHashMap::default();
    let mut states: FastHashMap<ListenerState, usize> = FastHashMap::default();
    let decided = Decided::each(0..stated.len(), |&position| {
        let ((hypothesis, (state, _)), _) = &stated[position];
        if let Some(&at) = index.get(&identity(state)) {
            let (locals, others) = &mut merged[at];
            *locals = locals.union(state.play.locals);
            others.push(*hypothesis);
            return Err(MergedInto(at));
        }
        index.insert(identity(state), merged.len());
        merged.push((state.play.locals, Vec::new()));
        let (next, state) = (states.len(), state.without_answers());
        match states.get(&state) {
            Some(&at) => Ok(Stands::AsAnswer(at as u32)),
            None => {
                states.insert(state, next);
                Ok(Stands::ForState)
            }
        }
    });
    let mut merged = merged.into_iter();
    let held = decided.kept.map(|position| {
        let ((hypothesis, (state, _)), _) = stated[position];
        let (locals, others) = merged.next().expect("one for each hypothesis held");
        let state = ListenerState { play: state.play.with_locals(locals), ..state };
        let mut pasts = pasts_of(pending, &others);
        order.apply(&mut pasts, slice);
        Held { hypothesis, state, stated: position, pasts }
    });
    (held, decided.left_out)
}

/// Returns the pasts that the hypotheses merged into one bring to it: the history each grew from and those merged
/// into it where its segment opened, each history once, in the order they were stored.
fn pasts_of(pending: &Pending, lost: &[PendingKeyHypothesis]) -> Vec<KeyHypothesisId> {
    let mut pasts: Vec<KeyHypothesisId> = Vec::new();
    for hypothesis in lost.iter().filter(|h| h.parent != KeyHypothesisId::NONE) {
        pasts.push(hypothesis.parent);
        pasts.extend(opening_merged(pending, hypothesis).iter().copied());
    }
    pasts.sort_unstable_by_key(|past| past.0);
    pasts.dedup();
    pasts
}

/// Returns the histories merged into a proposed hypothesis where its segment opens at the slice, if it opens one.
pub fn opening_merged<'a>(pending: &'a Pending, hypothesis: &PendingKeyHypothesis) -> &'a [KeyHypothesisId] {
    if hypothesis.parent != hypothesis.previous {
        return &[];
    }
    let chord = pending.chord.get(hypothesis.reads).unit.chord;
    let key = merge_key(hypothesis.parent, &hypothesis.unit, &chord);
    pending.merged.get(&key).map_or(&[], Vec::as_slice)
}

/// Returns the pasts of a hypothesis held with those merged into it where its segment opens at the slice, each history
/// once, in the order they were stored.
pub fn with_opening(
    pending: &Pending,
    held: &PendingKeyHypothesis,
    mut pasts: Vec<KeyHypothesisId>,
) -> Vec<KeyHypothesisId> {
    pasts.extend_from_slice(opening_merged(pending, held));
    pasts.sort_unstable_by_key(|past| past.0);
    pasts.dedup();
    pasts
}
