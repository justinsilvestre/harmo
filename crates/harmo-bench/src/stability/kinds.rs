//! Sorts the changes of the key held at the moment by how they arise.
//!
//! A change of the key held at the moment can be a change that the best hypothesis makes itself,
//! reading the moment before in the old key and this moment in the new one,
//! or a change of best hypothesis, where the new best already reads the moment before in the new key.
//! Either may be undone soon after, when the key held returns to the key it left.

use crate::runner::{BenchPiece, EvalConfig};
use harmo::engine::history::segment_at;
use harmo::engine::search::Analysis;
use harmo::heard::lagged_slice;
use harmo::score::frames::{FRAME, frame_slices};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use serde::{Deserialize, Serialize};

/// A change that the key held returns from within this many quarter notes is undone.
pub const UNDONE_WITHIN: f64 = 4.0;

/// Counts of the changes of the key held at the moment, by kind.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct NowKeyChanges {
    /// Changes that the best hypothesis makes itself, between the two moments.
    pub within_hypothesis: u64,
    /// Changes in an excursion that the key held returns from within `UNDONE_WITHIN`:
    /// the change away, any changes before the return, and the return itself.
    pub undone: u64,
}

impl NowKeyChanges {
    pub fn merge(&mut self, other: &NowKeyChanges) {
        self.within_hypothesis += other.within_hypothesis;
        self.undone += other.undone;
    }
}

/// Sorts the changes of the key held at the moment over the frames that `expert` labels,
/// counted as `stability` counts them.
pub fn now_key_changes(
    analysis: &Analysis,
    piece: &BenchPiece,
    (expert, now): (&[Option<Label>], &[Option<Label>]),
    config: &EvalConfig,
) -> NowKeyChanges {
    let keys: Vec<Option<Key>> = expert.iter().zip(now).map(|(e, n)| e.and(*n).map(|l| l.key)).collect();
    let changes: Vec<usize> = (1..keys.len()).filter(|&f| is_change(&keys, f)).collect();
    let frame_slice = frame_slices(&piece.slices, keys.len());
    let is_within = |&&frame: &&usize| {
        let (p, s) = (frame_slice[frame - 1], frame_slice[frame]);
        let beam = analysis.layers.key.ranking(lagged_slice(&piece.slices, s, config.offers.offer_lag));
        let leader = beam.and_then(|b| b.first());
        let key_before = leader.and_then(|h| segment_at(analysis, h, p)).map(|seg| seg.function.key);
        key_before == keys[frame - 1]
    };
    NowKeyChanges {
        within_hypothesis: changes.iter().filter(is_within).count() as u64,
        undone: undone_changes(&keys, &changes),
    }
}

pub(crate) fn is_change(keys: &[Option<Key>], frame: usize) -> bool {
    matches!((keys[frame - 1], keys[frame]), (Some(a), Some(b)) if a != b)
}

/// Counts the changes that belong to an excursion the keys return from within `UNDONE_WITHIN`.
/// An excursion runs on consecutive frames that all have a key.
pub(crate) fn undone_changes(keys: &[Option<Key>], changes: &[usize]) -> u64 {
    let reach = (UNDONE_WITHIN / FRAME).round() as usize;
    let mut undone = vec![false; keys.len()];
    for &start in changes {
        let left = keys[start - 1];
        let horizon = (start + reach).min(keys.len() - 1);
        let mut frame = start;
        while frame < horizon && keys[frame + 1].is_some() {
            frame += 1;
            if keys[frame] == left {
                (start..=frame).for_each(|f| undone[f] = true);
                break;
            }
        }
    }
    changes.iter().filter(|&&f| undone[f]).count() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(names: &[&str]) -> Vec<Option<Key>> {
        names.iter().map(|n| (*n != "-").then(|| Key::parse(n, "major").unwrap())).collect()
    }

    fn undone(names: &[&str]) -> u64 {
        let keys = keys(names);
        let changes: Vec<usize> = (1..keys.len()).filter(|&f| is_change(&keys, f)).collect();
        undone_changes(&keys, &changes)
    }

    #[test]
    fn a_return_undoes_the_change_away_and_itself() {
        assert_eq!(undone(&["C", "G", "G", "C"]), 2);
    }

    #[test]
    fn a_change_that_is_kept_is_not_undone() {
        assert_eq!(undone(&["C", "G", "G", "G"]), 0);
    }

    #[test]
    fn a_frame_without_a_key_ends_the_excursion() {
        assert_eq!(undone(&["C", "G", "-", "C"]), 0);
    }

    #[test]
    fn a_return_later_than_the_limit_does_not_undo() {
        let mut names = vec!["C"];
        names.extend(std::iter::repeat_n("G", 40));
        names.push("C");
        assert_eq!(undone(&names), 0);
    }

    #[test]
    fn merging_adds_each_kind() {
        let mut changes = NowKeyChanges { within_hypothesis: 1, undone: 2 };
        changes.merge(&NowKeyChanges { within_hypothesis: 3, undone: 4 });
        assert_eq!(changes, NowKeyChanges { within_hypothesis: 4, undone: 6 });
    }
}
