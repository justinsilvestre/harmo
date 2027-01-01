//! Whether a note that sounds at a moment keeps a chord that lacks it from being offered there (decision 46 of
//! docs/design/listener-state.md). The search lets such a note stand: a history that lost its chord there would lose its
//! key with it, and the key heard does not rest on that one note. So the history goes on, and its chord is not offered at
//! the moments when the note sounds.
//!
//! A chord is suggested where two of its notes sound together, and there is "always a preference for considering events
//! as chord-tones rather than ornamental dissonances" (Temperley 2001, p. 153). So a note struck on a beat and staying
//! for a beat or more, while the chord that lacks it has not even two notes sounding, is heard as a note of another
//! chord, unless it resolves within the chord that lacks it.

use super::is_ninth;
use super::unresolved::upper_pedal;
use crate::pitch::pitch_class;
use crate::rules::chord::contradiction::chord_stated_near;
use crate::rules::chord::nonchord_tone::{Motion, motion};
use crate::rules::grounds::{HeardNote, HeardNotes};
use crate::score::lines::{Adjacent, is_same_line, next_in_line};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};

/// The metric level of a beat, and of the strong beats, the downbeat and the middle of a measure of duple meter
/// (`score::meter`).
const BEAT: u8 = 2;
const STRONG_BEAT: u8 = 3;

/// How long, in quarter notes, a note struck on a beat stays before its line moves on for it to speak for a chord of its own.
const STAYS: f64 = 1.0;

/// The widest step, an augmented second, in semitones (`Motion::Step`).
const WIDEST_STEP: i32 = 3;

/// A note that keeps a chord from being offered while it sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stray {
    /// The note, where it was struck.
    pub note: HeardNote,
    pub by: StrayBy,
}

/// The rule by which a note keeps a chord from being offered (`Why`), with what it found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrayBy {
    ChordNotSuggested(Unsuggested),
    /// The lowest bass that the chord has had, over which it stands in the same key.
    FigureNote {
        lowest: HeardNote,
    },
}

/// What tells that a note outside a chord speaks for another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unsuggested {
    /// The one note of the chord sounding where the note is struck in the bass, if one does.
    pub member: Option<HeardNote>,
    /// Another note sounding there, so that the note is no line alone: that member, where there is one.
    pub with: HeardNote,
    /// The notes within a quarter note that state a chord, so that the texture is no bare line.
    pub texture: HeardNotes,
    /// The note after it in its line, if it does not stop there.
    pub next: Option<HeardNote>,
}

impl Stray {
    pub fn why(&self) -> Why {
        match self.by {
            StrayBy::ChordNotSuggested(_) => Why::ChordNotSuggested,
            StrayBy::FigureNote { .. } => Why::FigureNote,
        }
    }

    /// The notes heard that the rule reads.
    pub fn notes(&self) -> Vec<HeardNote> {
        let others: Vec<HeardNote> = match self.by {
            StrayBy::ChordNotSuggested(Unsuggested { member, with, texture, next }) => {
                member.into_iter().chain([with]).chain(texture.iter()).chain(next).collect()
            }
            StrayBy::FigureNote { lowest } => vec![lowest],
        };
        [self.note].into_iter().chain(others).collect()
    }
}

/// Why a note keeps a chord from being offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Struck on a beat, it stays while fewer than two notes of the chord sound.
    ChordNotSuggested,
    /// It is the bass that gives the chord its inversion, and only a note of a broken chord over a lower bass (decision 53).
    FigureNote,
}

/// Returns the note sounding at slice `now` that keeps `chord`, begun at slice `start` and ending at slice `end`, from
/// being offered there, if one does. `slices` are those heard by the report point, so that a note whose line has not been
/// heard to leave it keeps no chord from being offered.
pub fn stray_note(slices: &[Slice], chord: Chord, (start, end): (usize, usize), now: usize) -> Option<Stray> {
    let stray = |onset: usize, place: usize| {
        let note = &slices[onset].notes[place];
        let is_outside = note.attacked && !is_member(chord, note) && !is_ninth(chord, note.tpc);
        let is_held = || slices[onset + 1..=now].iter().all(|slice| holds(slice, note));
        if !is_outside || !is_held() || is_own_seventh(chord, note) {
            return None;
        }
        let by = StrayBy::ChordNotSuggested(stays_unresolved(slices, chord, (onset, note), end)?);
        Some(Stray { note: HeardNote::at(slices, (onset, place)), by })
    };
    (start..=now).find_map(|onset| (0..slices[onset].notes.len()).find_map(|place| stray(onset, place)))
}

