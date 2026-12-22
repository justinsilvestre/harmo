//! Whether a note that sounds at a moment keeps a chord from being offered there: a pedal point above the bass that
//! turns out to be none, since its line leaves it while the chord that lacks it goes on (decision 45 of
//! docs/design/listener-state.md).
//!
//! A pedal point "begins as a chord tone, then becomes an NCT as the harmonies around it change, and finally ends up as a
//! chord tone when the harmony is once more in agreement with it" (Kostka, Payne and Almén 2023, p. 210), and so does an
//! inverted pedal point, above the bass (p. 211). The search lets a note stand that began as a chord tone, held or struck
//! again (`unresolved::is_upper_pedal`), without asking how it ends: a history that lost its chord there would lose its
//! key with it, and the key heard does not rest on that one note. So the history goes on, and its chord is not offered at
//! the moments when the note sounds, once its line is heard to leave it under that chord.

use super::change::foreign_members;
use super::is_ninth;
use super::unresolved::is_upper_pedal;
use crate::pitch::pitch_class;
use crate::rules::chord::nonchord_tone::{Motion, NoteLine};
use crate::score::lines::is_same_line;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};

/// Returns the note sounding at slice `now`, with the slice where it was struck, that keeps `chord`, begun at slice
/// `start` and ending at slice `end`, from being offered there, if one does. `slices` are those heard by the report
/// point, so that a note whose line has not been heard to leave it keeps no chord from being offered.
pub fn stray_note(
    slices: &[Slice],
    chord: Chord,
    (start, end): (usize, usize),
    now: usize,
) -> Option<(usize, SliceNote)> {
    let is_stray = |onset: usize, note: &SliceNote| {
        note.attacked
            && chord.member_index_enharmonic(note.tpc).is_none()
            && !is_ninth(chord, note.tpc)
            && slices[onset + 1..=now].iter().all(|slice| holds(slice, note))
            && is_pedal_left(slices, (onset, note), (start, end))
            && !is_own_seventh(chord, note)
            && !is_of_other_chord(slices, chord, (onset, note))
    };
    (start..=now).find_map(|onset| {
        let stray = slices[onset].notes.iter().find(|note| is_stray(onset, note));
        stray.map(|&note| (onset, note))
    })
}

/// Reports whether a note above the bass, struck at slice `onset` and outside a chord that lasts from slice `start` to
/// slice `end`, could only be a pedal point and is left for another pitch class within the chord. A pedal point struck
/// again, in any octave, goes on in the note struck. A note whose line shows it to be of another kind is no pedal point
/// that must end so, nor is one entering after silence and left by step, which is taken as an appoggiatura.
fn is_pedal_left(
    slices: &[Slice],
    (mut onset, note): (usize, &SliceNote),
    (start, end): (usize, usize),
) -> bool {
    let until = slices.last().map_or(0.0, |slice| slice.start + slice.duration);
    let class = note.midi.rem_euclid(12);
    let mut note = *note;
    loop {
        let line = NoteLine::heard_by_listener(slices, onset, &note, until);
        let is_bass = slices[onset].bass().is_some_and(|bass| bass.midi == note.midi);
        let Some((next, at)) = line.next_at.filter(|&(next, _)| next <= end) else { return false };
        if is_bass || !is_upper_pedal(slices, onset, &note) {
            return false;
        }
        let following = slices[next].notes[at];
        if following.midi.rem_euclid(12) != class {
            let is_after_silence =
                line.approach() == Motion::Silence && matches!(line.departure(), Motion::Step(_));
            return !is_after_silence && line.kind(onset < start, false).is_none();
        }
        (onset, note) = (next, following);
    }
}

/// Reports whether a note struck at slice `onset` belongs to another chord that the notes state there, with two or more
/// notes outside the chord. The tones of a passing, neighbor or pedal chord leap among themselves as those of any chord do
/// (Burstein and Straus 2016, p. 125), and over a tonic reached in the bass "it is better to analyze the upper notes as
/// suspensions and retardations" (Kostka, Payne and Almén 2023, p. 211), however each of them leaves. Whether the chord is
/// heard through the other is asked of the other chord as a whole (`change`), not of one of its notes.
fn is_of_other_chord(slices: &[Slice], chord: Chord, (onset, note): (usize, &SliceNote)) -> bool {
    foreign_members(&slices[onset], chord) & 1 << pitch_class(note.tpc) != 0
}

/// Reports whether a note is the seventh above a triad's root: "the chord may be labeled either as a 7th chord or as a
/// triad with an NCT; either analysis is correct" (Kostka, Payne and Almén 2023, p. 219), so a triad stands beside its own
/// seventh chord however the seventh is left.
fn is_own_seventh(chord: Chord, note: &SliceNote) -> bool {
    let above = (i32::from(pitch_class(note.tpc)) - i32::from(pitch_class(chord.root))).rem_euclid(12);
    match chord.quality {
        Quality::Major | Quality::Minor | Quality::Augmented => matches!(above, 10 | 11),
        Quality::Diminished => matches!(above, 9..=11),
        _ => false,
    }
}

/// Reports whether the slice holds a note on, struck before it.
fn holds(slice: &Slice, note: &SliceNote) -> bool {
    slice.notes.iter().any(|n| is_same_line(n, note) && n.midi == note.midi && !n.attacked)
}
