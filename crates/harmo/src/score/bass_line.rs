//! The bass line around a moment, read from the written voices. Any note may be the lowest that sounds, but not every
//! lowest note is the bass: in a broken chord the notes above the real bass are "inner voices that are simply filling in the
//! chords" (Kostka, Payne and Almén 2023, p. 115). So the bass is taken from the voices that sound lowest under others, and a
//! note of a figure that only returns above a lower one is left out.

use super::slicing::{Slice, SliceNote};
use crate::pitch::Tpc;

/// How far before the moment the line is read, in quarter notes.
const BEFORE: f64 = 8.0;
/// How far after the moment its notes are read.
const AFTER: f64 = 1.5;
/// How far after the moment the voices that carry it are looked for.
const VOICES_AFTER: f64 = 2.0;

/// A note struck in the bass.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BassNote {
    pub slice: usize,
    pub midi: i32,
    pub tpc: Tpc,
    /// The metric level at which it is struck.
    pub level: u8,
}

/// The notes struck in the bass around a moment.
#[derive(Debug)]
pub struct BassLine {
    /// The voices that carry the bass, each by its part and its voice within the part.
    voices: Vec<(u16, u16)>,
    before: Vec<BassNote>,
    from: Vec<BassNote>,
}

impl BassLine {
    /// Reads the line from two bars of four before slice `at` until a beat and a half after it.
    pub fn around(slices: &[Slice], at: usize) -> BassLine {
        let moment = slices[at].start;
        let first = slices.partition_point(|slice| slice.start < moment - BEFORE);
        let until = |after: f64| slices.partition_point(|slice| slice.start < moment + after);
        let voices = lowest_voices(&slices[first..until(VOICES_AFTER)]);
        let struck = (first..until(AFTER)).filter_map(|slice| struck_in(slices, slice, &voices)).collect();
        let (before, from) = without_inner_notes(struck).into_iter().partition(|note| note.slice < at);
        BassLine { voices, before, from }
    }

    /// The notes struck before the moment, in order.
    pub fn before(&self) -> &[BassNote] {
        &self.before
    }

    /// The first note struck from the moment on.
    pub fn next(&self) -> Option<&BassNote> {
        self.from.first()
    }

    /// Whether the voice of a note carries the bass.
    pub fn carries(&self, note: &SliceNote) -> bool {
        self.voices.contains(&(note.part, note.voice))
    }
}

/// The voices that sound lowest where more than one note sounds.
fn lowest_voices(slices: &[Slice]) -> Vec<(u16, u16)> {
    let mut voices = Vec::new();
    for slice in slices.iter().filter(|slice| slice.notes.len() > 1) {
        let voice = (slice.notes[0].part, slice.notes[0].voice);
        if !voices.contains(&voice) {
            voices.push(voice);
        }
    }
    voices
}

/// The lowest note that the voices sound in a slice, if it is struck there.
fn struck_in(slices: &[Slice], at: usize, voices: &[(u16, u16)]) -> Option<BassNote> {
    let slice = &slices[at];
    let lowest = slice.notes.iter().find(|note| voices.contains(&(note.part, note.voice)))?;
    let (midi, tpc, level) = (lowest.midi, lowest.tpc, slice.metric_level);
    lowest.attacked.then_some(BassNote { slice: at, midi, tpc, level })
}

/// Leaves out each note that a lower one precedes and that returns after or before a lower one, as the upper notes of an
/// alternating figure do.
fn without_inner_notes(struck: Vec<BassNote>) -> Vec<BassNote> {
    let midi = |index: Option<usize>| index.and_then(|index| struck.get(index)).map(|note| note.midi);
    let is_inner = |index: usize| {
        let note = struck[index].midi;
        let is_lower = |other: Option<i32>| other.is_some_and(|other| other < note);
        let returns = midi(index.checked_sub(2)) == Some(note)
            || is_lower(midi(Some(index + 1))) && midi(Some(index + 2)) == Some(note);
        is_lower(midi(index.checked_sub(1))) && returns
    };
    (0..struck.len()).filter(|&index| !is_inner(index)).map(|index| struck[index]).collect()
}
