//! The triad of a seventh chord, over the same bass, where its seventh is silent at the moment. A seventh that sounds for only part of a chord may be labelled as a
//! chord member or as a nonchord tone (Kostka, Payne and Almén 2023, pp. 219, 247), and where it is silent the
//! triad fits the notes sounding.

use crate::offers::layer::ChordName;
use crate::pitch::pitch_class;
use crate::score::slicing::Slice;
use crate::theory::label::Label;

/// Returns the triad of a seventh chord over the same bass, where the seventh does not sound in the slice and is
/// not the chord's bass.
pub fn triad_without_seventh(reading: &Label, slice: &Slice) -> Option<ChordName> {
    let triad = reading.quality.triad()?;
    let seventh = reading.chord().members().nth(3)?;
    let sounds = slice.notes.iter().any(|note| pitch_class(note.tpc) == pitch_class(seventh));
    (!sounds && reading.inversion < 3).then_some(ChordName {
        root: reading.root,
        quality: triad,
        inversion: reading.inversion,
    })
}
