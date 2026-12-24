//! Whether a note that sounds at a moment keeps a chord that lacks it from being offered there (decisions 45 to 47 of
//! docs/design/listener-state.md). The search lets such a note stand: a history that lost its chord there would lose its
//! key with it, and the key heard does not rest on that one note. So the history goes on, and its chord is not offered at
//! the moments when the note sounds.
//!
//! A pedal point "begins as a chord tone, then becomes an NCT as the harmonies around it change, and finally ends up as a
//! chord tone when the harmony is once more in agreement with it" (Kostka, Payne and Almén 2023, p. 210), and so does an
//! inverted pedal point, above the bass (p. 211). The search lets a note stand that began as a chord tone, held or struck
//! again (`unresolved::is_upper_pedal`), without asking how it ends. One that its line is heard to leave under the chord
//! that lacks it was no pedal point (decision 45).
//!
//! A chord is suggested where two of its notes sound together, and there is "always a preference for considering events
//! as chord-tones rather than ornamental dissonances" (Temperley 2001, p. 153). So a note struck on a beat and staying
//! for a beat or more, while the chord that lacks it has not even two notes sounding, is heard as a note of another
//! chord, unless it resolves within the chord that lacks it (decision 46).
//!
//! A chord that goes on through a note only because the line implies two voices (`unresolved::resolves_in_implied_voice`)
//! is heard in the notes that hold it, not where other notes speak for another chord (decision 47).

use super::change::foreign_members;
use super::is_ninth;
use super::unresolved::{is_upper_pedal, resolves_in_implied_voice};
use crate::pitch::pitch_class;
use crate::rules::chord::contradiction::states_no_chord;
use crate::rules::chord::nonchord_tone::{Motion, NoteLine};
use crate::score::lines::is_same_line;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};

/// The metric level of a beat, and of the strong beats, the downbeat and the middle of a measure of duple meter
/// (`score::meter`).
const BEAT: u8 = 2;
const STRONG_BEAT: u8 = 3;

/// How long, in quarter notes, a note struck on a beat stays before its line moves on for it to speak for a chord of its own.
const STAYS: f64 = 1.0;

/// A note that keeps a chord from being offered while it sounds.
#[derive(Clone, Copy, Debug)]
pub struct Stray {
    /// The slice where it was struck, or for `Why::BesideImpliedVoice` and `Why::HarmonyOfTheirOwn` the moment's.
    pub onset: usize,
    pub note: SliceNote,
    pub why: Why,
}

/// Why a note keeps a chord from being offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Let stand as a pedal point above the bass, it is left while the chord goes on.
    PedalLeft,
    /// Struck on a beat, it stays while fewer than two notes of the chord sound.
    ChordNotSuggested,
    /// It sounds under a chord that goes on only through another note, in a voice the line implies.
    BesideImpliedVoice,
    /// It is one of three or more notes outside the chord that do not resolve within it, where the notes state another
    /// chord (decision 50).
    HarmonyOfTheirOwn,
    /// It is the bass that gives the chord its inversion, and only a note of a broken chord over a lower bass (decision 53).
    FigureNote,
}

/// Returns the note sounding at slice `now` that keeps `chord`, begun at slice `start` and ending at slice `end`, from
/// being offered there, if one does. `slices` are those heard by the report point, so that a note whose line has not been
/// heard to leave it keeps no chord from being offered.
pub fn stray_note(slices: &[Slice], chord: Chord, (start, end): (usize, usize), now: usize) -> Option<Stray> {
    if let Some(note) = beside_implied_voice(slices, chord, (start, end), now) {
        return Some(Stray { onset: now, note, why: Why::BesideImpliedVoice });
    }
    let why = |onset: usize, note: &SliceNote| {
        let is_outside = note.attacked && !is_member(chord, note) && !is_ninth(chord, note.tpc);
        if !is_outside
            || !slices[onset + 1..=now].iter().all(|slice| holds(slice, note))
            || is_own_seventh(chord, note)
        {
            return None;
        }
        let at = (onset, note);
        if is_pedal_left(slices, at, (start, end)) && !is_of_other_chord(slices, chord, at) {
            return Some(Why::PedalLeft);
        }
        stays_unresolved(slices, chord, at, end).then_some(Why::ChordNotSuggested)
    };
    (start..=now).find_map(|onset| {
        let mut notes = slices[onset].notes.iter();
        notes.find_map(|note| why(onset, note).map(|why| Stray { onset, note: *note, why }))
    })
}

/// Reports whether a note outside a chord that lasts to slice `end`, struck at slice `onset`, speaks for another chord
/// there. It is struck on a beat with no note of the chord, or in the bass on a strong beat with one: "the I chord begins
/// as soon as the tonic note is reached in the bass", and the notes over it are heard as suspensions and retardations
/// (Kostka, Payne and Almén 2023, pp. 198, 211). Its line stays on it for `STAYS` or stops there, where an escape tone is
/// "shorter than a beat, unaccented" (p. 207), and does not then resolve by step to a member of the chord: where the note
/// embellishes the chord, "the complete harmony might appear only when the embellishment resolves to the chord tone"
/// (Burstein and Straus 2016, p. 285). A pedal point is none such, nor is a note struck where the notes state no chord,
/// since there "NCT analyses based on melodies alone are arbitrary" (KPA p. 213).
fn stays_unresolved(slices: &[Slice], chord: Chord, (onset, note): (usize, &SliceNote), end: usize) -> bool {
    let slice = &slices[onset];
    let is_bass = slice.bass().is_some_and(|bass| bass.midi == note.midi);
    let lacks_chord = match slice.notes.iter().filter(|other| is_member(chord, other)).count() {
        0 => slice.metric_level >= BEAT,
        1 => is_bass && slice.metric_level >= STRONG_BEAT,
        _ => false,
    };
    if !lacks_chord
        || slice.is_single_line()
        || states_no_chord(slices, onset)
        || is_upper_pedal(slices, onset, note)
    {
        return false;
    }
    let line = NoteLine::heard_by_listener(slices, onset, note, heard_until(slices));
    match line.next_at {
        Some((next, at)) => {
            let resolves = is_step_to_member(slices, chord, &line, (next, at), end);
            slices[next].start - slice.start >= STAYS - 1e-6 && !resolves
        }
        None => line.departure() == Motion::Silence,
    }
}

