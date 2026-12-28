//! Judges, from a note's melodic context and metre alone, whether it makes an ornamental figure.
//! The judgement names no chord, so every chord reading of a slice hears the same figures.

use crate::rules::grounds::HeardNote;
use crate::score::slicing::{Slice, SliceNote};

/// How far past the start of the slice the judgement may look for a note's resolution, in quarter notes.
pub const LOOK_AHEAD: f64 = 2.0;

/// The ornamental figures a sounding note can be judged to make without naming a chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrnamentFigure {
    /// Attacked off the beat, approached by step from a note just released and left by step,
    /// as a passing or neighboring tone is.
    Passing,
    /// Held into a stronger beat and resolved down by step.
    Suspension,
    /// Struck again on a stronger beat than the same pitch just before it, and resolved down by step
    /// while the bass holds: a suspension that is not tied to its preparation.
    RestruckSuspension,
}

/// Returns the figure that note `note` of slice `index` makes, if any.
/// It looks ahead no further than `LOOK_AHEAD` for the note's resolution.
pub fn ornament_figure(slices: &[Slice], index: usize, note: &SliceNote) -> Option<OrnamentFigure> {
    let slice = &slices[index];
    let (release, resolution) = resolution_step(slices, index, note)?;
    let is_suspended = !note.attacked && slice.metric_level >= 2 && slice.metric_level > note.onset_level;
    if is_suspended {
        return (resolution < 0).then_some(OrnamentFigure::Suspension);
    }
    if is_restruck_suspension(slices, index, note) {
        let is_bass_held = release.bass().is_some_and(|b| !b.attacked);
        return (resolution < 0 && is_bass_held).then_some(OrnamentFigure::RestruckSuspension);
    }
    let is_weak = note.onset_level < 2 && slice.metric_level < 2;
    (is_weak && is_approached_by_step(slices, index, note)).then_some(OrnamentFigure::Passing)
}

/// Returns the slice where this note is released and the signed step, in semitones, to a note attacked there,
/// if the release falls within the look-ahead and such a note lies one or two semitones away.
fn resolution_step<'a>(slices: &'a [Slice], index: usize, note: &SliceNote) -> Option<(&'a Slice, i32)> {
    let to = resolution(slices, index, note)?;
    Some((&slices[to.slice()], to.note(slices).midi - note.midi))
}

/// Returns the nearest note one or two semitones away that is attacked in the slice where this note is released, if the
/// release falls within the look-ahead and there is such a note.
pub fn resolution(slices: &[Slice], index: usize, note: &SliceNote) -> Option<HeardNote> {
    let limit = slices[index].start + LOOK_AHEAD;
    let release = (index + 1..slices.len())
        .take_while(|&at| slices[at].start <= limit)
        .find(|&at| !slices[at].notes.iter().any(|n| n.midi == note.midi && !n.attacked))?;
    let distance = |n: &SliceNote| (n.midi - note.midi).abs();
    let struck = slices[release].notes.iter().enumerate().filter(|(_, n)| n.attacked);
    let steps = struck.filter(|(_, n)| (1..=2).contains(&distance(n)));
    let (place, _) = steps.min_by_key(|(_, n)| distance(n))?;
    Some(HeardNote::at(slices, (release, place)))
}

/// Returns whether an upper note struck on a beat repeats a note struck on a weaker position just before,
/// as a suspension struck again rather than tied to its preparation is.
/// A chord tone repeated into the next chord looks the same, so the caller also asks that the note
/// resolve while the bass holds, within the chord it was suspended into.
fn is_restruck_suspension(slices: &[Slice], index: usize, note: &SliceNote) -> bool {
    let slice = &slices[index];
    let is_upper = slice.bass().is_some_and(|b| b.midi != note.midi);
    let Some(before) = index.checked_sub(1).map(|i| &slices[i]) else { return false };
    let is_prepared = before.notes.iter().any(|n| n.midi == note.midi && n.onset_level < slice.metric_level);
    note.attacked && slice.metric_level >= 2 && is_upper && is_prepared
}

/// Returns whether the slice before the note's onset sounds a note a step away that stops at the onset.
pub fn is_approached_by_step(slices: &[Slice], index: usize, note: &SliceNote) -> bool {
    let onset = onset_index(slices, index, note);
    let Some(before) = onset.checked_sub(1).map(|i| &slices[i]) else { return false };
    let continues = |midi: i32| slices[onset].notes.iter().any(|n| n.midi == midi && !n.attacked);
    before.notes.iter().any(|n| (1..=2).contains(&(n.midi - note.midi).abs()) && !continues(n.midi))
}

/// Returns the index of the slice in which the note sounding in slice `index` was attacked.
fn onset_index(slices: &[Slice], index: usize, note: &SliceNote) -> usize {
    let mut onset = index;
    while onset > 0 && !slices[onset].notes.iter().any(|n| n.midi == note.midi && n.attacked) {
        onset -= 1;
    }
    onset
}
