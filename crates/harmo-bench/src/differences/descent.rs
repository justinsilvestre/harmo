//! What became of each stored hypothesis's descendants:
//! the last slice at which one was still in the beam, the best final score among them,
//! and, when none reached the end, how the best of the last ones was pruned.

use harmo::engine::model::KeyHypothesisId;
use harmo::engine::search::Analysis;
use harmo::engine::search::pruning::Pruned;

/// How the last descendants of a hypothesis left the beam: the best of the hypotheses
/// pruned at the slice after the last one at which a descendant was kept.
#[derive(Clone, Copy, Debug)]
pub struct Death {
    /// Its rank among all the hypotheses that competed for the beam at that slice.
    pub rank: usize,
    /// The slice at which it was dropped.
    pub slice: u32,
    /// The score of its complete interpretation.
    pub score: f32,
    /// How far its score fell below the best of the beam at that slice.
    pub gap: f32,
    /// Whether the limit on chord hypotheses, rather than the beam width, dropped it.
    pub is_chord_limit: bool,
}

/// The fate of every stored hypothesis's descendants, the hypothesis included, by its index.
pub struct Descent {
    /// The slice at which each hypothesis was stored.
    pub slice: Vec<u32>,
    /// The last slice at which a descendant was in the beam.
    pub last_slice: Vec<u32>,
    /// The best final score of a descendant that lasts to the end, or negative infinity.
    pub best_final: Vec<f32>,
    /// How the descendants left the beam, when none lasted to the end and pruning was recorded.
    pub death: Vec<Option<Death>>,
}

impl Descent {
    pub fn of(analysis: &Analysis) -> Descent {
        let store = &analysis.layers.key;
        let slice = slices_stored(&analysis.layers.key.slice_starts, store.len());
        let mut descent = Descent {
            last_slice: slice.clone(),
            best_final: vec![f32::NEG_INFINITY; store.len()],
            death: leaf_deaths(analysis),
            slice,
        };
        for &(hypothesis, score) in &analysis.settled {
            descent.best_final[hypothesis.0 as usize] = score;
        }
        for child in (0..store.len()).rev() {
            let parent = store.hypotheses[child].parent;
            if parent != KeyHypothesisId::NONE {
                descent.inherit(parent.0 as usize, child);
            }
        }
        descent
    }

    /// Folds a child's fate into its parent's: the later survival wins,
    /// and at equal survival the better-ranked death.
    fn inherit(&mut self, parent: usize, child: usize) {
        self.best_final[parent] = self.best_final[parent].max(self.best_final[child]);
        let (mine, theirs) = (self.last_slice[parent], self.last_slice[child]);
        let is_better_death = match (self.death[parent], self.death[child]) {
            (Some(a), Some(b)) => b.rank < a.rank,
            (None, theirs) => theirs.is_some(),
            _ => false,
        };
        if theirs > mine || (theirs == mine && is_better_death) {
            self.last_slice[parent] = theirs;
            self.death[parent] = self.death[child];
        }
    }
}

fn slices_stored(starts: &[u32], count: usize) -> Vec<u32> {
    let mut slice = vec![0; count];
    for (index, &start) in starts.iter().enumerate() {
        let end = starts.get(index + 1).map_or(count, |&e| e as usize);
        slice[start as usize..end].fill(index as u32);
    }
    slice
}

/// Returns, for each hypothesis, the best-ranked of its children that pruning dropped.
fn leaf_deaths(analysis: &Analysis) -> Vec<Option<Death>> {
    let mut deaths: Vec<Option<Death>> = vec![None; analysis.layers.key.len()];
    for (slice, dropped) in analysis.pruned.iter().enumerate() {
        let best = analysis.layers.key.ranking(slice).and_then(|r| r.first());
        let Some(best) = best.map(|b| analysis.layers.score(b)) else {
            continue;
        };
        for pruned in dropped.iter().filter(|p| p.parent != KeyHypothesisId::NONE) {
            let entry = &mut deaths[pruned.parent.0 as usize];
            if entry.is_none_or(|d| pruned.rank < d.rank) {
                *entry = Some(death(pruned, slice, best));
            }
        }
    }
    deaths
}

/// Describes the drop of a hypothesis at `slice`, given the best score of the beam there.
pub fn death(pruned: &Pruned, slice: usize, best: f32) -> Death {
    let is_chord_limit = pruned.cause.name() == "chord_hypothesis_width";
    let (rank, score) = (pruned.rank, pruned.score);
    Death { rank, slice: slice as u32, score, gap: best - score, is_chord_limit }
}
