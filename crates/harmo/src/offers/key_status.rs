//! Whether the key held at a moment is settled or open between rival keys.
//!
//! The beam a short time after a slice holds hypotheses in several keys. The key layer is **open**
//! at the slice when the best hypothesis holding another key falls within the interpretive margin
//! of the best hypothesis, and **settled** otherwise. The gap between the two is Temperley's
//! "top-two ratio" measure of tonal clarity, taken in the log scores of the search
//! (Temperley 2007, pp. 116–118): a passage is clear in key when its most probable key is much
//! more probable than the next.

use crate::engine::model::{Category, KeyHypothesisId, KeySegment};
use crate::heard::Heard;
use serde::Serialize;

/// The best hypothesis of the beam a short time after a slice, and the best one holding another key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyStatus {
    pub leader: KeyHypothesisId,
    pub rival: Option<KeyRival>,
}

/// The best hypothesis that holds another key than the leader's for the slice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyRival {
    pub hypothesis: KeyHypothesisId,
    /// The leader's score minus the rival's.
    pub gap: f32,
}

impl KeyStatus {
    /// Reports whether the rival key lies within `margin` of the leader.
    pub fn is_open(&self, margin: f32) -> bool {
        self.rival.is_some_and(|rival| rival.gap <= margin)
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

/// Returns the key status of the slice heard now from the latest beam heard.
pub fn key_status_at(heard: &Heard) -> Option<KeyStatus> {
    let (beam, at) = (heard.latest_beam()?, heard.now());
    let leader = beam.first()?;
    let key = heard.segment_at(leader, at)?.function.key;
    let best = heard.score(leader);
    let holds_other_key = |&hypothesis: &KeyHypothesisId| {
        heard.segment_at(hypothesis, at).is_some_and(|s| s.function.key != key)
    };
    let rival = beam
        .iter()
        .find(holds_other_key)
        .map(|hypothesis| KeyRival { hypothesis, gap: best - heard.score(hypothesis) });
    Some(KeyStatus { leader, rival })
}

/// Relates two readings of one slice in different keys.
pub fn key_rivalry(a: &KeySegment, b: &KeySegment) -> KeyRivalry {
    if a.heard.chord != b.heard.chord {
        KeyRivalry::DifferentChord
    } else if tonicizes(a, b) || tonicizes(b, a) {
        KeyRivalry::Scope
    } else if !is_applied(a) && !is_applied(b) {
        KeyRivalry::CommonChord
    } else {
        KeyRivalry::SameChord
    }
}

fn is_applied(segment: &KeySegment) -> bool {
    segment.function.category == Category::Applied
}

/// Reports whether `applied` tonicizes the tonic of the key that `local` is read in.
fn tonicizes(applied: &KeySegment, local: &KeySegment) -> bool {
    is_applied(applied) && applied.function.tonicized.is_some_and(|t| t.tonic == local.function.key.tonic)
}
