//! Bootstrap intervals for the practical verdicts: for each category's share of a set,
//! and for its change from a previous run.

use crate::bootstrap::{Interval, PairedPiece, RESAMPLES, bootstrap, bootstrap_statistic};
use crate::practical::CATEGORIES;
use crate::practical::counts::{PracticalCounts, by_category};
use crate::report::{RunRecord, SetRecord};
use crate::runner::PieceResult;
use std::collections::HashMap;

/// The seed of the practical intervals, shared by those of the readings offered.
pub const SEED: u64 = 5;

/// Returns the low and high ends of the 95% interval of each category's share of the reading ranked first at the end,
/// in percent, from resampling the pieces with replacement. A set without frames has none.
pub fn share_intervals(pieces: &[&PracticalCounts]) -> Option<Vec<(f64, f64)>> {
    let counts: Vec<Vec<f64>> =
        pieces.iter().filter(|p| p.frames > 0).map(|p| frames_and_shares(p)).collect();
    if counts.is_empty() {
        return None;
    }
    let shares = |sums: &[f64]| sums[1..].iter().map(|s| 100.0 * s / sums[0]).collect();
    let intervals = bootstrap_statistic(&counts, (RESAMPLES, SEED), shares);
    Some(intervals.iter().map(|interval| (interval.low, interval.high)).collect())
}

fn frames_and_shares(piece: &PracticalCounts) -> Vec<f64> {
    [piece.frames].into_iter().chain(by_category(&piece.any)).map(|count| count as f64).collect()
}

/// Prints, for each set, the change in each category's share of the reading ranked first at the end from `previous`,
/// in points, with a 95% interval from resampling the set's pieces, paired by id.
/// Pieces missing from either run, or without the verdicts in the previous run, are left out.
pub fn print_practical_intervals(sets: &[SetRecord], results: &[PieceResult], previous: &RunRecord) {
    let old: HashMap<&str, &PracticalCounts> =
        previous.pieces.iter().filter_map(|p| Some((p.id.as_str(), p.practical.as_ref()?))).collect();
    if old.is_empty() {
        println!("verdict ranked first at the end, 95% vs previous: the previous run lacks the verdicts");
        return;
    }
    for set in sets {
        let members = results.iter().filter(|r| set.name == "all" || r.sets.contains(&set.name));
        let pieces: Vec<PairedPiece> =
            members.filter_map(|r| paired_piece(&r.practical, old.get(r.id.as_str())?)).collect();
        if pieces.is_empty() {
            continue;
        }
        let cells: Vec<String> = CATEGORIES
            .iter()
            .zip(bootstrap(&pieces, RESAMPLES, SEED))
            .map(|(category, interval)| format!("{} {}", category.name(), format_interval(&interval)))
            .collect();
        println!("verdict ranked first at the end, 95% vs previous: {:<22} {}", set.name, cells.join("   "));
    }
}

/// Pairs a piece's frames in each category with the previous run's, weighting the piece by its frames.
pub fn paired_piece(now: &PracticalCounts, before: &PracticalCounts) -> Option<PairedPiece> {
    let (new, old) = (by_category(&now.any), by_category(&before.any));
    let frames = now.frames as f64;
    let change = |category: usize| new[category] as f64 - frames * rate(old[category], before.frames);
    (now.frames > 0 && before.frames > 0)
        .then(|| PairedPiece { frames, weighted_changes: (0..CATEGORIES.len()).map(change).collect() })
}

fn rate(part: u64, whole: u64) -> f64 {
    if whole == 0 { 0.0 } else { part as f64 / whole as f64 }
}

fn format_interval(interval: &Interval) -> String {
    format!("{:+.2} [{:+.2},{:+.2}]", interval.change, interval.low, interval.high)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::practical::counts::FrameKinds;
    use crate::practical::{Category, Kind};

    /// A piece of ten frames, of which `unexplained` are unexplained and the rest the main expert's label.
    fn piece(unexplained: usize) -> PracticalCounts {
        let mut counts = PracticalCounts::default();
        for frame in 0..10 {
            let kind = if frame < unexplained { Kind::UnexplainedChord } else { Kind::Exact };
            counts.add_final(FrameKinds { main: kind, any: kind }, false);
        }
        counts
    }

    #[test]
    fn a_piece_pairs_its_change_in_frames_of_each_category() {
        let paired = paired_piece(&piece(1), &piece(3)).unwrap();
        assert_eq!(paired.weighted_changes, vec![2.0, 0.0, 0.0, 0.0, -2.0]);
    }

    #[test]
    fn a_piece_without_frames_before_is_left_out() {
        assert_eq!(paired_piece(&piece(1), &PracticalCounts::default()), None);
    }

    #[test]
    fn identical_pieces_give_a_point_interval_for_the_unexplained_share() {
        let (a, b) = (piece(2), piece(2));
        let intervals = share_intervals(&[&a, &b]).unwrap();
        assert_eq!(intervals[Category::Unexplained as usize], (20.0, 20.0));
    }

    #[test]
    fn a_set_without_frames_has_no_intervals() {
        assert_eq!(share_intervals(&[&PracticalCounts::default()]), None);
    }
}
