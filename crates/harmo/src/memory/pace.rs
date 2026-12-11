//! The pace heard so far, from the notes alone: the metric level at which new harmonies have been
//! sounding. A new harmony is heard where the bass is struck on a pitch class that was not sounding
//! just before, together with at least one other new pitch class, as when a whole chord is struck
//! anew; a bass moving under held chords, a single line and the notes of an arpeggio one at a time do
//! not count. Kostka, Payne and Almén call the rate at which chords change the harmonic rhythm
//! (2023, p. 149).
//!
//! No rule reads it yet: only the probes of `bench --expert-context` do, to measure what a rule using
//! it could gain (see the listener-memory design).

use crate::pitch::pitch_class;
use crate::score::slicing::Slice;

/// How many of the latest new harmonies set the pace.
const LATEST: usize = 8;
/// The fewest new harmonies heard before the pace is known.
const LEAST: usize = 4;
/// The fewest pitch classes, the bass's among them, that must be new for a slice to sound a new harmony.
const LEAST_NEW: usize = 2;

/// Returns, for each slice, whether it sounds a new harmony by the notes alone.
pub fn new_harmonies(slices: &[Slice]) -> Vec<bool> {
    (0..slices.len()).map(|at| is_new_harmony(slices, at)).collect()
}

/// Reports whether a slice strikes its bass, and at least one more pitch class, on pitch classes that
/// were not sounding in the slice before.
pub fn is_new_harmony(slices: &[Slice], at: usize) -> bool {
    let slice = &slices[at];
    let before: u16 = match at.checked_sub(1) {
        Some(previous) => classes(&slices[previous]),
        None => 0,
    };
    let Some(bass) = slice.bass().filter(|note| note.attacked) else { return false };
    let is_new = |tpc| before & (1 << pitch_class(tpc)) == 0;
    if !is_new(bass.tpc) {
        return false;
    }
    let struck = slice.notes.iter().filter(|n| n.attacked && is_new(n.tpc));
    let new: u16 = struck.fold(0, |set, n| set | (1 << pitch_class(n.tpc)));
    new.count_ones() as usize >= LEAST_NEW
}

fn classes(slice: &Slice) -> u16 {
    slice.notes.iter().fold(0, |set, n| set | (1 << pitch_class(n.tpc)))
}

/// Returns, for each slice, the metric level reached by three in four of the latest changes heard
/// before it, once enough have been heard. `changes` gives the start and metric level of each change,
/// in order.
pub fn pace_levels(slices: &[Slice], changes: &[(f64, u8)]) -> Vec<Option<u8>> {
    let level_before = |slice: &Slice| {
        let heard = changes.partition_point(|(time, _)| *time < slice.start - 1e-6);
        let recent = &changes[heard.saturating_sub(LATEST)..heard];
        (recent.len() >= LEAST).then(|| {
            let mut levels: Vec<u8> = recent.iter().map(|(_, level)| *level).collect();
            levels.sort_unstable();
            levels[levels.len() / 4]
        })
    };
    slices.iter().map(level_before).collect()
}

/// Returns the pace heard before each slice, from the new harmonies the notes sound.
pub fn pace_from_notes(slices: &[Slice]) -> Vec<Option<u8>> {
    let onsets = new_harmonies(slices);
    let changes: Vec<(f64, u8)> =
        slices.iter().zip(&onsets).filter(|(_, new)| **new).map(|(s, _)| (s.start, s.metric_level)).collect();
    pace_levels(slices, &changes)
}
