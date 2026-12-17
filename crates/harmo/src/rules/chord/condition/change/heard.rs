//! The test of a change read from the notes heard (decision 38 of docs/design/listener-state.md): the notes
//! sounding, and those an implied voice holds after they stop (`score::texture`). A change comes into play where a
//! note is struck and the notes heard hold a whole triad with a note outside the chord held, struck there or
//! earlier and heard since. Its bass is the lowest note heard, and its approach is read by whether the bass moved
//! since the chord held began: a bass struck at a new pitch since then came to it by step or by leap from the bass
//! before it, and one that has gone on at its pitch, held or struck again, is held. The change belongs where the
//! notes that state it began: at the first note of the turn in which the triad becomes whole, or earlier, where a
//! note of the triad outside the chord held was struck earlier and has been heard since. A slice from that place
//! on whose report point reaches the slice where the triad becomes whole takes the change, so a chord held whose
//! bass came to it by leap is ruled out there, and no earlier moment is heard again.

use super::{ChangeInPlay, Ruled, another_chord, is_seventh_of, previous_bass, returns};
use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::heard::lagged_slice;
use crate::pitch::pitch_class;
use crate::rules::chord::nonchord_tone::{Motion, motion};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::score::slicing::{Slice, SliceNote};
use crate::score::texture::line_notes::line_of;
use crate::score::texture::{TextureAnalysis, Why};
use crate::theory::chord::Chord;

/// What the notes heard give the test of a change at one slice, the same for every history.
pub struct Ahead {
    /// The slice the test is read at.
    pub index: usize,
    /// For each slice from it up to its report point, the notes heard there as the report point hears them.
    heard: Vec<HeardSlice>,
}

/// The notes heard at one slice, lowest first, as a slice whose notes held by an implied voice count as not
/// struck, with the slice where each was struck.
struct HeardSlice {
    index: usize,
    slice: Slice,
    onsets: Vec<usize>,
}

/// The texture as one history reads it for the test of a change.
pub struct Texture<'h> {
    pub analysis: &'h TextureAnalysis,
    pub ahead: &'h Ahead,
    /// The first slice of the chord the history holds.
    pub chord_began: usize,
}

impl Ahead {
    /// Reads the notes heard from slice `index` up to its report point.
    pub fn at(analysis: &TextureAnalysis, slices: &[Slice], index: usize) -> Ahead {
        let report = lagged_slice(slices, index, LOOK_AHEAD);
        let heard = (index..=report).map(|at| heard_slice(analysis, slices, at, report)).collect();
        Ahead { index, heard }
    }

    fn report(&self) -> usize {
        self.heard.last().map_or(self.index, |heard| heard.index)
    }
}

/// Returns the change in play after the context's slice, given the one in play before it, or why the notes heard
/// rule the chord out.
pub fn follow(
    context: &ChordSliceContext,
    before: Option<ChangeInPlay>,
    texture: &Texture,
) -> Result<Option<ChangeInPlay>, Ruled> {
    let chord = context.chord;
    let Some(here) = texture.ahead.heard.first() else { return Ok(before) };
    let Some(bass) = here.slice.bass() else { return Ok(before) };
    if let Some(change) = before {
        let other = another_chord(&here.slice, chord, false);
        let is_held = bass.midi == change.bass || !bass.attacked;
        let returns = other.is_none() && returns(&here.slice, chord, change.other);
        return match (returns, is_held) {
            (true, _) => Ok(None),
            (false, true) => Ok(Some(ChangeInPlay { other: change.other | other.unwrap_or(0), ..change })),
            (false, false) => Err(Ruled::ChangeNotReturned),
        };
    }
    let stated = texture.ahead.heard.iter().find_map(|heard| {
        let is_struck = heard.slice.notes.iter().any(|note| note.attacked);
        is_struck.then(|| another_chord(&heard.slice, chord, false).map(|other| (heard, other))).flatten()
    });
    let Some((heard, other)) = stated else { return Ok(None) };
    if place(texture, heard, chord, other) > context.index {
        return Ok(None);
    }
    let is_leap = matches!(approach(context.slices, texture, heard), Some(Motion::Leap(_) | Motion::Silence));
    match (is_leap, heard.index == context.index) {
        (true, _) => Err(Ruled::ChangeByLeap),
        (false, true) => Ok(Some(ChangeInPlay { bass: bass.midi, from_start: false, other })),
        (false, false) => Ok(None),
    }
}

