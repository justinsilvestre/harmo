//! The resolutions heard next, by which `KEY_FIT` prefers the key the music is resolving into to one closely related to it:
//! a dominant that reaches its tonic, where the notes that tell the two keys apart agree.

use super::chords::{HeardChord, resolves};
use super::closes::{are_closely_related, scale};
use crate::offers::beat::BEAT_LEVEL;
use crate::pitch::pitch_class;
use crate::score::lines::{Adjacent, next_in_line, onset_index, previous_in_line};
use crate::score::slicing::{Slice, SliceNote};

/// Whether the note, sounding in slice `at`, is a passing or neighbour note: struck off the beat, and reached and left by
/// step in its line.
pub(super) fn is_ornament(slices: &[Slice], at: usize, note: &SliceNote) -> bool {
    let is_step = |adjacent: Adjacent| match adjacent {
        Adjacent::Note { slice, index } => {
            (1..=2).contains(&(slices[slice].notes[index].midi - note.midi).abs())
        }
        Adjacent::Silence | Adjacent::Beyond => false,
    };
    slices[onset_index(slices, at, note)].metric_level < BEAT_LEVEL
        && is_step(previous_in_line(slices, at, note))
        && is_step(next_in_line(slices, at, note, f64::INFINITY))
}

/// The pitch classes that sound in slice `at` other than as passing or neighbour notes, as a bit set.
pub(super) fn essential(slices: &[Slice], at: usize) -> u16 {
    let notes = slices[at].notes.iter().filter(|note| !is_ornament(slices, at, note));
    notes.fold(0, |set, note| set | 1 << pitch_class(note.tpc))
}

/// For each key, the related key just before which it comes, if any, where the keys stand in the order `is_before`: of the
/// keys closely related to it (`are_closely_related`) that come before it, the first such that
/// - of the two, `key` is the one whose dominant is next heard to reach its tonic, among `chords` up to slice `end`, the
///   resolution under way at the moment, slice `now`, counting; and
/// - the last note heard that belongs to only one of the two, passing and neighbour notes aside, belongs to `key`, both up to
///   the moment and up to `end`: "the consistent use of accidentals that distinguish the second key from the first key"
///   (Kostka, Payne and Almén 2023, p. 299).
pub fn resolving<const N: usize>(
    slices: &[Slice],
    (now, end): (usize, usize),
    chords: &[HeardChord],
    is_before: impl Fn(usize, usize) -> bool,
) -> [Option<usize>; N] {
    let begun = chords.partition_point(|heard| heard.slice <= now);
    let heard = &chords[begun.saturating_sub(2)..chords.partition_point(|heard| heard.slice <= end)];
    let next = |key: usize| heard.windows(2).position(|pair| resolves(&pair[0], &pair[1], key));
    let resolutions: [Option<usize>; N] = std::array::from_fn(next);
    let mut essentials: Vec<Option<u16>> = vec![None; end + 1];
    let mut belongs = |key: usize, other: usize, up_to: usize| {
        (0..=up_to).rev().find_map(|at| {
            let notes = *essentials[at].get_or_insert_with(|| essential(slices, at));
            let fits = |key: usize| notes & !scale(key) == 0;
            (fits(key) != fits(other)).then(|| fits(key))
        }) == Some(true)
    };
    std::array::from_fn(|key| {
        let resolution = resolutions[key]?;
        let mut before: Vec<usize> = (0..N)
            .filter(|&other| are_closely_related(key, other) && is_before(other, key))
            .filter(|&other| resolutions[other].is_none_or(|earlier| earlier > resolution))
            .collect();
        before.retain(|&other| belongs(key, other, now) && belongs(key, other, end));
        before.into_iter().reduce(|first, other| if is_before(other, first) { other } else { first })
    })
}
