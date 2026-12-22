//! Whether a note that sounds at a moment keeps a chord from being offered there: one struck under the chord,
//! outside it, that no source describes as a nonchord tone (decision 45 of docs/design/listener-state.md).
//!
//! A nonchord tone is known by how its line approaches it and leaves it (Kostka, Payne and Almén 2023, p. 186), and
//! "any note that fails any of these rules must be a chord tone" (Condit-Schultz et al. 2018, p. 68). A note on which its
//! line stops is left in no way at all, so it is of no kind. The search lets it stand (`unresolved`), since a history
//! that loses its chord loses its key with it, and the key heard doesn't rest on that one note. So the history goes on,
//! and its chord is not offered at the moments when the note sounds.

use super::is_ninth;
use super::unresolved::is_upper_pedal;
use crate::pitch::pitch_class;
use crate::rules::chord::contradiction::states_no_chord;
use crate::rules::chord::nonchord_tone::{Motion, NoteLine, motion};
use crate::score::lines::{is_same_line, sounds_to_end};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};

/// The longest rest, in quarter notes, across which the line of a shorter note is still heard to go on.
const SHORT_REST: f64 = 1.0;

/// Returns the note sounding at slice `now`, with the slice where it was struck, that keeps `chord`, begun at slice
/// `start`, from being offered there, if one does. `slices` are those heard by the report
/// point.
pub fn stray_note(slices: &[Slice], chord: Chord, start: usize, now: usize) -> Option<(usize, SliceNote)> {
    let is_stray = |onset: usize, note: &SliceNote| {
        note.attacked
            && chord.member_index_enharmonic(note.tpc).is_none()
            && !is_ninth(chord, note.tpc)
            && slices[onset + 1..=now].iter().all(|slice| holds(slice, note))
            && !is_upper_pedal(slices, onset, note)
            && stops_unexplained((slices, chord), (onset, note))
    };
    (start..=now).find_map(|onset| {
        let stray = slices[onset].notes.iter().find(|note| is_stray(onset, note));
        stray.map(|&note| (onset, note))
    })
}

/// Reports whether a note outside the chord, struck at slice `onset`, is one on which its line stops, so that nothing
/// shows it to be a nonchord tone of any kind. Where the notes struck with it state no chord, the harmony is implied and
/// "NCT analyses based on melodies alone are arbitrary" (Kostka, Payne and Almén 2023, p. 213), so it is let stand there.
fn stops_unexplained((slices, chord): (&[Slice], Chord), (onset, note): (usize, &SliceNote)) -> bool {
    let until = slices.last().map_or(0.0, |slice| slice.start + slice.duration);
    NoteLine::heard_by_listener(slices, onset, note, until).departure() == Motion::Silence
        && !sounds_to_end(slices, onset, note)
        && !states_no_chord(slices, onset)
        && !is_own_seventh(chord, note)
        && !goes_on_elsewhere(slices, (onset, note), until)
}

/// Reports whether a note is the seventh above a triad's root: "the chord may be labeled either as a 7th chord or as a
/// triad with an NCT; either analysis is correct" (Kostka, Payne and Almén 2023, p. 219), so a triad stands beside its
/// own seventh chord however the seventh is left.
fn is_own_seventh(chord: Chord, note: &SliceNote) -> bool {
    let above = (i32::from(pitch_class(note.tpc)) - i32::from(pitch_class(chord.root))).rem_euclid(12);
    match chord.quality {
        Quality::Major | Quality::Minor | Quality::Augmented => matches!(above, 10 | 11),
        Quality::Diminished => matches!(above, 9..=11),
        _ => false,
    }
}

/// Reports whether a note on which its line stops is heard to move on all the same, to a step away or to its own
/// pitch: in another voice of its part, struck as it stops, since a voice as written is not always a voice as heard; or
/// in its own line after a rest no longer than the note, or than a quarter note, since the notes on either side of a
/// short rest are heard as one line (Temperley 2001, pp. 97, 100).
fn goes_on_elsewhere(slices: &[Slice], (onset, note): (usize, &SliceNote), until: f64) -> bool {
    let Some(release) = (onset + 1..slices.len()).find(|&i| !holds(&slices[i], note)) else { return false };
    let is_near =
        |next: &SliceNote| next.attacked && matches!(motion(note, next), Motion::Step(_) | Motion::Same);
    let mut voices = slices[release].notes.iter().filter(|n| n.part == note.part && !is_same_line(n, note));
    if voices.any(is_near) {
        return true;
    }
    let longest = (slices[release].start - slices[onset].start).max(SHORT_REST) + 1e-6;
    let is_in_reach =
        |slice: &&Slice| slice.start <= until + 1e-6 && slice.start - slices[release].start <= longest;
    let struck = |slice: &&Slice| slice.notes.iter().any(|n| n.attacked && is_same_line(n, note));
    let next = slices[release..].iter().take_while(is_in_reach).find(struck);
    next.is_some_and(|slice| slice.notes.iter().any(|n| is_same_line(n, note) && is_near(n)))
}

/// Reports whether the slice holds a note on, struck before it.
fn holds(slice: &Slice, note: &SliceNote) -> bool {
    slice.notes.iter().any(|n| is_same_line(n, note) && n.midi == note.midi && !n.attacked)
}