/// Returns what tells that a note outside a chord that lasts to slice `end`, struck at slice `onset`, speaks for another chord
/// there, if it does. It is struck on a beat with no note of the chord, or in the bass on a strong beat with one: "the I chord begins
/// as soon as the tonic note is reached in the bass", and the notes over it are heard as suspensions and retardations
/// (Kostka, Payne and Almén 2023, pp. 198, 211). Its line stays on it for `STAYS` or stops there, where an escape tone is
/// "shorter than a beat, unaccented" (p. 207), and does not then resolve by step to a member of the chord: where the note
/// embellishes the chord, "the complete harmony might appear only when the embellishment resolves to the chord tone"
/// (Burstein and Straus 2016, p. 285). A pedal point is none such, nor is a note struck where the notes state no chord,
/// since there "NCT analyses based on melodies alone are arbitrary" (KPA p. 213).
fn stays_unresolved(
    slices: &[Slice],
    chord: Chord,
    (onset, note): (usize, &SliceNote),
    end: usize,
) -> Option<Unsuggested> {
    let slice = &slices[onset];
    let is_bass = slice.bass().is_some_and(|bass| bass.midi == note.midi);
    let lacks_chord = match slice.notes.iter().filter(|other| is_member(chord, other)).count() {
        0 => slice.metric_level >= BEAT,
        1 => is_bass && slice.metric_level >= STRONG_BEAT,
        _ => false,
    };
    if !lacks_chord {
        return None;
    }
    let member = HeardNote::find(slices, onset, |other| is_member(chord, other));
    let with = member.or_else(|| HeardNote::find(slices, onset, |other| other.tpc != note.tpc))?;
    let texture = chord_stated_near(slices, onset)?;
    if upper_pedal(slices, onset, note).is_some() {
        return None;
    }
    let next = match next_in_line(slices, onset, note, heard_until(slices)) {
        Adjacent::Note { slice: next, index } => {
            let resolves = is_step_to_member(slices, chord, note, (next, index), end);
            let stays = slices[next].start - slice.start >= STAYS - 1e-6 && !resolves;
            Some(stays.then(|| HeardNote::at(slices, (next, index)))?)
        }
        Adjacent::Silence => None,
        Adjacent::Beyond => return None,
    };
    Some(Unsuggested { member, with, texture, next })
}

/// Returns the notes sounding at slice `now` outside a chord that lasts to slice `end` and that do not resolve within it:
/// their lines do not go on by step to a member of the chord. A note that does embellishes the chord, whose "complete
/// harmony might appear only when the embellishment resolves to the chord tone" (Burstein and Straus 2016, p. 285).
/// `slices` are those heard by the report point.
pub fn unresolved_notes(slices: &[Slice], chord: Chord, end: usize, now: usize) -> Vec<SliceNote> {
    unresolved(slices, chord, end, now).copied().collect()
}

/// Reports whether `unresolved_notes` finds none.
pub fn every_note_resolves(slices: &[Slice], chord: Chord, end: usize, now: usize) -> bool {
    unresolved(slices, chord, end, now).next().is_none()
}

fn unresolved(slices: &[Slice], chord: Chord, end: usize, now: usize) -> impl Iterator<Item = &SliceNote> {
    let resolves = move |note: &SliceNote| {
        let is_struck = |&at: &usize| holds_on(&slices[at], note, true);
        let Some(onset) = (0..=now).rev().find(is_struck) else { return false };
        match next_in_line(slices, onset, note, heard_until(slices)) {
            Adjacent::Note { slice, index } => {
                is_step_to_member(slices, chord, note, (slice, index), end)
                    || goes_on_to_member(slices, chord, note, (slice, index), end)
            }
            Adjacent::Silence | Adjacent::Beyond => false,
        }
    };
    slices[now].notes.iter().filter(move |note| !is_member(chord, note) && !resolves(note))
}

