//! Compares the readings offered in two saved bench runs moment by moment, and finds the places where a change
//! helped and where it hurt.

pub mod experts;
pub mod frame_effect;
pub mod places;
pub mod position;
pub mod print;
pub mod relation;
pub mod summary;

use crate::judging_point::JudgingPoint;
use crate::offered::lists::{ListRun, OfferedLists};
use crate::report::RunRecord;
use places::{Place, compare_piece};
use rayon::prelude::*;
use std::collections::BTreeMap;

/// The places where two runs differ, and the labelled frames paired in each piece.
pub struct Comparison {
    pub places: Vec<Place>,
    pub paired_frames: BTreeMap<String, usize>,
    /// Pieces that only one of the runs holds.
    pub unpaired_pieces: usize,
}

/// Pairs the readings offered in the two runs, as they stand at `point`, piece by piece, keeping the pieces whose id contains `piece_filter` when it is given.
/// Fails when either run lacks the readings offered at that point.
pub fn compare(
    before: &RunRecord,
    after: &RunRecord,
    piece_filter: Option<&str>,
    point: JudgingPoint,
) -> Result<Comparison, String> {
    let (old, new) = (decoded(before, "before", point)?, decoded(after, "after", point)?);
    let wanted = |id: &String| piece_filter.is_none_or(|text| id.contains(text));
    let pairs: Vec<(&String, &Vec<ListRun>, &Vec<ListRun>)> = old
        .iter()
        .filter(|(id, _)| wanted(id))
        .filter_map(|(id, runs)| Some((id, runs, new.get(id)?)))
        .collect();
    let unpaired_pieces = old.len() + new.len() - 2 * old.keys().filter(|id| new.contains_key(*id)).count();
    let compared: Vec<_> =
        pairs.par_iter().map(|(id, old, new)| ((*id).clone(), compare_piece(id, old, new))).collect();
    let mut comparison = Comparison { places: vec![], paired_frames: BTreeMap::new(), unpaired_pieces };
    for (id, piece) in compared {
        comparison.paired_frames.insert(id, piece.paired_frames);
        comparison.places.extend(piece.places);
    }
    Ok(comparison)
}

/// The decoded readings offered in each piece of a run, by piece id.
fn decoded(
    run: &RunRecord,
    side: &str,
    point: JudgingPoint,
) -> Result<BTreeMap<String, Vec<ListRun>>, String> {
    if let Some(why) = run.why_not_judged_at(point) {
        return Err(format!("the {side} run ({}) cannot be compared: {why}", run.label));
    }
    let recorded: Vec<(String, &OfferedLists)> = run
        .pieces
        .iter()
        .filter_map(|piece| piece.judged.at(point).as_ref().map(|judged| (piece.id.clone(), &judged.lists)))
        .collect();
    recorded.into_par_iter().map(|(id, lists)| Ok((id, lists.decode()?))).collect()
}
