//! The tonic or dominant triad where only its root sounds, or its root and its fifth (docs/design/listener-state.md, "The harmony of a
//! single line or two voices").
//!
//! Where one line sounds alone, or in octaves, harmonies are implied that "are not fully stated" (Temperley 2001, p. 159). Cadences are
//! among them: "a PAC may be formed with only a single voice being expressed; by default, that voice would need to be a bass", and a
//! half cadence may be too (Caplin 2024, pp. 114–115). So the first degree alone stands for the tonic, and the fifth for the dominant. An
//! incomplete tonic triad is also common where the other voices are there (Kostka, Payne and Almén 2023, p. 222).

use crate::pitch::pitch_class;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;

/// The tonic or dominant triad of the key whose root, alone or with its fifth, is all that sounds.
pub fn bare_triad(key: Key, slice: &Slice) -> Option<Label> {
    let bass = slice.bass()?;
    let of_tonic = match key.mode {
        Mode::Major => Quality::Major,
        Mode::Minor => Quality::Minor,
    };
    // A fifth up is one step on the line of fifths.
    let triads = [Chord::new(key.tonic, of_tonic), Chord::new(key.tonic + 1, Quality::Major)];
    let sounds = |note| slice.notes.iter().any(|one| pitch_class(one.tpc) == pitch_class(note));
    let is_bare = |chord: &Chord| {
        let fifth = chord.root + 1;
        let is_in = |note| [chord.root, fifth].map(pitch_class).contains(&pitch_class(note));
        sounds(chord.root) && slice.notes.iter().all(|one| is_in(one.tpc))
    };
    let chord = triads.into_iter().find(is_bare)?;
    let bass = chord.members().find(|&note| pitch_class(note) == pitch_class(bass.tpc))?;
    Some(Label::new(key, None, chord, bass))
}