/// Returns a note sounding at slice `now` outside a chord that lasts from slice `start` to slice `end` and goes on there
/// through a note that resolves only in a voice its line implies (`resolves_in_implied_voice`), where the notes state
/// another chord, with two or more notes outside the chord.
fn beside_implied_voice(
    slices: &[Slice],
    chord: Chord,
    (start, end): (usize, usize),
    now: usize,
) -> Option<SliceNote> {
    let is_outside = |note: &&SliceNote| !is_member(chord, note) && !is_ninth(chord, note.tpc);
    let outside = || slices[now].notes.iter().filter(is_outside);
    if foreign_members(&slices[now], chord) == 0 {
        return None;
    }
    let until = heard_until(slices);
    let is_implied = |onset: usize, note: &SliceNote| {
        let line = NoteLine::heard_by_listener(slices, onset, note, until);
        matches!((line.approach(), line.departure()), (Motion::Leap(_), Motion::Leap(_)))
            && line.next_at.is_some_and(|(next, _)| next <= end)
            && !is_upper_pedal(slices, onset, note)
            && resolves_in_implied_voice(slices, (chord, start), onset, &line)
    };
    (start..=end).find_map(|onset| {
        let struck = slices[onset].notes.iter().filter(is_outside).filter(|note| note.attacked);
        struck.filter(|note| is_implied(onset, note)).find_map(|implied| {
            outside().find(|other| pitch_class(other.tpc) != pitch_class(implied.tpc)).copied()
        })
    })
}

/// Returns the notes sounding at slice `now` outside a chord that lasts to slice `end` and that do not resolve within it:
/// their lines do not go on by step to a member of the chord. A note that does embellishes the chord, whose "complete
/// harmony might appear only when the embellishment resolves to the chord tone" (Burstein and Straus 2016, p. 285).
/// `slices` are those heard by the report point.
pub fn unresolved_notes(slices: &[Slice], chord: Chord, end: usize, now: usize) -> Vec<SliceNote> {
    let resolves = |note: &SliceNote| {
        let is_struck = |&at: &usize| holds_on(&slices[at], note, true);
        let Some(onset) = (0..=now).rev().find(is_struck) else { return false };
        let line = NoteLine::heard_by_listener(slices, onset, note, heard_until(slices));
        line.next_at.is_some_and(|at| is_step_to_member(slices, chord, &line, at, end))
    };
    let outside = slices[now].notes.iter().filter(|note| !is_member(chord, note));
    outside.filter(|note| !resolves(note)).copied().collect()
}

/// Reports whether a note struck at slice `at` outside a chord leads to no member of it: its line leaps, falls silent or
/// turns before it reaches one. It need not reach one at once: the tones a passing tone connects "might be NCTs
/// themselves" (Kostka, Payne and Almén 2023, p. 187), so a run by step in one direction embellishes the chord it leads
/// to. `slices` are those heard by the report point.
pub fn leads_to_no_member(slices: &[Slice], chord: Chord, (at, note): (usize, &SliceNote)) -> bool {
    let (mut onset, mut note, mut direction) = (at, *note, None);
    loop {
        let line = NoteLine::heard_by_listener(slices, onset, &note, heard_until(slices));
        let (Some((next, place)), Motion::Step(step)) = (line.next_at, line.departure()) else { return true };
        if direction.is_some_and(|direction| direction != step) {
            return true;
        }
        (onset, note, direction) = (next, slices[next].notes[place], Some(step));
        if is_member(chord, &note) {
            return false;
        }
    }
}

/// Reports whether a line goes by step to its next note, at `(slice, place)`, a member of a chord that lasts to slice `end`.
fn is_step_to_member(
    slices: &[Slice],
    chord: Chord,
    line: &NoteLine,
    (next, at): (usize, usize),
    end: usize,
) -> bool {
    matches!(line.departure(), Motion::Step(_)) && next <= end && is_member(chord, &slices[next].notes[at])
}

fn is_member(chord: Chord, note: &SliceNote) -> bool {
    chord.member_index_enharmonic(note.tpc).is_some()
}

/// Returns the time up to which the music is heard.
fn heard_until(slices: &[Slice]) -> f64 {
    slices.last().map_or(0.0, |slice| slice.start + slice.duration)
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
    let until = heard_until(slices);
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
    holds_on(slice, note, false)
}

/// Reports whether a note's line sounds its pitch in the slice, struck there or, without `attacked`, held on from before.
fn holds_on(slice: &Slice, note: &SliceNote, attacked: bool) -> bool {
    slice.notes.iter().any(|n| is_same_line(n, note) && n.midi == note.midi && n.attacked == attacked)
}
