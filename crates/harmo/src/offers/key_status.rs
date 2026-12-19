//! Whether the key held at a moment is settled or open between rival keys (`states`).

pub mod states;

use crate::engine::model::{Category, KeyHypothesisId, KeySegment};
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use crate::theory::label::Label;
use serde::Serialize;

/// The hypothesis that offers the first reading of a slice, and the first one that offers a reading in another key.
/// The key is open where there is such a rival.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyStatus {
    pub leader: KeyHypothesisId,
    pub rival: Option<KeyRival>,
}

/// The first hypothesis that offers a reading in another key than the leader's for the slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyRival {
    pub hypothesis: KeyHypothesisId,
    /// The reading offered in the rival key, which may name another key than its hypothesis holds, as the other
    /// answer to a local tonic held within a key does (`states`).
    pub reading: Label,
}

impl KeyStatus {
    /// Reports whether the readings offered hold another key than the first reading's.
    pub fn is_open(&self) -> bool {
        self.rival.is_some()
    }
}

/// How the readings of one slice in two rival keys relate.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyRivalry {
    /// The same chord, applied in one key and diatonic in the key it tonicizes, as V/V in C against V in G:
    /// tonicization against modulation (Kostka, Payne and Almén 2023, pp. 298–299).
    Scope,
    /// The same chord, read without a tonicization in both keys, as I in C against IV in G:
    /// a chord common to both keys (Kostka, Payne and Almén 2023, pp. 302–303).
    CommonChord,
    /// The same chord, related in some other way, such as a chord applied from both keys.
    SameChord,
    /// Different chords.
    DifferentChord,
}

impl KeyRivalry {
    pub fn name(self) -> &'static str {
        match self {
            KeyRivalry::Scope => "tonicization or modulation",
            KeyRivalry::CommonChord => "common chord",
            KeyRivalry::SameChord => "same chord",
            KeyRivalry::DifferentChord => "different chord",
        }
    }
}

/// Returns the key status of the slice heard now under `config`, from the readings offered (`states`).
pub fn key_status_with(heard: &Heard, config: &OfferConfig) -> Option<KeyStatus> {
    states::key_status_by_states(heard, config)
}

/// Relates two readings of one slice in different keys.
pub fn key_rivalry(a: &KeySegment, b: &KeySegment) -> KeyRivalry {
    let reading = |s: &KeySegment| {
        let tonicized = s.function.tonicized.filter(|_| s.function.category == Category::Applied);
        (s.heard.chord, s.function.key, tonicized)
    };
    rivalry(reading(a), reading(b))
}

/// Relates two readings offered for one slice in different keys, as `key_rivalry` relates two segments.
pub fn label_rivalry(a: &Label, b: &Label) -> KeyRivalry {
    rivalry((a.chord(), a.key, a.tonicized), (b.chord(), b.key, b.tonicized))
}

/// A reading's chord, its key, and the key it tonicizes where it is an applied chord.
type Reading = (Chord, Key, Option<Key>);

fn rivalry(a: Reading, b: Reading) -> KeyRivalry {
    if a.0 != b.0 {
        KeyRivalry::DifferentChord
    } else if tonicizes(a, b) || tonicizes(b, a) {
        KeyRivalry::Scope
    } else if a.2.is_none() && b.2.is_none() {
        KeyRivalry::CommonChord
    } else {
        KeyRivalry::SameChord
    }
}

/// Reports whether `applied` tonicizes the tonic of the key that `local` is read in.
fn tonicizes(applied: Reading, local: Reading) -> bool {
    applied.2.is_some_and(|t| t.tonic == local.1.tonic)
}
