//! How much music must have been heard for what the notes say of a moment's readings (`judge`) to stay the same whatever comes after.
//!
//! The listener asks again about one moment after each slice that follows it. Mostly the chords there have ended, their notes have gone
//! on, and the answer is the one found before, so it is found once (`OfferPool::told`).

use crate::offers::beat::{BEAT_LEVEL, end_after, unit};
use crate::score::lines::{Adjacent, next_in_line, onset_index, release_index};
use crate::score::slicing::{Slice, SliceNote};

/// The widest step, an augmented second, in semitones.
const WIDEST_STEP: i32 = 3;

/// The time around a slice in which notes may state a chord (`contradiction::chord_stated_near`).
const NEAR: f64 = 1.0;

/// For each slice, the last slice that is read to tell how the lines and the beats up to that one go on.
pub struct Reach {
    lines: Vec<usize>,
    beats: Vec<usize>,
}

impl Reach {
    /// Finds it for all the slices of a piece. Where the music ends before all is told, no slice is the last.
    pub fn of(slices: &[Slice]) -> Reach {
        let farthest = |read: &dyn Fn(usize) -> usize| {
            let mut farthest = 0;
            let up_to = |at: usize| {
                farthest = farthest.max(read(at));
                farthest
            };
            (0..slices.len()).map(up_to).collect()
        };
        let lines = |at: usize| {
            let struck = slices[at].notes.iter().filter(|note| onset_index(slices, at, note) == at);
            struck.map(|note| line_read(slices, at, note)).max().unwrap_or(at)
        };
        Reach { lines: farthest(&lines), beats: farthest(&|at| beat_read(slices, at)) }
    }

    /// Whether the music heard up to the slice `last` tells all that is read of the lines and the beats up to the slice `end`, and of
    /// the beat that begins after it.
    pub fn is_told(&self, end: usize, last: usize) -> bool {
        self.lines[end] < last && self.beats.get(end + 1).is_some_and(|&read| read < last)
    }
}

/// The last slice read to follow the line of a note struck at the slice `at`:
/// - to the note after it;
/// - where that isn't far, to the one after that, since the two may surround a note of the chord (`stray`);
/// - for as long as the line goes on by steps in one direction (`stray`);
/// - and to a third, where the next is on a weaker beat and all go by step (`let_go`).
fn line_read(slices: &[Slice], at: usize, note: &SliceNote) -> usize {
    let (mut at, mut note) = (at, *note);
    let mut moves: Vec<i32> = Vec::new();
    let mut is_ornament = false;
    while let Adjacent::Note { slice, index } = next_in_line(slices, at, &note, f64::INFINITY) {
        let next = slices[slice].notes[index];
        moves.push(next.midi - note.midi);
        is_ornament |= moves.len() == 1 && next.onset_level < note.onset_level;
        let by_step = moves.iter().all(|by| (1..=WIDEST_STEP).contains(&by.abs()));
        let is_run = by_step && moves.iter().all(|by| by.signum() == moves[0].signum());
        let is_read_on = match moves.len() {
            1 => moves[0].abs() <= 2 * WIDEST_STEP,
            2 => is_run || by_step && is_ornament,
            _ => is_run,
        };
        if !is_read_on {
            return slice;
        }
        (at, note) = (slice, next);
    }
    release_index(slices, at, &note).unwrap_or(usize::MAX)
}

/// The last slice read to tell the beat of the slice `at` and the music within a beat of it.
fn beat_read(slices: &[Slice], at: usize) -> usize {
    let (onset, end) = unit(slices, at, BEAT_LEVEL).window();
    let end = end.max(end_after(slices, at, BEAT_LEVEL));
    if end >= slices.len() {
        return usize::MAX;
    }
    let beat = slices[end].start - slices[onset].start;
    let is_past = |slice: &Slice| slice.start > slices[at].start + beat.max(NEAR) + 1e-3;
    let past = slices[end..].iter().position(is_past);
    past.map_or(usize::MAX, |past| end + past)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line of one note on each beat.
    fn line(notes: &[i32]) -> Vec<Slice> {
        let slice = |(at, &midi): (usize, &i32)| Slice {
            start: at as f64,
            duration: 1.0,
            notes: vec![SliceNote {
                tpc: 0,
                midi,
                attacked: true,
                onset_level: BEAT_LEVEL,
                part: 0,
                voice: 0,
                melody: false,
            }],
            measure: at / 4,
            metric_level: BEAT_LEVEL,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        };
        notes.iter().enumerate().map(slice).collect()
    }

    /// The first slice by which all is told up to the slice `end`, if any is.
    fn told_by(notes: &[i32], end: usize) -> Option<usize> {
        let reach = Reach::of(&line(notes));
        (0..notes.len()).find(|&last| reach.is_told(end, last))
    }

    #[test]
    fn a_note_that_leaps_is_told_once_the_beat_after_it_is_over() {
        assert_eq!(told_by(&[60, 72, 60, 72, 60, 72, 60, 72], 0), Some(4));
    }

    #[test]
    fn a_run_of_steps_is_followed_until_it_leaps() {
        assert_eq!(told_by(&[60, 62, 64, 65, 67, 69, 81, 69, 81], 0), Some(7));
    }

    #[test]
    fn nothing_is_told_for_good_where_the_music_ends_first() {
        assert_eq!(told_by(&[60, 62, 64, 65], 0), None);
    }
}
