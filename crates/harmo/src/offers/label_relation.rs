//! How an offered reading relates to the first reading offered beside it.

use crate::pitch::pitch_class;
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;

/// How the alternative's label differs from the first reading's: in key, in chord, or both.
pub fn label_relation(alternative: &Label, first: &Label) -> (&'static str, &'static str) {
    let same_key = alternative.key == first.key && alternative.tonicized == first.tonicized;
    let same_chord = alternative.chord() == first.chord() && alternative.inversion == first.inversion;
    match (same_key, same_chord) {
        (true, _) => ("chord", chord_relation(alternative, first)),
        (false, true) => ("key", key_relation(alternative, first)),
        (false, false) => ("key and chord", key_relation(alternative, first)),
    }
}

fn chord_relation(alternative: &Label, first: &Label) -> &'static str {
    let (a, b) = (alternative.chord(), first.chord());
    if a == b {
        "another inversion"
    } else if pitch_class(a.root) != pitch_class(b.root) {
        "another root"
    } else if a.quality.triad() == Some(b.quality) || b.quality.triad() == Some(a.quality) {
        "with or without the seventh"
    } else {
        "another quality"
    }
}

fn key_relation(alternative: &Label, first: &Label) -> &'static str {
    let (a, b) = (alternative.reference_key(), first.reference_key());
    if alternative.key == first.key {
        "applied against not"
    } else if alternative.tonicized == Some(first.key) || first.tonicized == Some(alternative.key) {
        "tonicization against modulation"
    } else {
        keys_relation(a, b)
    }
}

/// Names how two keys relate.
pub fn keys_relation(a: Key, b: Key) -> &'static str {
    let (major, minor) = if a.mode == Mode::Major { (a, b) } else { (b, a) };
    if a == b {
        "same reference key"
    } else if a.tonic == b.tonic {
        "parallel"
    } else if a.mode == b.mode && pitch_class(a.tonic) == pitch_class(b.tonic) {
        "respelled"
    } else if a.mode != b.mode && minor.tonic == major.tonic + 3 {
        "relative"
    } else if (a.tonic - b.tonic).abs() == 1 {
        "a fifth apart"
    } else {
        "other"
    }
}
