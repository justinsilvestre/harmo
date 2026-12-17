//! The harmony a line implies (decision 13 of docs/design/listener-state.md): where the notes state no chord, the
//! chords that hold the notes of the line are the options of one unsettled reading, which "stays unsettled until a
//! note contradicts every chord it leaves open". The harmonies implied are "not uniquely identified by the pitches
//! present" (Temperley 2001, p. 160), and "more than one good solution is possible" (Kostka, Payne and Almén 2023,
//! p. 131), but a chord that takes a note of the line as outside it is no option of that reading, since "NCT
//! analyses based on melodies alone are arbitrary and uninformative" (p. 213). So the options narrow as the line
//! goes on, and a change comes into play only where a note leaves no triad holding every note of the line since
//! its implied harmony came into play.

use crate::rules::chord::contradiction::states_no_chord;
use crate::rules::chord::in_texture::states_no_chord_in_texture;
use crate::score::slicing::Slice;
use crate::score::texture::TextureAnalysis;
use crate::theory::chord::{Chord, Quality};

/// The triads that may hold the notes of a line from the start: a seventh chord is not in play until its root and
/// seventh have sounded (Kostka, Payne and Almén 2023, p. 224), and an augmented triad until its raised fifth has.
const TRIADS: [Quality; 3] = [Quality::Major, Quality::Minor, Quality::Diminished];

/// Returns the pitch classes the line has sounded since its implied harmony last came into play, through slice
/// `index`, where the notes state no chord there. Read from the start of the run of slices where the notes state
/// no chord, each slice's notes join the line heard so far while some triad holds them all; where none does, the
/// slice brings a new reading into play, which holds the slice's notes alone.
pub fn line_heard(slices: &[Slice], index: usize) -> Option<u16> {
    if !states_no_chord(slices, index) {
        return None;
    }
    let mut start = index;
    while start > 0 && states_no_chord(slices, start - 1) {
        start -= 1;
    }
    let mut heard = 0u16;
    for slice in &slices[start..=index] {
        let classes = pitch_classes(slice);
        heard = if is_held_by_a_triad(heard | classes) { heard | classes } else { classes };
    }
    Some(heard)
}

/// Returns the pitch classes of the line as `line_heard` does, reading the notes heard at each slice, with the
/// implied voices heard by the report point of slice `index` (decision 13: the notes sounding include the line's
/// implied voices), and the run of slices where they state no chord (`states_no_chord_in_texture`).
pub fn line_in_texture(slices: &[Slice], index: usize, analysis: &TextureAnalysis) -> Option<u16> {
    if !states_no_chord_in_texture(slices, index, analysis) {
        return None;
    }
    let report = crate::heard::lagged_slice(slices, index, crate::rules::chord::ornament_figure::LOOK_AHEAD);
    let mut start = index;
    while start > 0 && states_no_chord_in_texture(slices, start - 1, analysis) {
        start -= 1;
    }
    let mut heard = 0u16;
    for at in start..=index {
        let classes = analysis.classes_at(slices, at, report);
        heard = if is_held_by_a_triad(heard | classes) { heard | classes } else { classes };
    }
    Some(heard)
}

/// Reports whether a chord may enter as an option of the harmony a line implies, given the pitch classes the line
/// has sounded since that harmony came into play (`line_heard`): it holds them all, or no triad does, so that the
/// line itself names no options.
pub fn may_imply(chord: Chord, line: u16) -> bool {
    line & !members(chord) == 0 || !is_held_by_a_triad(line)
}

/// Returns the pitch classes sounding in a slice, one bit each.
fn pitch_classes(slice: &Slice) -> u16 {
    slice.notes.iter().fold(0u16, |set, note| set | 1 << note.midi.rem_euclid(12))
}

/// Reports whether some triad holds every pitch class of the set.
fn is_held_by_a_triad(classes: u16) -> bool {
    (0..12).any(|root| TRIADS.iter().any(|&quality| classes & !template_classes(root, quality) == 0))
}

/// Returns the pitch classes of the chord's members, one bit each.
fn members(chord: Chord) -> u16 {
    chord.members().fold(0u16, |set, tpc| set | 1 << crate::pitch::pitch_class(tpc))
}

/// Returns the pitch classes of a chord of the quality on the root's pitch class, one bit each.
fn template_classes(root: i32, quality: Quality) -> u16 {
    quality.template().iter().fold(0u16, |set, fifths| set | 1 << (root + 7 * fifths).rem_euclid(12))
}
