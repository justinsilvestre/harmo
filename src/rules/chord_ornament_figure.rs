//! Judges, from a note's melodic context and metre alone, whether it makes an ornamental figure.
//! The judgement names no chord, so every chord reading of a slice hears the same figures.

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
    resolution(slices, index, note).map(|(release, to)| (release, to.midi - note.midi))
}

/// Returns the slice where this note is released and the nearest note attacked there one or two semitones away,
/// if the release falls within the look-ahead and there is such a note.
pub fn resolution<'a>(
    slices: &'a [Slice],
    index: usize,
    note: &SliceNote,
) -> Option<(&'a Slice, &'a SliceNote)> {
    let limit = slices[index].start + LOOK_AHEAD;
    let release = slices[index + 1..]
        .iter()
        .take_while(|s| s.start <= limit)
        .find(|s| !s.notes.iter().any(|n| n.midi == note.midi && !n.attacked))?;
    let distance = |n: &&SliceNote| (n.midi - note.midi).abs();
    let to =
        release.notes.iter().filter(|n| n.attacked && (1..=2).contains(&distance(n))).min_by_key(distance)?;
    Some((release, to))
}

/// Returns where a note is released and the note it moves to there, as slice and note indices: the nearest
/// note a step away attacked where it is released, within `LOOK_AHEAD`, as `resolution` finds it.
pub fn resolution_note(slices: &[Slice], index: usize, note: &SliceNote) -> Option<(usize, usize)> {
    let (release, to) = resolution(slices, index, note)?;
    let at = index + 1 + slices[index + 1..].iter().position(|s| std::ptr::eq(s, release))?;
    Some((at, release.notes.iter().position(|n| std::ptr::eq(n, to))?))
}

/// Returns the note that a note comes from in its own part, as slice and note indices: the nearest note
/// of the same part sounding just before its onset that does not sound on past it, or the same pitch
/// struck again. Notes of the melody are preferred for a melody note, and other notes for the others.
pub fn approach_note(slices: &[Slice], index: usize, note: &SliceNote) -> Option<(usize, usize)> {
    let onset = onset_index(slices, index, note);
    let before = onset.checked_sub(1)?;
    let continues = |midi: i32| slices[onset].notes.iter().any(|n| n.midi == midi && !n.attacked);
    let candidates = slices[before]
        .notes
        .iter()
        .enumerate()
        .filter(|(_, n)| n.part == note.part && (n.midi == note.midi || !continues(n.midi)));
    let (position, _) =
        candidates.min_by_key(|(_, n)| (n.melody != note.melody, (n.midi - note.midi).abs()))?;
    Some((before, position))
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
fn is_approached_by_step(slices: &[Slice], index: usize, note: &SliceNote) -> bool {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn note(midi: i32, attacked: bool, onset_level: u8) -> SliceNote {
        SliceNote { tpc: 0, midi, attacked, part: 0, melody: false, onset_level }
    }

    fn slice(start: f64, notes: Vec<SliceNote>, metric_level: u8) -> Slice {
        Slice {
            start,
            duration: 0.5,
            notes,
            measure: 0,
            metric_level,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// C, D, E in eighth notes over a held bass, with D off the beat.
    fn passing_line() -> Vec<Slice> {
        vec![
            slice(0.0, vec![note(48, true, 4), note(60, true, 4)], 4),
            slice(0.5, vec![note(48, false, 4), note(62, true, 1)], 1),
            slice(1.0, vec![note(48, false, 4), note(64, true, 2)], 2),
        ]
    }

    #[test]
    fn a_weak_note_between_steps_is_passing() {
        let slices = passing_line();
        assert_eq!(ornament_figure(&slices, 1, &slices[1].notes[1]), Some(OrnamentFigure::Passing));
    }

    #[test]
    fn a_held_note_that_moves_on_is_not_passing() {
        let slices = passing_line();
        assert_eq!(ornament_figure(&slices, 1, &slices[1].notes[0]), None);
    }

    #[test]
    fn a_note_held_into_a_beat_and_resolved_down_by_step_is_a_suspension() {
        let slices = vec![
            slice(0.0, vec![note(48, true, 2), note(65, true, 1)], 1),
            slice(0.5, vec![note(43, true, 2), note(65, false, 1)], 2),
            slice(1.0, vec![note(43, false, 2), note(64, true, 1)], 1),
        ];
        assert_eq!(ornament_figure(&slices, 1, &slices[1].notes[1]), Some(OrnamentFigure::Suspension));
    }

    #[test]
    fn a_note_held_into_a_beat_and_rising_is_no_suspension() {
        let slices = vec![
            slice(0.0, vec![note(65, true, 1)], 1),
            slice(0.5, vec![note(65, false, 1)], 2),
            slice(1.0, vec![note(67, true, 1)], 1),
        ];
        assert_eq!(ornament_figure(&slices, 1, &slices[1].notes[0]), None);
    }

    /// F struck off the beat and again on the beat over a new bass, then E over the bass held,
    /// unless `bass_moves`, when the bass is struck again with E.
    fn restruck_f(bass_moves: bool) -> Vec<Slice> {
        vec![
            slice(0.0, vec![note(48, true, 1), note(65, true, 1)], 1),
            slice(0.5, vec![note(43, true, 2), note(65, true, 2)], 2),
            slice(1.0, vec![note(43, bass_moves, 2), note(64, true, 1)], 1),
        ]
    }

    #[test]
    fn a_note_struck_again_on_a_beat_and_resolved_down_over_the_bass_is_a_suspension() {
        let slices = restruck_f(false);
        assert_eq!(
            ornament_figure(&slices, 1, &slices[1].notes[1]),
            Some(OrnamentFigure::RestruckSuspension)
        );
    }

    #[test]
    fn a_note_struck_again_that_resolves_as_the_bass_moves_is_no_suspension() {
        let slices = restruck_f(true);
        assert_eq!(ornament_figure(&slices, 1, &slices[1].notes[1]), None);
    }
}
