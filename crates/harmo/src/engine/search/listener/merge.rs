//! One hypothesis per listener state: the best-scoring of those that leave a state is held, and the others are
//! kept as its pasts (principle 5 of docs/design/listener-state.md).

use super::opening::Stated;
use super::state::ListenerState;
use crate::engine::fast_hash::FastHashMap;
use crate::engine::merged::{Merged, merge_key};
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
/// proposed is held. A hypothesis merged away brings its own past and the histories merged into it where its
/// segment opened, each at its standing below the one held: how far it scored below that one, plus how far below
/// it each history merged into it led in.
pub fn by_state(pending: &Pending, stated: Vec<Stated>) -> Vec<Held> {
    let mut held: Vec<Held> = Vec::new();
    let mut others: Vec<Vec<(f32, PendingKeyHypothesis)>> = Vec::new();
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
            others[at].push((best.score, best.hypothesis));
            (best.hypothesis, best.score) = (hypothesis, score);
        } else {
            others[at].push((score, hypothesis));
        }
    }
    for (h, lost) in held.iter_mut().zip(others) {
        h.pasts = pasts_of(pending, h.score, &lost);
    }
    held.sort_by(|a, b| b.score.total_cmp(&a.score));
    held
}

/// Returns the pasts that the hypotheses merged into one scoring `score` bring to it, each history once at its
/// best standing, best first.
fn pasts_of(pending: &Pending, score: f32, lost: &[(f32, PendingKeyHypothesis)]) -> Vec<Merged> {
    let mut best: FastHashMap<KeyHypothesisId, f32> = FastHashMap::default();
    let mut add = |hypothesis: KeyHypothesisId, deficit: f32| {
        let standing = best.entry(hypothesis).or_insert(deficit);
        *standing = standing.min(deficit);
    };
    for (lost_score, hypothesis) in lost.iter().filter(|(_, h)| h.parent != KeyHypothesisId::NONE) {
        let below = score - lost_score;
        add(hypothesis.parent, below);
        for merged in opening_merged(pending, hypothesis) {
            add(merged.hypothesis, below + merged.deficit);
        }
    }
    let mut pasts: Vec<Merged> =
        best.into_iter().map(|(hypothesis, deficit)| Merged { hypothesis, deficit }).collect();
    pasts.sort_by(|a, b| a.deficit.total_cmp(&b.deficit).then(a.hypothesis.0.cmp(&b.hypothesis.0)));
    pasts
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
