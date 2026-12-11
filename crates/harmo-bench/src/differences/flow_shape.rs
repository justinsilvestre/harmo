//! Names how a reading differs from the expert's label in the terms of the inspection of round 24:
//! for the key, how the reading's key stands to the expert's keys before and after,
//! and for a chord in the right key, whether only the inversion differs.

use harmo::theory::key::Key;
use harmo::theory::label::Label;

pub const NO_READING: &str = "no reading";
pub const ONLY_INVERSION: &str = "in the key: only the inversion";
pub const ANOTHER_CHORD: &str = "in the key: another chord";
pub const BOTH_SIDES: &str = "key: the key on both sides (the excursion is not taken)";
pub const NEXT_EARLY: &str = "key: the next key, taken early";
pub const PREVIOUS_LATE: &str = "key: the previous key, kept late";
pub const ANOTHER_KEY: &str = "key: another key";

/// The expert's nearest other key before and after each frame.
pub struct NeighbourKeys {
    before: Vec<Option<Key>>,
    after: Vec<Option<Key>>,
}

impl NeighbourKeys {
    /// Finds, for each frame, the last key before it and the first key after it that differ from
    /// the expert's key at the frame, skipping frames the expert does not label.
    pub fn new(expert: &[Option<Label>]) -> NeighbourKeys {
        let keys: Vec<Option<Key>> = expert.iter().map(|l| l.map(|l| l.key)).collect();
        let before = nearest_other(keys.iter().copied());
        let mut after = nearest_other(keys.iter().rev().copied());
        after.reverse();
        NeighbourKeys { before, after }
    }
}

/// Returns, for each key in order, the most recent earlier key that differs from it.
fn nearest_other(keys: impl Iterator<Item = Option<Key>>) -> Vec<Option<Key>> {
    let (mut current, mut previous): (Option<Key>, Option<Key>) = (None, None);
    let mut nearest = Vec::new();
    for key in keys {
        if let Some(key) = key.filter(|k| Some(*k) != current) {
            previous = current;
            current = Some(key);
        }
        nearest.push(if key.is_some() { previous } else { None });
    }
    nearest
}

/// Names how `engine` differs from `expert` at `frame`; call it only where they differ.
pub fn shape_of(
    expert: &Label,
    engine: Option<&Label>,
    neighbours: &NeighbourKeys,
    frame: usize,
) -> &'static str {
    let Some(engine) = engine else {
        return NO_READING;
    };
    if engine.key == expert.key {
        let same_chord = (engine.root, engine.quality, engine.secondary)
            == (expert.root, expert.quality, expert.secondary);
        return if same_chord { ONLY_INVERSION } else { ANOTHER_CHORD };
    }
    let key = Some(engine.key);
    match (key == neighbours.before[frame], key == neighbours.after[frame]) {
        (true, true) => BOTH_SIDES,
        (false, true) => NEXT_EARLY,
        (true, false) => PREVIOUS_LATE,
        (false, false) => ANOTHER_KEY,
    }
}
