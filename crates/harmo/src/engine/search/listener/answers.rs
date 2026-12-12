//! The answers to a state's open questions, held as a set (docs/design/listener-state.md, principle 3 and
//! decision 1). Hypotheses that leave the same state and differ only in their answers
//! (`ListenerState::without_answers`) are one state, counted once against the safety stop. The best-scoring of
//! them stands for the state; the best-scoring hypothesis of each other answer is carried beside it, with the
//! pasts of the hypotheses merged into it. Each answer is stored, extended at each slice and opens new readings
//! as any hypothesis held does, so that it keeps its own score, to order the readings offered, its own past, to
//! trace them, and its own future: score decides only their order. The tests of entry read every key in play
//! rather than the key a chord is named in (`search::exits`), so that a new reading enters alike after every
//! answer to that question.
//!
//! Where a later event bears on the answers differently, the extension of an answer leaves another state than
//! that of the hypothesis held, and it is held for that state: the question splits there.
//!
//! Where a hypothesis opens a new reading, the answers carried beside the history it opens after are also kept
//! among its pasts, at their standing below it, as are the histories merged where it opens.

use super::merge::{Held, identity, opening_merged};
use super::opening::Stated;
use super::state::ListenerState;
use crate::engine::fast_hash::FastHashMap;
use crate::engine::merged::Merged;
use crate::engine::model::KeyHypothesisId;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};

/// The answers carried beside each hypothesis stored at the slice before, by its id: each answer's stored
/// hypothesis, with how far below the one held it scored.
pub type Carried = FastHashMap<KeyHypothesisId, Vec<Merged>>;

/// Splits the hypotheses held, one for each state with its answer, best first, into those held for their
/// states, best first, and the answers carried beside them, best first, each with the position of the one held
/// for its state.
pub fn carry(held: Vec<Held>) -> (Vec<Held>, Vec<(usize, Held)>) {
    let mut states: FastHashMap<ListenerState, usize> = FastHashMap::default();
    let (mut kept, mut beside) = (Vec::new(), Vec::new());
    for h in held {
        match states.get(&h.state.without_answers()) {
            Some(&at) => beside.push((at, h)),
            None => {
                states.insert(h.state.without_answers(), kept.len());
                kept.push(h);
            }
        }
    }
    (kept, beside)
}

/// Returns, for each hypothesis held, by its state with its answer, the answers carried beside the histories that
/// it and the hypotheses merged into it open after, and beside those merged into them where they open, each at
/// its standing below the one held.
pub fn carried_pasts_of(
    pending: &Pending,
    stated: &[Stated],
    (held, carried): (&[Held], &Carried),
) -> FastHashMap<ListenerState, Vec<Merged>> {
    let mut found: FastHashMap<ListenerState, Vec<Merged>> = FastHashMap::default();
    if carried.is_empty() {
        return found;
    }
    let scores: FastHashMap<ListenerState, f32> =
        held.iter().map(|h| (identity(&h.state), h.score)).collect();
    for (hypothesis, (state, _)) in stated {
        let Some(&score) = scores.get(&identity(state)) else { continue };
        let pasts = carried_pasts(pending, hypothesis, carried, score - pending.score(hypothesis));
        if !pasts.is_empty() {
            found.entry(identity(state)).or_default().extend(pasts);
        }
    }
    found
}

/// Returns the answers carried beside the history a hypothesis opens after, and beside those merged into it
/// where it opens, each at its standing below the hypothesis held for its state, given that it scored `below`
/// that one.
fn carried_pasts(
    pending: &Pending,
    hypothesis: &PendingKeyHypothesis,
    carried: &Carried,
    below: f32,
) -> Vec<Merged> {
    if hypothesis.parent != hypothesis.previous {
        return Vec::new();
    }
    let beside = |history: KeyHypothesisId, deficit: f32| {
        let answers = carried.get(&history).map_or(&[][..], Vec::as_slice);
        answers.iter().map(move |a| Merged { hypothesis: a.hypothesis, deficit: deficit + a.deficit })
    };
    let mut found: Vec<Merged> = beside(hypothesis.parent, below).collect();
    for history in opening_merged(pending, hypothesis) {
        found.extend(beside(history.hypothesis, below + history.deficit));
    }
    found
}
