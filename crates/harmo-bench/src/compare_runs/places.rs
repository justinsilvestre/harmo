//! Pairs two runs' readings offered in one piece frame by frame and gathers the frames where they differ into
//! places.

use super::frame_effect::{Effect, Group, effects};
use super::relation::kinds_of_difference;
use crate::offered::lists::{ListRun, Offer};

/// Consecutive frames of a piece where both runs offer the same lists, which differ from each other.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub piece: String,
    pub first: usize,
    pub length: usize,
    pub before: Vec<Offer>,
    pub after: Vec<Offer>,
    pub effects: Vec<Effect>,
    pub group: Group,
    /// How the readings that changed differ, such as `key: relative`.
    pub kinds: Vec<String>,
}

/// The places where the runs differ in one piece, and the piece's labelled frames that both runs record.
pub struct PieceComparison {
    pub places: Vec<Place>,
    pub paired_frames: usize,
}

/// Compares the runs of one piece, each sorted by frame.
pub fn compare_piece(piece: &str, before: &[ListRun], after: &[ListRun]) -> PieceComparison {
    let mut places: Vec<Place> = vec![];
    let mut paired_frames = 0;
    for (first, length, old, new) in overlaps(before, after) {
        paired_frames += length;
        if old == new {
            continue;
        }
        match places.last_mut() {
            Some(last) if last.first + last.length == first && last.before == old && last.after == new => {
                last.length += length;
            }
            _ => places.push(place(piece, first, length, (old, new))),
        }
    }
    PieceComparison { places, paired_frames }
}

fn place(piece: &str, first: usize, length: usize, (before, after): (&[Offer], &[Offer])) -> Place {
    let effects = effects(before, after);
    Place {
        piece: piece.to_string(),
        first,
        length,
        group: Group::of(&effects),
        kinds: kinds_of_difference(before, after),
        before: before.to_vec(),
        after: after.to_vec(),
        effects,
    }
}

/// The stretches where a run of each side overlaps, as (first frame, length, before's offers, after's offers).
fn overlaps<'a>(
    before: &'a [ListRun],
    after: &'a [ListRun],
) -> Vec<(usize, usize, &'a [Offer], &'a [Offer])> {
    let (mut i, mut j) = (0, 0);
    let mut stretches = vec![];
    while i < before.len() && j < after.len() {
        let (old, new) = (&before[i], &after[j]);
        let (old_end, new_end) = (old.first + old.length, new.first + new.length);
        let (start, end) = (old.first.max(new.first), old_end.min(new_end));
        if start < end {
            stretches.push((start, end - start, &old.offers[..], &new.offers[..]));
        }
        i += (old_end <= new_end) as usize;
        j += (new_end <= old_end) as usize;
    }
    stretches
}
