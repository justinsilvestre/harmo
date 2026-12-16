//! Draws the readings offered whose category a refinement of the rules would change, for each refinement tried.

use super::{Candidate, PieceCandidates, id_hash, mix, rule_of};
use crate::differences::piece::errors::describe;
use crate::practical::tally::PieceExperts;
use crate::practical::{Kind, Refinements};
use crate::runner::{BenchPiece, EvalConfig};
use harmo::engine::search::Analysis;

/// Returns what a piece contributes to a draw of trials: for each refinement in `Refinements::TRIED`, every
/// reading offered at a frame that the main expert labels whose category the refinement changes.
/// The readings are those offered `config.offer_lag` quarter notes after each moment, as in a draw of alternatives.
pub(crate) fn trials(
    piece: &BenchPiece,
    index: usize,
    (analysis, frames): (&Analysis, usize),
    (config, seed): (&EvalConfig, u64),
) -> PieceCandidates {
    let offered = crate::slice_offers::offers_by_frame(analysis, &piece.slices, frames, config);
    let kinds_by = |refinements| PieceExperts::new(piece, config).with(refinements).offered_kinds(&offered);
    let before = kinds_by(Refinements::NONE);
    let experts = PieceExperts::new(piece, config);
    let credits = experts.offered_credits(&offered);
    let groups = Refinements::TRIED.len();
    let labelled = (0..frames).filter(|&frame| experts.is_labelled(frame)).count();
    let mut found =
        PieceCandidates { frames: labelled as u64, in_group: vec![0; groups], best: vec![None; groups] };
    for (group, (_, refinements)) in Refinements::TRIED.iter().enumerate() {
        for (frame, rank) in moved(&before, &kinds_by(*refinements)) {
            found.in_group[group] += 1;
            let rank_hash = mix(seed, id_hash(&piece.id), (frame * 8 + rank) as u64);
            if found.best[group].as_ref().is_none_or(|b| rank_hash < b.rank) {
                let kind = before[frame][rank];
                let rule = rule_of(kind, credits[frame].get(rank).copied().flatten());
                let engine = describe(Some(&offered[frame][rank].label));
                found.best[group] =
                    Some(Candidate { rank: rank_hash, piece: index, frame, kind, rule, engine });
            }
        }
    }
    found
}

/// Returns the frame and the rank of each reading offered whose category differs between two judgments of the
/// same readings.
fn moved(before: &[Vec<Kind>], after: &[Vec<Kind>]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    for (frame, (was, now)) in before.iter().zip(after).enumerate() {
        for (rank, (a, b)) in was.iter().zip(now).enumerate() {
            if a.category() != b.category() {
                found.push((frame, rank));
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_offered_after_the_first_whose_category_changes_is_drawn_at_its_rank() {
        let before = vec![vec![Kind::Exact, Kind::KeyAndChord]];
        let after = vec![vec![Kind::Exact, Kind::UnexplainedKeyAndChord]];
        assert_eq!(moved(&before, &after), [(0, 1)]);
    }

    #[test]
    fn a_reading_whose_kind_changes_within_its_category_is_not_drawn() {
        let before = vec![vec![Kind::KeyPlacement]];
        let after = vec![vec![Kind::ChordBass]];
        assert_eq!(moved(&before, &after), []);
    }
}
