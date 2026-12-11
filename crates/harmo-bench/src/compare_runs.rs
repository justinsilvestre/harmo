//! Compares the readings offered in two saved bench runs moment by moment, and finds the places where a change
//! helped and where it hurt.

pub mod experts;
pub mod frame_effect;
pub mod places;
pub mod position;
pub mod print;
pub mod relation;
pub mod summary;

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

/// Pairs the runs piece by piece, keeping the pieces whose id contains `piece_filter` when it is given.
/// Fails when either run lacks the readings offered at each moment.
pub fn compare(
    before: &RunRecord,
    after: &RunRecord,
    piece_filter: Option<&str>,
) -> Result<Comparison, String> {
    let (old, new) = (decoded(before, "before")?, decoded(after, "after")?);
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

/// Reports whether a run records the readings offered at each moment of every piece, which older runs lack.
pub fn records_offered_lists(run: &RunRecord) -> bool {
    !run.pieces.is_empty() && run.pieces.iter().all(|piece| piece.offered_lists.is_some())
}

/// The decoded readings offered in each piece of a run, by piece id.
fn decoded(run: &RunRecord, side: &str) -> Result<BTreeMap<String, Vec<ListRun>>, String> {
    if !records_offered_lists(run) {
        return Err(format!(
            "the {side} run ({}) does not record the readings offered at each moment",
            run.label
        ));
    }
    let recorded: Vec<(String, &OfferedLists)> = run
        .pieces
        .iter()
        .filter_map(|piece| piece.offered_lists.as_ref().map(|lists| (piece.id.clone(), lists)))
        .collect();
    recorded.into_par_iter().map(|(id, lists)| Ok((id, lists.decode()?))).collect()
}
