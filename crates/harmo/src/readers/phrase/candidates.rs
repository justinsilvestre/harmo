//! Finds the moments at which a phrase may end, with what the score and the cadences say about each:
//! every onset of a melody note, every cadence's arrival, and the last onset of the piece.

use super::LOOK_AHEAD;
use super::melody::MelodyNote;
use crate::readers::cadence::Cadence;
use crate::score::slicing::Slice;

/// A moment at which a phrase may end.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    pub slice: usize,
    pub time: f64,
    /// The gap after the melody note that begins here, if one does.
    pub gap: Option<Gap>,
    /// The cadence that arrives here, if one does.
    pub cadence: Option<Cadence>,
    /// When the fermata ends, if the melody note that begins here is the last before a fermata ends.
    /// The listener hears the fermata only then, when the held note or rest gives way.
    pub fermata_end: Option<f64>,
    /// The time from here to the next barline, which places a phrase that begins here in the bar.
    pub before_barline: f64,
}

/// The gap after a melody note, as heard by `LOOK_AHEAD` quarter notes after its onset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    /// The time from the note's onset to the next note's onset.
    pub onset_interval: f64,
    /// The part of that time in which the note no longer sounds.
    pub rest: f64,
    /// The mean time between onsets of the melody notes before this one.
    pub mean_interval: f64,
}

impl Gap {
    /// The gap relative to the mean interval: 1 for a note as long as usual, followed by no rest.
    pub fn score(&self) -> f64 {
        (self.onset_interval + self.rest) / self.mean_interval
    }
}

/// Returns the candidates of a piece in time order, given its melody.
pub fn candidates(slices: &[Slice], melody: &[MelodyNote], cadences: &[Cadence]) -> Vec<Candidate> {
    let notes = melody_gaps(slices, melody);
    let barlines = next_barlines(slices);
    let last_attack = slices.iter().rposition(|slice| slice.notes.iter().any(|note| note.attacked));
    let mut at: Vec<usize> =
        notes.iter().map(|&(slice, _)| slice).chain(cadences.iter().map(|c| c.slice)).collect();
    at.extend(last_attack);
    at.sort_unstable();
    at.dedup();
    let candidate = |index: usize| {
        let note = notes.binary_search_by_key(&index, |&(slice, _)| slice).ok().map(|n| notes[n].1);
        Candidate {
            slice: index,
            time: slices[index].start,
            gap: note.flatten(),
            cadence: cadences.iter().find(|c| c.slice == index).copied(),
            fermata_end: None,
            before_barline: barlines[index] - slices[index].start,
        }
    };
    let mut found: Vec<Candidate> = at.into_iter().map(candidate).collect();
    mark_fermatas(&mut found, slices);
    found
}

/// Returns the slice where each melody note begins, with the gap after the note. The first note has none,
/// since no interval precedes it to compare with.
fn melody_gaps(slices: &[Slice], melody: &[MelodyNote]) -> Vec<(usize, Option<Gap>)> {
    let end = slices.last().map_or(0.0, |s| s.start + s.duration);
    let mut gaps = Vec::with_capacity(melody.len());
    let mut interval_sum = 0.0;
    for (n, note) in melody.iter().enumerate() {
        let next = melody.get(n + 1).map_or(end, |next| next.onset);
        let heard_next = next.min(note.onset + LOOK_AHEAD);
        let release = (note.onset + note.duration).min(heard_next);
        let gap = (n > 0).then(|| Gap {
            onset_interval: heard_next - note.onset,
            rest: heard_next - release,
            mean_interval: interval_sum / n as f64,
        });
        let slice = slices.partition_point(|s| s.start < note.onset - 1e-6);
        if slice < slices.len() {
            gaps.push((slice, gap));
        }
        interval_sum += next - note.onset;
    }
    gaps.dedup_by_key(|(slice, _)| *slice);
    gaps
}

/// Returns, for each slice, the time of the first barline after its start.
fn next_barlines(slices: &[Slice]) -> Vec<f64> {
    let end = slices.last().map_or(0.0, |s| s.start + s.duration);
    let mut barlines = vec![end; slices.len()];
    for index in (0..slices.len().saturating_sub(1)).rev() {
        let next = &slices[index + 1];
        barlines[index] =
            if next.measure != slices[index].measure { next.start } else { barlines[index + 1] };
    }
    barlines
}

/// Marks the last candidate before each fermata ends with the time it ends: the start of the first slice
/// after it. `Slice::phrase` counts the fermatas ended by each slice's start.
fn mark_fermatas(found: &mut [Candidate], slices: &[Slice]) {
    for index in 1..slices.len() {
        if slices[index].phrase > slices[index - 1].phrase {
            let before = found.partition_point(|c| c.slice < index);
            if let Some(candidate) = before.checked_sub(1).map(|last| &mut found[last]) {
                candidate.fermata_end.get_or_insert(slices[index].start);
            }
        }
    }
}
