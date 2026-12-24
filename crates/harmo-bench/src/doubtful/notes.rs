//! What the notes of a moment say of a chord.

use harmo::offers::beat::{BEAT_LEVEL, unit};
use harmo::offers::evidence::notes::{classes_of, identifying_members_sound};
use harmo::pitch::pitch_class;
use harmo::score::slicing::{Slice, SliceNote};
use harmo::theory::chord::Chord;
use serde::Serialize;

/// The shortest stretch in which the notes that identify a chord sound (`identifying_members_sound`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HeardIn {
    /// All sound at the moment.
    Moment,
    /// All sound in its beat.
    Beat,
    /// Some sound only elsewhere in the span of the chord, or never.
    Span,
}

pub fn heard_in(slices: &[Slice], now: usize, chord: Chord) -> HeardIn {
    let (first, end) = unit(slices, now, BEAT_LEVEL).window();
    let all_sound = |stretch| identifying_members_sound(chord, classes_of(slices, stretch));
    match () {
        _ if all_sound((now, now)) => HeardIn::Moment,
        _ if all_sound((first, end - 1)) => HeardIn::Beat,
        _ => HeardIn::Span,
    }
}

/// Reports whether the notes that identify a chord all sound at once in some slice of its span.
pub fn sounds_together(slices: &[Slice], (first, last): (usize, usize), chord: Chord) -> bool {
    (first..=last).any(|at| identifying_members_sound(chord, classes_of(slices, (at, at))))
}

/// How many of the pitch classes sounding are no members of the chord.
pub fn outside(slice: &Slice, chord: Chord) -> usize {
    let mut classes: Vec<u8> = notes_outside(slice, chord).map(|note| pitch_class(note.tpc)).collect();
    classes.sort_unstable();
    classes.dedup();
    classes.len()
}

/// The strongest metric level at which a note sounding outside the chord was struck, or 0.
pub fn level_outside(slice: &Slice, chord: Chord) -> u8 {
    notes_outside(slice, chord).map(|note| note.onset_level).max().unwrap_or(0)
}

fn notes_outside(slice: &Slice, chord: Chord) -> impl Iterator<Item = &SliceNote> {
    slice.notes.iter().filter(move |note| chord.member_index_enharmonic(note.tpc).is_none())
}
