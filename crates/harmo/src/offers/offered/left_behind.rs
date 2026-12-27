//! The readings withheld because their key has been left behind (docs/design/listener-state.md, "A key left behind"): the
//! music has gone on in the key of a cadence, and nothing heard by the report point shows the key again.
//!
//! It acts on the finished list and ends no history, so a history that holds the key may still be offered from once the key
//! shows itself again.

use crate::engine::decision::{Decided, Kept, Reason, fails};
use crate::engine::rule::Citation;
use crate::heard::Heard;
use crate::offers::beat::BEAT_LEVEL;
use crate::offers::offered::by_states::Given;
use crate::offers::order::cost::Removal;
use crate::rules::key::left_behind::ChordsStated;
use crate::rules::sources::{ALDWELL_SCHACHTER_CADWALLADER_2019, KOSTKA_PAYNE_ALMEN_2023};
use crate::theory::key::Key;

/// The test that withholds a reading, with its sources.
pub const LEFT_BEHIND: Removal = Removal {
    id: "offers.key_left_behind",
    summary: "Withholds a reading in a key that the music has left behind. Once a cadence has arrived in another key, a key held \
              before is left behind where the new key's own dominant leads to its tonic again, by a seventh chord, a \
              leading-tone chord, or a triad that the old key lacks. It stays so until its own dominant sounds as a seventh \
              chord, a leading-tone chord or a triad with a leading tone that the new key lacks, its augmented sixth sounds, \
              its tonic follows its dominant, or its tonic sounds in root position where the new key lacks it. The chords \
              before such a sign are offered in it again, back to the last one on a beat that it lacks. A key a fifth from the \
              new one is not left behind, and nothing is withheld where no reading in the new key is offered.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 248 (\"no temporary tonic can long function as such without the participation of its own dominant\"); \
                      p. 252 (the return, by the I chord \"in a place of some prominence\" or by the dominant seventh, whose 4 \
                      \"helps to neutralize the temporary key\"; \"a double meaning: I of V and V of I\")",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 304 (the change placed by backing up from the first chord of the new key); p. 383 (the augmented sixth \
                      makes a modulation clear)",
        },
    ],
    provenance: "measured by the bench on tune, 975 pieces, against main b5fde37d: 4.20 doubtful readings a moment against 4.26, an \
                 acceptable whole reading lost at 0.004 points of the music, and both experts' keys as often",
};

/// Why a reading is withheld: the music has left its key for the key of a cadence, in which another reading is offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeftBehind {
    pub key: Key,
    pub cadence: Key,
    /// The slice since which the key is left behind: the chord there told that the music goes on in the key of the cadence.
    pub since: usize,
}

impl Reason for LeftBehind {
    fn rule(&self) -> &'static str {
        LEFT_BEHIND.id
    }
}

/// Withholds the readings whose key has been left behind, where a reading in the key of the cadence is offered beside them.
pub fn withhold<K>(heard: &Heard, listed: Kept<Given, K>) -> Decided<Given, (K, ()), LeftBehind> {
    let behind = heard.keys_behind(heard.now()).unwrap_or_default();
    let is_heard_on =
        |cadence: &Key| listed.iter().any(|(given, _)| given.label().key.tonic == cadence.tonic);
    let cadence = behind.cadence.filter(is_heard_on);
    let left = |key: Key| behind.has_left(key) && !shows_itself_again(heard, key);
    let decide = |given: &Given| {
        let key = given.label().key;
        match cadence {
            Some(cadence) => fails(left(key), || LeftBehind { key, cadence, since: left_since(heard, key) }),
            None => Ok(()),
        }
    };
    listed.then(decide, None)
}

/// Returns the slice since which a key that is left behind at the moment has been so.
fn left_since(heard: &Heard, key: Key) -> usize {
    let is_left = |&at: &usize| heard.keys_behind(at).is_some_and(|behind| behind.has_left(key));
    (0..=heard.now()).rev().take_while(is_left).last().unwrap_or(heard.now())
}

/// Whether the key left behind shows itself again by the report point, with no chord on a beat from the moment up to there that it lacks.
/// Off the beat, passing notes often make a chord by chance.
/// The chords before its sign are then common chords, and the change is placed by backing up from the sign (Kostka, Payne
/// and Almén 2023, p. 304).
fn shows_itself_again(heard: &Heard, key: Key) -> bool {
    for at in heard.now()..=heard.last() {
        if at > heard.now() && heard.keys_behind(at).is_some_and(|behind| behind.is_back(key)) {
            return true;
        }
        let slice = &heard.slices()[at];
        if slice.metric_level >= BEAT_LEVEL && ChordsStated::by(&slice.notes).contradict(key.tonic) {
            return false;
        }
    }
    false
}
