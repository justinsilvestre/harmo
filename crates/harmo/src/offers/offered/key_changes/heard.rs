//! What every history has made, two bars later, of the turns to another key it heard: whether it is still away from the key it
//! left, and with which other histories it has come to the same state.

use crate::engine::model::KeyHypothesisId;
use crate::heard::{Heard, lagged_slice};
use crate::offers::told::histories_before;
use crate::theory::key::Key;

/// How long after a turn it is judged, in quarter notes: two bars of four, as the readings offered are.
const JUDGED_AFTER: f64 = 8.0;
const EPSILON: f64 = 1e-6;

/// Turns from one key to another, heard at the slices given, by histories that have come to the same state.
#[derive(Clone, Debug, PartialEq)]
pub struct Together {
    pub from: Key,
    pub to: Key,
    pub slices: Vec<usize>,
}

/// For each slice, the turns heard there that some history has not taken back two bars later.
pub struct TurnsHeard {
    by_slice: Vec<Vec<Together>>,
}

/// The turns between two keys that the histories of one state heard and have not taken back.
#[derive(Clone, Copy, PartialEq)]
struct Kept {
    from: Key,
    to: Key,
    back: Back,
}

/// The turns kept by the states of a slice, in the order they were stored, the first of them numbered `first`.
#[derive(Default)]
struct States {
    first: usize,
    kept: Vec<Vec<Kept>>,
}

impl TurnsHeard {
    /// Finds them in all the music heard. What is found of a slice depends on nothing heard more than two bars after it.
    pub fn of(heard: &Heard) -> TurnsHeard {
        let slices = heard.slices();
        let mut by_slice = vec![Vec::new(); slices.len()];
        let mut states = States::default();
        let mut judged = 0;
        for at in 0..slices.len() {
            let first = states.first + states.kept.len();
            let stored = first..heard.first_stored_after(at) as usize;
            let since = slices.partition_point(|s| s.start < slices[at].start - JUDGED_AFTER - EPSILON);
            let kept = |id: usize| turns_kept(heard, KeyHypothesisId::new(id as u32), &states, at - since);
            states = States { first, kept: stored.map(kept).collect() };
            let is_last = at + 1 == slices.len();
            while judged <= at && (is_last || lagged_slice(slices, judged, JUDGED_AFTER) == at) {
                by_slice[judged] = together(&states, judged, at);
                judged += 1;
            }
        }
        TurnsHeard { by_slice }
    }

    /// Those of the moment, once as much music has been heard as they are judged on.
    pub fn at(&self, heard: &Heard) -> &[Together] {
        let judged_from = heard.slices()[heard.now()].start + JUDGED_AFTER + EPSILON;
        let is_judged = heard.is_over() || heard.end() > judged_from;
        if is_judged { &self.by_slice[heard.now()] } else { &[] }
    }
}

/// The turns that the histories of the state `hypothesis` have heard no more than `reach` slices back and not taken back, given
/// the states at the slice before. A history that goes back to the key it left takes the turn back.
fn turns_kept(heard: &Heard, hypothesis: KeyHypothesisId, before: &States, reach: usize) -> Vec<Kept> {
    let key = heard.segment(hypothesis).function.key;
    let mut kept: Vec<Kept> = Vec::new();
    let mut keep = |turn: Kept| match kept.iter_mut().find(|k| (k.from, k.to) == (turn.from, turn.to)) {
        Some(known) => known.back = known.back.with(turn.back),
        None => kept.push(turn),
    };
    for past in histories_before(heard, hypothesis).filter(|&past| past != KeyHypothesisId::NONE) {
        let left = heard.segment(past).function.key;
        for turn in &before.kept[past.0 as usize - before.first] {
            let back = turn.back.one_slice_on().within(reach);
            if (turn.from, turn.to) != (key, left) && !back.is_empty() {
                keep(Kept { back, ..*turn });
            }
        }
        if left != key {
            keep(Kept { from: left, to: key, back: Back::NOW });
        }
    }
    kept
}

/// The turns heard at slice `turned` that some of the states of slice `at` keep, each with the later ones between the same keys
/// that a state keeps with it.
fn together(states: &States, turned: usize, at: usize) -> Vec<Together> {
    let mut found: Vec<Kept> = Vec::new();
    for turn in states.kept.iter().flatten().filter(|turn| turn.back.holds(at - turned)) {
        let back = turn.back.within(at - turned);
        match found.iter_mut().find(|t| (t.from, t.to) == (turn.from, turn.to)) {
            Some(known) => known.back = known.back.with(back),
            None => found.push(Kept { back, ..*turn }),
        }
    }
    let slices = |back: Back| (turned..=at).filter(|&slice| back.holds(at - slice)).collect();
    found.iter().map(|turn| Together { from: turn.from, to: turn.to, slices: slices(turn.back) }).collect()
}

/// A set of slices, each given by how many slices back it lies. Two bars rarely hold more slices than it has room for, and turns
/// further back are then forgotten.
#[derive(Clone, Copy, PartialEq)]
struct Back([u128; 2]);

impl Back {
    const NOW: Back = Back([1, 0]);
    const ROOM: usize = 256;

    fn with(self, other: Back) -> Back {
        Back([self.0[0] | other.0[0], self.0[1] | other.0[1]])
    }

    fn one_slice_on(self) -> Back {
        Back([self.0[0] << 1, self.0[1] << 1 | self.0[0] >> 127])
    }

    /// Those no more than `reach` slices back.
    fn within(self, reach: usize) -> Back {
        let mask = |bits: usize| if bits >= 128 { u128::MAX } else { (1 << bits) - 1 };
        Back([self.0[0] & mask(reach + 1), self.0[1] & mask((reach + 1).saturating_sub(128))])
    }

    fn holds(self, back: usize) -> bool {
        back < Back::ROOM && self.0[back / 128] >> (back % 128) & 1 == 1
    }

    fn is_empty(self) -> bool {
        self.0 == [0, 0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slice_moves_back_over_the_middle_of_the_set() {
        let back = (0..130).fold(Back::NOW, |back, _| back.one_slice_on());
        assert!(back.holds(130) && !back.holds(129));
    }

    #[test]
    fn slices_beyond_the_reach_are_left_out() {
        let back = Back::NOW.one_slice_on().one_slice_on().with(Back::NOW);
        assert_eq!((back.within(1).holds(0), back.within(1).holds(2)), (true, false));
    }
}
