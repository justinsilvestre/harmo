//! The other spelling of the dominant function where a reading's notes allow both: the leading-tone triad beside a dominant seventh whose root is silent, and the
//! dominant seventh over the same bass beside a leading-tone triad, whose dominant root is silent too. A leading-tone
//! triad can be heard as a dominant seventh without its root (Burstein and Straus 2016, ch. 13; Kostka, Payne and
//! Almén 2023, ch. 7), and the bench credits either label against the other where the root is silent.

use crate::offers::layer::ChordName;
use crate::pitch::{Tpc, pitch_class};
use crate::score::slicing::Slice;
use crate::theory::chord::Quality;
use crate::theory::label::Label;

/// Returns the root of the dominant that a dominant seventh, not in root position, or a leading-tone triad stands for; `None`
/// for another reading.
pub fn dominant_root(reading: &Label) -> Option<Tpc> {
    let tonic = reading.reference_key().tonic;
    match reading.quality {
        Quality::DominantSeventh if reading.root == tonic + 1 && reading.inversion > 0 => Some(reading.root),
        Quality::Diminished if reading.root == tonic + 5 => Some(reading.root - 4),
        _ => None,
    }
}

/// Returns the other spelling of a dominant seventh, not in root position, or of a leading-tone triad, over the
/// same bass, where the dominant's root does not sound in the slice.
pub fn rootless_spelling(reading: &Label, slice: &Slice) -> Option<ChordName> {
    let dominant_root = dominant_root(reading)?;
    if slice.notes.iter().any(|note| pitch_class(note.tpc) == pitch_class(dominant_root)) {
        return None;
    }
    Some(match reading.quality {
        Quality::DominantSeventh => ChordName {
            root: reading.root + 4,
            quality: Quality::Diminished,
            inversion: reading.inversion - 1,
        },
        _ => ChordName {
            root: dominant_root,
            quality: Quality::DominantSeventh,
            inversion: reading.inversion + 1,
        },
    })
}