/// Reports whether a line goes on from a note to a member of a chord that lasts to slice `end`, by way of the note after it, at
/// `(next, at)`: in a run of steps (`passes_to_member`), or around the member (`surrounds`).
fn goes_on_to_member(
    slices: &[Slice],
    chord: Chord,
    note: &SliceNote,
    (next, at): (usize, usize),
    end: usize,
) -> bool {
    let second = &slices[next].notes[at];
    let is_step = matches!(motion(note, second), Motion::Step(_));
    // The line is followed further only where either may still be so.
    if next >= end || !is_step && (second.midi - note.midi).abs() > 2 * WIDEST_STEP {
        return false;
    }
    let Adjacent::Note { slice, index } = next_in_line(slices, next, second, heard_until(slices)) else {
        return false;
    };
    let third = &slices[slice].notes[index];
    slice <= end && is_member(chord, third) && surrounds(note, second, third)
        || is_step && passes_to_member(slices, chord, (note, second), (slice, index), end)
}

/// Reports whether two notes are the neighbors on both sides of the note to which their line then goes: "a neighbor group embellishes a
/// single pitch by sounding its upper and lower neighbors in succession" (Kostka, Payne and Almén 2023, p. 216).
fn surrounds(first: &SliceNote, second: &SliceNote, goal: &SliceNote) -> bool {
    let is_beside = |other: &SliceNote| matches!(motion(other, goal), Motion::Step(_));
    is_beside(first) && is_beside(second) && (first.midi < goal.midi) != (second.midi < goal.midi)
}

/// Reports whether a line that has gone by step from the first of two notes to the second, whose next is at `(slice, place)`, goes on by
/// steps in the same direction to a member of a chord that lasts to slice `end`: chord tones "a P4 apart, are connected by two
/// passing tones" (Kostka, Payne and Almén 2023, p. 187).
fn passes_to_member(
    slices: &[Slice],
    chord: Chord,
    (first, second): (&SliceNote, &SliceNote),
    mut to: (usize, usize),
    end: usize,
) -> bool {
    let upwards = second.midi > first.midi;
    let mut from = second;
    loop {
        let next_note = &slices[to.0].notes[to.1];
        let is_step = matches!(motion(from, next_note), Motion::Step(_));
        if !is_step || to.0 > end || (next_note.midi > from.midi) != upwards {
            return false;
        }
        if is_member(chord, next_note) {
            return true;
        }
        from = next_note;
        let Adjacent::Note { slice, index } = next_in_line(slices, to.0, next_note, heard_until(slices))
        else {
            return false;
        };
        to = (slice, index);
    }
}

/// Reports whether a line goes by step from a note to its next, at `(slice, place)`, a member of a chord that lasts to slice `end`.
fn is_step_to_member(
    slices: &[Slice],
    chord: Chord,
    note: &SliceNote,
    (next, at): (usize, usize),
    end: usize,
) -> bool {
    let next_note = &slices[next].notes[at];
    matches!(motion(note, next_note), Motion::Step(_)) && next <= end && is_member(chord, next_note)
}

fn is_member(chord: Chord, note: &SliceNote) -> bool {
    chord.member_index_enharmonic(note.tpc).is_some()
}

/// Returns the time up to which the music is heard.
fn heard_until(slices: &[Slice]) -> f64 {
    slices.last().map_or(0.0, |slice| slice.start + slice.duration)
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
    holds_on(slice, note, false)
}

/// Reports whether a note's line sounds its pitch in the slice, struck there or, without `attacked`, held on from before.
fn holds_on(slice: &Slice, note: &SliceNote, attacked: bool) -> bool {
    slice.notes.iter().any(|n| is_same_line(n, note) && n.midi == note.midi && n.attacked == attacked)
}