/// Returns where the change the notes heard at `heard` state belongs: at the first note of the turn in which the
/// triad becomes whole, or earlier, where a note of the triad outside `chord` was struck earlier and has been
/// heard since.
fn place(texture: &Texture, heard: &HeardSlice, chord: Chord, other: u16) -> usize {
    let report = texture.ahead.report();
    let struck = heard.slice.notes.iter().filter(|note| note.attacked);
    let of_figure = is_on(Alternative::ChangePlacedByFigures);
    let turn_began =
        |note: &SliceNote| texture.analysis.turn_began(line_of(note), (heard.index, report), of_figure);
    let turn = struck.filter_map(turn_began).min();
    let is_outside = |note: &SliceNote| {
        chord.member_index_enharmonic(note.tpc).is_none()
            && !is_seventh_of(chord, note.tpc)
            && other & 1 << pitch_class(note.tpc) != 0
    };
    let outside = heard.slice.notes.iter().zip(&heard.onsets).filter(|(note, _)| is_outside(note));
    outside.map(|(_, &onset)| onset).chain(turn).fold(heard.index, usize::min)
}

/// Returns how the lowest note heard at `heard` came to its pitch since the chord held began, or `None` where it
/// has gone on at its pitch since then, held or struck again. A rest of its line between two of its notes is no
/// move: the note after the rest comes from the line's note before it.
fn approach(slices: &[Slice], texture: &Texture, heard: &HeardSlice) -> Option<Motion> {
    let (mut note, mut onset) = (*heard.slice.bass()?, heard.onsets[0]);
    while onset > texture.chord_began {
        let before = last_in_line(slices, (texture.chord_began, onset), &note);
        let Some((at, previous)) = before.or_else(|| Some((onset - 1, previous_bass(slices, onset, &note)?)))
        else {
            return Some(Motion::Silence);
        };
        if !is_same_pitch(&previous, &note) {
            return Some(motion(&previous, &note));
        }
        onset = onset_of(slices, at, &previous);
        note = previous;
    }
    None
}

/// Reports whether two notes of the bass lie at one pitch, or, with `Alternative::ChangeOctaveHeld`, an octave
/// apart or more.
fn is_same_pitch(one: &SliceNote, other: &SliceNote) -> bool {
    match is_on(Alternative::ChangeOctaveHeld) {
        true => (one.midi - other.midi) % 12 == 0,
        false => one.midi == other.midi,
    }
}

/// Returns the last note that `note`'s line sounds before slice `onset` and not before slice `from`, nearest in
/// pitch to `note`, with the slice where it sounds.
fn last_in_line(
    slices: &[Slice],
    (from, onset): (usize, usize),
    note: &SliceNote,
) -> Option<(usize, SliceNote)> {
    (from..onset).rev().find_map(|at| {
        let in_line = slices[at].notes.iter().filter(|other| line_of(other) == line_of(note));
        in_line.min_by_key(|other| (other.midi - note.midi).abs()).map(|other| (at, *other))
    })
}

/// Returns the notes heard at slice `at` once slice `report` has sounded.
fn heard_slice(analysis: &TextureAnalysis, slices: &[Slice], at: usize, report: usize) -> HeardSlice {
    let mut heard: Vec<(SliceNote, usize)> = analysis
        .notes_at(slices, at, report)
        .into_iter()
        .map(|heard| match heard.why {
            Why::Sounding => (heard.note, onset_of(slices, at, &heard.note)),
            Why::ImpliedVoice { struck, .. } => (SliceNote { attacked: false, ..heard.note }, struck),
        })
        .collect();
    heard.sort_by_key(|(note, _)| note.midi);
    let (notes, onsets) = heard.into_iter().unzip();
    HeardSlice { index: at, slice: Slice { notes, ..slices[at].clone() }, onsets }
}

/// Returns the slice where `note`, sounding at slice `at`, was struck.
fn onset_of(slices: &[Slice], at: usize, note: &SliceNote) -> usize {
    let same = |other: &SliceNote| line_of(other) == line_of(note) && other.midi == note.midi;
    let mut onset = at;
    while onset > 0 {
        let here = slices[onset].notes.iter().find(|other| same(other));
        let is_held = here.is_some_and(|here| !here.attacked) && slices[onset - 1].notes.iter().any(same);
        if !is_held {
            break;
        }
        onset -= 1;
    }
    onset
}
