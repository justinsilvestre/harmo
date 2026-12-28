//! What every history hears of the keys at once at a slice, from what the notes show or one history heard: the keys that
//! signs have settled the opening reading on, the keys given up, and those that may come back
//! (`engine::search::listener::opening`, `engine::search::listener::given_up`). The search keeps it for each slice, since
//! no history's own step gives it (docs/design/explanations.md).

use super::KeyPlay;
use super::change::SettledBy;
use crate::engine::model::KeyHypothesisId;
use crate::memory::key::key_set::KeySet;
use crate::rules::grounds::ChordHeld;
use crate::rules::key::given_up::KeysLeft;
use crate::theory::key::Key;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeardByAll {
    /// The keys that signs have settled the opening reading on up to the slice, the home key first.
    pub settled: Vec<SettledForAll>,
    /// The keys given up at the slice.
    pub left: Vec<KeysLeft>,
    /// The keys that no history holds established after the slice and that may come back.
    pub given_up: KeySet,
}

/// A key that a sign settled the opening reading on for every history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettledForAll {
    pub key: Key,
    /// The slice of the sign.
    pub at: u32,
    pub with: SettledWith,
}

/// How a key was settled for every history.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettledWith {
    /// By a sign that a history heard which held the key: the hypothesis that it grew from, and its chord.
    Sign { by: SettledBy, after: KeyHypothesisId, chord: ChordHeld },
    /// Beside the keys that signs settled there: the music opened on its tonic, and it has the tonic of each as a chord.
    OpeningTonic,
}

impl HeardByAll {
    /// Returns the keys in play for a history once it has heard what every history hears at the slice, after its own chord.
    pub fn after(&self, play: KeyPlay) -> KeyPlay {
        let settled = self.settled.iter().any(|settled| settled.key == play.established);
        let play = if settled { play.settled_with_all() } else { play };
        self.left.iter().fold(play, |play, left| play.giving_up(left)).may_return_to(self.given_up)
    }

    /// The bytes it takes, for a report.
    pub fn size(&self) -> usize {
        size_of::<HeardByAll>() + size_of_val(&self.settled[..]) + size_of_val(&self.left[..])
    }
}
