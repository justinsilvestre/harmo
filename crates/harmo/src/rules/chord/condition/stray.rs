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
    if rs() & (2048 | 4096) != 0 && let Some(found) = carried_through(slices, chord, (start, end), now) {
        return Some(found);
    }
    let is_stray = |onset: usize, note: &SliceNote| {
        note.attacked
            && chord.member_index_enharmonic(note.tpc).is_none()
            && !is_ninth(chord, note.tpc)
            && slices[onset + 1..=now].iter().all(|slice| holds(slice, note))
            && !is_own_seventh(chord, note)
            && (is_pedal_left(slices, (onset, note), (start, end))
                && !is_of_other_chord(slices, chord, (onset, note))
                || rs() & 3 != 0 && is_struck_on_beat((slices, chord), (onset, note), end))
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

pub fn rs() -> u32 {
    static RS: std::sync::LazyLock<u32> =
        std::sync::LazyLock::new(|| std::env::var("HARMO_RS").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
    *RS
}

fn is_struck_on_beat((slices, chord): (&[Slice], Chord), (onset, note): (usize, &SliceNote), end: usize) -> bool {
    use crate::rules::chord::contradiction::states_no_chord;
    let slice = &slices[onset];
    if slice.notes.len() < 2 || slice.is_single_line() || slice.metric_level < 2 {
        return false;
    }
    let is_member = |n: &SliceNote| chord.member_index_enharmonic(n.tpc).is_some();
    let is_bass = slice.bass().is_some_and(|bass| bass.midi == note.midi);
    let bass = rs() & 1 != 0 && is_bass && slice.metric_level >= 3
        && (rs() & 32768 == 0 || if rs() & 65536 != 0 { members_sounding(slice, chord) < 2 } else { slice.notes.iter().filter(|n| is_member(n)).count() < 2 });
    let alone = rs() & 2 != 0 && !slice.notes.iter().any(is_member);
    if !bass && !alone || states_no_chord(slices, onset) || is_upper_pedal(slices, onset, note) {
        return false;
    }
    let until = slices.last().map_or(0.0, |slice| slice.start + slice.duration);
    let line = NoteLine::heard_by_listener(slices, onset, note, until);
    match (line.departure(), line.next_at) {
        (Motion::Beyond, _) => false,
        (departure, Some((next, at))) => {
            let resolves = matches!(departure, Motion::Step(_)) && next <= end && is_member(&slices[next].notes[at]);
            slices[next].start - slice.start >= 1.0 - 1e-6 && !resolves
        }
        (_, None) => true,
    }
}

/// A chord that goes on only through a compound melody's note, at a moment where other notes outside it sound.
fn carried_through(slices: &[Slice], chord: Chord, (start, end): (usize, usize), now: usize) -> Option<(usize, SliceNote)> {
    let foreign: Vec<&SliceNote> =
        slices[now].notes.iter().filter(|n| chord.member_index_enharmonic(n.tpc).is_none() && !is_ninth(chord, n.tpc)).collect();
    if foreign.is_empty() || rs() & 4096 != 0 && foreign_members(&slices[now], chord) == 0
        && (rs() & 65536 == 0 || members_sounding(&slices[now], chord) >= 2) {
        return None;
    }
    let until = slices.last().map_or(0.0, |slice| slice.start + slice.duration);
    for onset in start..=end {
        for note in slices[onset].notes.iter().filter(|n| n.attacked && chord.member_index_enharmonic(n.tpc).is_none()) {
            if is_ninth(chord, note.tpc) {
                continue;
            }
            let line = NoteLine::heard_by_listener(slices, onset, note, until);
            if matches!((line.approach(), line.departure()), (Motion::Leap(_), Motion::Leap(_)))
                && line.next_at.is_some_and(|(next, _)| next <= end)
                && !is_upper_pedal(slices, onset, note)
                && super::unresolved::implied(slices, (chord, start), onset, &line)
                && let Some(other) = foreign.iter().find(|n| pitch_class(n.tpc) != pitch_class(note.tpc))
            {
                return Some((now, **other));
            }
        }
    }
    None
}

fn members_sounding(slice: &Slice, chord: Chord) -> u32 {
    let found = slice.notes.iter().filter_map(|n| chord.member_index_enharmonic(n.tpc));
    found.fold(0u32, |set, k| set | 1 << k).count_ones()
}

pub mod dump;
