//! Whether the key held at a moment is settled or open between rival keys.
//!
//! The beam a short time after a slice holds hypotheses in several keys. The key layer is **open**
//! at the slice when the best hypothesis holding another key falls within the interpretive margin
//! of the best hypothesis, and **settled** otherwise. The gap between the two is Temperley's
//! "top-two ratio" measure of tonal clarity, taken in the log scores of the search
//! (Temperley 2007, pp. 116–118): a passage is clear in key when its most probable key is much
//! more probable than the next.

pub mod states;

use crate::engine::model::{Category, KeyHypothesisId, KeySegment};
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use crate::theory::label::Label;
use serde::Serialize;

/// The best hypothesis of the beam a short time after a slice, and the best one holding another key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyStatus {
    pub leader: KeyHypothesisId,
    pub rival: Option<KeyRival>,
    /// In the search that holds a listener state, whether the readings offered hold more than one key, which
    /// decides whether the key is open in place of the rival's gap (`states`).
    pub open_by_states: Option<bool>,
}

/// The best hypothesis that holds another key than the leader's for the slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyRival {
    pub hypothesis: KeyHypothesisId,
    /// The leader's score minus the rival's.
    pub gap: f32,
    /// The reading offered in the rival key, where it may name another key than its hypothesis holds, as the other
    /// answer to a local tonic held within a key does (`states`).
    pub reading: Option<Label>,
}

impl KeyStatus {
    /// Reports whether the rival key lies within `margin` of the leader, or, in the search that holds a listener
    /// state, whether the readings offered hold another key, whatever the margin.
    pub fn is_open(&self, margin: f32) -> bool {
        self.open_by_states.unwrap_or_else(|| self.rival.is_some_and(|rival| rival.gap <= margin))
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

/// Returns the key status of the slice heard now under `config`: where the listener states offer the readings, from
/// the readings offered (`states`); otherwise from the latest beam heard (`key_status_at`).
pub fn key_status_with(heard: &Heard, config: &OfferConfig) -> Option<KeyStatus> {
    match config.offers_by_states(heard) {
        true => states::key_status_by_states(heard, config),
        false => key_status_at(heard),
    }
}

/// Returns the key status of the slice heard now from the latest beam heard.
pub fn key_status_at(heard: &Heard) -> Option<KeyStatus> {
    let (beam, at) = (heard.latest_beam()?, heard.now());
    let leader = beam.first()?;
    let key = heard.segment_at(leader, at)?.function.key;
    let best = heard.score(leader);
    let holds_other_key = |&hypothesis: &KeyHypothesisId| {
        heard.segment_at(hypothesis, at).is_some_and(|s| s.function.key != key)
    };
    let rival = beam.iter().find(holds_other_key).map(|hypothesis| KeyRival {
        hypothesis,
        gap: best - heard.score(hypothesis),
        reading: None,
    });
    Some(KeyStatus { leader, rival, open_by_states: None })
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
