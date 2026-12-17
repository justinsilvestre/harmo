//! A single chord skip while the other notes hold (docs/design/listener-state.md, decision 36): a line leaps while
//! every other line holds its note or strikes it again, something sounding through the leap, and the note leapt
//! from is found sounding while its line goes on, if it fits one triad or seventh chord with the notes found at
//! the leap.

use super::line_notes::{LineNotes, line_of};
use crate::pitch::pitch_class;
use crate::rules::chord::nonchord_tone::{Motion, motion};
use crate::score::slicing::Slice;

/// A note leapt from that a chord skip holds, from the leap to the slice where it stops.
#[derive(Clone, Copy, Debug)]
pub struct ChordSkip {
    /// The note leapt from, by its index among the line notes.
    pub note: usize,
    /// The slice of the leap, where the note leapt from stops sounding.
    pub from: usize,
    /// The first slice where it is no longer found: its line comes to its pitch or a step from it, the line rests,
    /// or another line moves to a new pitch.
    pub until: usize,
}

/// The intervals above the root of the triads and seventh chords a note leapt from may fit with the notes found.
const CHORDS: [&[u8]; 9] = [
    &[0, 4, 7],
    &[0, 3, 7],
    &[0, 3, 6],
    &[0, 4, 8],
    &[0, 4, 7, 10],
    &[0, 4, 7, 11],
    &[0, 3, 7, 10],
    &[0, 3, 6, 10],
    &[0, 3, 6, 9],
];

/// Returns the chord skips of `slices`, in order of their leap. `found_at(slice)` gives the pitch classes found
/// sounding at a slice before any chord skip, as a set of bits, read from that slice's notes and earlier ones only.
pub fn chord_skips(slices: &[Slice], lines: &LineNotes, found_at: impl Fn(usize) -> u16) -> Vec<ChordSkip> {
    let mut leaps: Vec<(usize, usize)> = Vec::new();
    for strikes in lines.strikes.values() {
        for pair in strikes.windows(2) {
            let ([from], [to]) = (&pair[0].notes[..], &pair[1].notes[..]) else { continue };
            let (before, after) = (&lines.notes[*from], &lines.notes[*to]);
            let is_contiguous = pair[0].is_single
                && pair[1].is_single
                && after.onset == before.release
                && slices[after.onset].replaces_ending.is_none();
            if is_contiguous && matches!(motion(&before.note, &after.note), Motion::Leap(_)) {
                leaps.push((*from, after.onset));
            }
        }
    }
    leaps.sort_by_key(|&(note, at)| (at, note));
    let mut skips: Vec<ChordSkip> = Vec::new();
    for (note, at) in leaps {
        if !is_over_held_notes(slices, lines, note, at) {
            continue;
        }
        let held = skips.iter().filter(|s| s.from <= at && at < s.until);
        let found = held.fold(found_at(at), |pcs, s| pcs | 1 << pitch_class(lines.notes[s.note].note.tpc));
        if fits_one_chord(found | 1 << pitch_class(lines.notes[note].note.tpc)) {
            skips.push(ChordSkip { note, from: at, until: held_until(slices, lines, note, at) });
        }
    }
    skips
}

/// Reports whether, at the leap from `note` at slice `at`, no other line moves to a new pitch and some note of
/// another line sounds through the leap.
fn is_over_held_notes(slices: &[Slice], lines: &LineNotes, note: usize, at: usize) -> bool {
    let line = line_of(&lines.notes[note].note);
    let others_hold = lines.new_pitches[at].iter().all(|other| *other == line);
    let through = slices[at].notes.iter().any(|n| line_of(n) != line && !n.attacked);
    others_hold && through
}

/// Returns the first slice after the leap at `at` where `note`'s line comes to its pitch or a step from it, the line
/// rests, or another line moves to a new pitch; or the number of slices.
fn held_until(slices: &[Slice], lines: &LineNotes, note: usize, at: usize) -> usize {
    let held = &lines.notes[note].note;
    let line = line_of(held);
    let ends = |slice: &Slice, index: usize| {
        let ours = || slice.notes.iter().filter(|n| line_of(n) == line);
        let rests = ours().next().is_none();
        let continues =
            ours().any(|n| n.attacked && matches!(motion(held, n), Motion::Same | Motion::Step(_)));
        let other_moves = lines.new_pitches[index].iter().any(|other| *other != line);
        rests || continues || other_moves
    };
    (at + 1..slices.len()).find(|&index| ends(&slices[index], index)).unwrap_or(slices.len())
}

/// Reports whether the pitch classes `pcs`, as a set of bits, all belong to one triad or seventh chord.
fn fits_one_chord(pcs: u16) -> bool {
    (0..12u8).any(|root| {
        CHORDS.iter().any(|chord| {
            let members = chord.iter().fold(0u16, |bits, interval| bits | 1 << ((root + interval) % 12));
            pcs & !members == 0
        })
    })
}
