//! The readings withheld because their key has been left behind (docs/design/listener-state.md, "A key left behind"): the
//! music has gone on in the key of a cadence, and nothing heard by the report point shows the key again.
//!
//! It acts on the finished list and ends no history, so a history that holds the key may still be offered from once the key
//! shows itself again.

use crate::engine::decision::{Decided, Kept, Reason, fails};
use crate::engine::rule::Citation;
use crate::heard::Heard;
use crate::offers::offered::by_states::Given;
use crate::offers::order::cost::Removal;
use crate::rules::key::left_behind::ChordsStated;
use crate::rules::sources::{
    ALDWELL_SCHACHTER_CADWALLADER_2019, BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023,
};
use crate::theory::key::Key;

/// The test that withholds a reading, with its sources.
pub const LEFT_BEHIND: Removal = Removal {
    id: "offers.key_left_behind",
    summary: "Withholds a reading in a minor key that the music has left behind. Once a cadence has arrived in another key, a minor key held \
              before is left behind where the music goes on in the new key: with the new key's own dominant, or with another \
              chord that the old key lacks, other than an applied chord of it or its Neapolitan. It stays so until its dominant \
              sounds as a seventh chord, a leading-tone chord or a triad with a leading tone that the new key lacks, its tonic \
              follows its dominant, or its tonic sounds in root position where the new key lacks it. The chords before such a sign are offered in it again, back to the last \
              one that it lacks. A key a fifth from the new one is never left behind, and nothing is withheld where no \
              reading in the new key is offered.",
    citations: &[
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 300 (raised 7 \"is so important in establishing a minor key\" that \"a strongly emphasized subtonic VII \
                      can undermine a minor key tonality\")",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "pp. 31, 265 (the minor mode \"tends to gravitate\" to its mediant, and \"can tonicize III without any \
                      accidentals\"); p. 248 (\"no temporary tonic can long function as such without the participation of its own dominant\"); \
                      p. 252 (the return, by the I chord \"in a place of some prominence\" or by the dominant seventh, whose 4 \
                      \"helps to neutralize the temporary key\"; \"a double meaning: I of V and V of I\")",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 299 (\"the consistent use of accidentals that distinguish the second key from the first key\"); p. 256 \
                      (an applied chord changes no tonic); p. 304 (the change placed by backing up from the first chord of the \
                      new key)",
        },
    ],
    provenance: "measured by the bench on tune, 975 pieces, against main b5fde37d: 4.19 doubtful readings a moment against 4.26, an \
                 acceptable whole reading at 91.07% of the music against 91.08%, and the reading two experts share as often",
};

/// Why a reading is withheld: the music has left its key for the key of a cadence, in which another reading is offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeftBehind {
    pub key: Key,
    pub cadence: Key,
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
            Some(cadence) => fails(left(key), || LeftBehind { key, cadence }),
            None => Ok(()),
        }
    };
    listed.then(decide, None)
}

/// Whether the key left behind shows itself again by the report point, with no chord from the moment up to there that it lacks.
/// The chords before its sign are then common chords, and the change is placed by backing up from the sign (Kostka, Payne
/// and Almén 2023, p. 304).
fn shows_itself_again(heard: &Heard, key: Key) -> bool {
    for at in heard.now()..=heard.last() {
        if at > heard.now() && heard.keys_behind(at).is_some_and(|behind| behind.is_back(key)) {
            return true;
        }
        if ChordsStated::by(&heard.slices()[at].notes).contradict(key.tonic) {
            return false;
        }
    }
    false
}
