//! Sorts the frames whose error kind is a key error into kinds of key difference,
//! so that key rules can be judged on the part that is error rather than labelling practice.
//! The split is for reports only: no rule and no figure of `bench` uses it.

pub mod tally;

use crate::differences::key::relation::is_tonicization_of;
use harmo::theory::label::Label;

/// The kinds of key difference, in their order of precedence: a frame takes the first that fits.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum KeySplitKind {
    /// The same chord, and the expert has the engine's key nearby: a change of key placed earlier or later.
    Pivot,
    /// The same chord, written by one side as an applied chord where the other reads it in the tonicized key.
    Applied,
    /// The same tonic in the other mode.
    Parallel,
    /// The frame lies in a key area of the reading ranked first at the end in which its tonic is never labelled.
    NoFooting,
    RestSameChord,
    RestChordDiffers,
}

pub const KEY_SPLIT_KINDS: [KeySplitKind; 6] = [
    KeySplitKind::Pivot,
    KeySplitKind::Applied,
    KeySplitKind::Parallel,
    KeySplitKind::NoFooting,
    KeySplitKind::RestSameChord,
    KeySplitKind::RestChordDiffers,
];

impl KeySplitKind {
    pub fn name(self) -> &'static str {
        match self {
            KeySplitKind::Pivot => "pivot placement",
            KeySplitKind::Applied => "applied chord against a key",
            KeySplitKind::Parallel => "parallel mode",
            KeySplitKind::NoFooting => "key with no footing",
            KeySplitKind::RestSameChord => "other, same chord",
            KeySplitKind::RestChordDiffers => "other, chord differs",
        }
    }

    /// Returns the name shown to readers. `name` stays as it is, since it keys the kinds in JSON output.
    pub fn label(self) -> &'static str {
        match self {
            KeySplitKind::NoFooting => "key with no tonic chord",
            kind => kind.name(),
        }
    }

    /// Returns a name of one word, for table columns.
    pub fn short_name(self) -> &'static str {
        match self {
            KeySplitKind::Pivot => "pivot",
            KeySplitKind::Applied => "applied",
            KeySplitKind::Parallel => "parallel",
            KeySplitKind::NoFooting => "no tonic",
            KeySplitKind::RestSameChord => "same",
            KeySplitKind::RestChordDiffers => "differs",
        }
    }
}

/// What is known about a key-wrong frame beyond its two labels.
#[derive(Clone, Copy, Debug)]
pub struct KeySurroundings {
    /// The expert has the engine's key at some frame within the pivot reach.
    pub is_engine_key_near: bool,
    /// The first-ranked reading's key area around the frame has no chord labelled as its tonic.
    pub is_area_without_tonic: bool,
}

/// Names the kind of key difference between two labels whose keys differ.
pub fn classify_key_difference(expert: &Label, engine: &Label, around: KeySurroundings) -> KeySplitKind {
    let is_same_chord = is_identical_chord(expert, engine);
    let is_applied = is_tonicization_of(expert, engine) || is_tonicization_of(engine, expert);
    if is_same_chord && around.is_engine_key_near {
        KeySplitKind::Pivot
    } else if is_same_chord && is_applied {
        KeySplitKind::Applied
    } else if expert.key.tonic == engine.key.tonic {
        KeySplitKind::Parallel
    } else if around.is_area_without_tonic {
        KeySplitKind::NoFooting
    } else if is_same_chord {
        KeySplitKind::RestSameChord
    } else {
        KeySplitKind::RestChordDiffers
    }
}

/// Reports whether two labels name the same chord: root, quality and inversion, whatever the key.
pub fn is_identical_chord(a: &Label, b: &Label) -> bool {
    a.root == b.root && a.quality == b.quality && a.inversion == b.inversion
}

/// Reports whether a label names the tonic of its key: an unapplied chord on the unaltered first degree
/// in root position or first inversion. A tonic six-four is left out, since it is mostly cadential.
pub fn is_tonic_label(label: &Label) -> bool {
    let degree = label.degree;
    label.secondary.is_none() && degree.number == 1 && degree.alteration == 0 && label.inversion <= 1
}
