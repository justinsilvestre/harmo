//! The keys in which the opening may still be heard: those that some interpretation has held as its key at every slice from
//! the first. A sign may settle the opening on two keys at once (docs/design/listener-state.md, decision 61), and no single
//! history shows that the other is held as well.

use crate::heard::Heard;
use crate::memory::key::key_set::KeySet;
use crate::theory::key::Key;

/// The keys held since the opening, after each slice.
pub struct KeysSinceOpening {
    after: Vec<KeySet>,
}

impl KeysSinceOpening {
    /// Finds them after every slice heard.
    pub fn of(heard: &Heard) -> KeysSinceOpening {
        let mut after: Vec<KeySet> = Vec::new();
        for at in 0..heard.slices().len() {
            let held = keys_held(heard, at);
            after.push(after.last().map_or(held, |before| before.intersection(held)));
        }
        KeysSinceOpening { after }
    }

    /// The keys held since the opening as slice `at` arrives, the lowest on the line of fifths first: several while the opening
    /// is open between them, one once it has settled, and none where the music has left them all.
    pub fn before(&self, at: usize) -> impl Iterator<Item = Key> {
        let held = at.checked_sub(1).and_then(|before| self.after.get(before));
        held.copied().unwrap_or_default().iter()
    }
}

/// The keys established, or held as opening readings, in the interpretations held after slice `at`.
fn keys_held(heard: &Heard, at: usize) -> KeySet {
    let states = heard.beam(at).into_iter().flat_map(|beam| beam.iter());
    states.filter_map(|state| heard.keys_in_play(state)).map(|keys| keys.play.established).collect()
}
