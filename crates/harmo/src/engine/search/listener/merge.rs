//! One hypothesis per listener state: the best-scoring of those that leave a state is held, and the others are
//! kept as its pasts (principle 5 of docs/design/listener-state.md).

use super::opening::Stated;
use super::state::ListenerState;
use crate::engine::fast_hash::FastHashMap;
use crate::engine::merged::Merged;
use crate::engine::model::KeyHypothesisId;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};

/// A hypothesis held for its state, with the pasts merged into it.
pub struct Held {
    pub hypothesis: PendingKeyHypothesis,
    pub state: ListenerState,
    pub score: f32,
    /// The other hypotheses that left the state, each as the hypothesis it grew from at the slice before,
    /// with how far below the one held it scored, best first.
    pub pasts: Vec<Merged>,
}

/// Groups the hypotheses by state and returns one for each, best-scoring first; of equal scores, the first
/// proposed is held.
pub fn by_state(pending: &Pending, stated: Vec<Stated>) -> Vec<Held> {
    let mut held: Vec<Held> = Vec::new();
    let mut others: Vec<Vec<(f32, KeyHypothesisId)>> = Vec::new();
    let mut index: FastHashMap<ListenerState, usize> = FastHashMap::default();
    for (hypothesis, (state, _)) in stated {
        let score = pending.score(&hypothesis);
        let Some(&at) = index.get(&state) else {
            index.insert(state, held.len());
            held.push(Held { hypothesis, state, score, pasts: Vec::new() });
            others.push(Vec::new());
            continue;
        };
        let best = &mut held[at];
        if score > best.score {
            others[at].push((best.score, best.hypothesis.parent));
            (best.hypothesis, best.score) = (hypothesis, score);
        } else {
            others[at].push((score, hypothesis.parent));
        }
    }
    for (h, lost) in held.iter_mut().zip(others) {
        let past =
            |(score, hypothesis): (f32, KeyHypothesisId)| Merged { hypothesis, deficit: h.score - score };
        h.pasts = lost.into_iter().filter(|(_, parent)| *parent != KeyHypothesisId::NONE).map(past).collect();
        h.pasts.sort_by(|a, b| a.deficit.total_cmp(&b.deficit));
    }
    held.sort_by(|a, b| b.score.total_cmp(&a.score));
    held
}
