//! Whether the notes where a chord arrives sound like that chord, for the rules that pay a resolution.

use crate::pitch::pitch_class;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, QUALITIES, Quality};

/// Reports whether the notes on the slice where `chord` arrives contradict it:
/// the bass struck there lies outside the chord, and the sounding notes spell another complete chord,
/// as in a deceptive progression, where V moves to a complete vi over the sixth degree.
pub fn contradicts(slice: &Slice, chord: Chord) -> bool {
    has_struck_bass_outside(slice, chord) && spells_other_chord(slice, chord)
}

/// Reports whether the lowest sounding note is struck on the slice and is not a member of the chord.
/// A bass held over from before, as a pedal or a suspension, does not count.
fn has_struck_bass_outside(slice: &Slice, chord: Chord) -> bool {
    slice.bass().is_some_and(|bass| bass.attacked && chord.member_index_enharmonic(bass.tpc).is_none())
}

/// Reports whether the sounding pitch classes are exactly those of a complete triad or seventh chord
/// on another root than the chord's.
fn spells_other_chord(slice: &Slice, chord: Chord) -> bool {
    let sounding = pitch_classes(slice.notes.iter().map(|note| note.tpc));
    let roots =
        slice.notes.iter().map(|note| note.tpc).filter(|&tpc| pitch_class(tpc) != pitch_class(chord.root));
    roots
        .flat_map(|root| SPELLED.iter().map(move |&quality| Chord::new(root, quality)))
        .any(|other| pitch_classes(other.members()) == sounding)
}

/// The triads and seventh chords, which the templates list before the augmented sixths.
const SPELLED: &[Quality] = QUALITIES.split_at(10).0;

/// Returns the set of pitch classes as a bit mask.
fn pitch_classes(tpcs: impl Iterator<Item = crate::pitch::Tpc>) -> u16 {
    tpcs.fold(0, |mask, tpc| mask | 1 << pitch_class(tpc))
}
