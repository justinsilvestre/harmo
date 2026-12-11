//! Bootstrap intervals for the stability check: the change in settled key changes per bar
//! and in the share of frames whose key is open.

use crate::bootstrap::{Interval, RESAMPLES, SEED, bootstrap_statistic};
use crate::report::{RunRecord, SetRecord};
use crate::runner::PieceResult;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// The counts of one piece behind its settled key changes per bar and its share of open frames.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PieceStability {
    pub bars: u64,
    /// The settled changes of the key held at the moment (see `Stability::settled_key`).
    pub settled_key: u64,
    /// The main analyst's key changes.
    pub expert_key: u64,
    /// The frames with a key status that the main analyst labels.
    pub frames: u64,
    /// Those frames open at the interpretive margin.
    pub open: u64,
}

impl PieceStability {
    pub fn of(result: &PieceResult) -> PieceStability {
        PieceStability {
            bars: result.stability.bars,
            settled_key: result.stability.settled_key,
            expert_key: result.stability.expert.key,
            frames: result.key_status.frames,
            open: result.key_status.open_right.frames,
        }
    }
}

/// Prints, for each set, the change in settled key changes per bar, in their distance from the
/// analysts' rate, and in the share of frames open at the interpretive margin, with 95% intervals from resampling the set's pieces, paired by id.
/// Pieces missing from either run, or without these counts in the previous run, are left out.
pub fn print_stability_intervals(sets: &[SetRecord], results: &[PieceResult], previous: &RunRecord) {
    let old: HashMap<&str, PieceStability> =
        previous.pieces.iter().filter_map(|p| Some((p.id.as_str(), p.stability?))).collect();
    if old.is_empty() {
        println!("stability, 95% vs previous: the previous run lacks the counts per piece");
        return;
    }
    for set in sets {
        let members = results.iter().filter(|r| set.name == "all" || r.sets.contains(&set.name));
        let pieces: Vec<Vec<f64>> = members.filter_map(|r| paired_counts(r, &old)).collect();
        if pieces.is_empty() {
            continue;
        }
        let intervals = bootstrap_statistic(&pieces, (RESAMPLES, SEED), changes);
        let analysts = rate(pieces.iter().map(|p| p[3]).sum(), pieces.iter().map(|p| p[0]).sum());
        println!("stability, 95% vs previous: {:<22} {}", set.name, describe(&intervals, analysts));
    }
}

/// The counts of a piece in both runs: bars, settled key changes now and before, the analyst's
/// key changes, and key-status frames and open frames now and before.
fn paired_counts(result: &PieceResult, old: &HashMap<&str, PieceStability>) -> Option<Vec<f64>> {
    let before = old.get(result.id.as_str())?;
    let now = PieceStability::of(result);
    let counts = [now.bars, now.settled_key, before.settled_key, now.expert_key, now.frames, now.open];
    Some(counts.into_iter().chain([before.frames, before.open]).map(|c| c as f64).collect())
}

/// From summed counts, the change in settled key changes per bar, in their distance from the
/// analysts' rate, and in the share open (points).
fn changes(sums: &[f64]) -> Vec<f64> {
    let per_bar = |count: f64| rate(count, sums[0]);
    let (now, before, analysts) = (per_bar(sums[1]), per_bar(sums[2]), per_bar(sums[3]));
    let open = 100.0 * (rate(sums[5], sums[4]) - rate(sums[7], sums[6]));
    vec![now - before, (now - analysts).abs() - (before - analysts).abs(), open]
}

fn rate(part: f64, whole: f64) -> f64 {
    if whole == 0.0 { 0.0 } else { part / whole }
}

fn describe(intervals: &[Interval], analysts: f64) -> String {
    let format = |i: &Interval, digits: usize| {
        format!("{:+.digits$} [{:+.digits$},{:+.digits$}]", i.change, i.low, i.high)
    };
    format!(
        "settled key changes per bar {} (analysts {analysts:.4}; away from them {})  open {}",
        format(&intervals[0], 4),
        format(&intervals[1], 4),
        format(&intervals[2], 3)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sums with 10 bars and 10 frames with a key status in both runs.
    fn sums(settled: [f64; 2], analysts: f64, open: [f64; 2]) -> Vec<f64> {
        vec![10.0, settled[0], settled[1], analysts, 10.0, open[0], 10.0, open[1]]
    }

    #[test]
    fn the_settled_change_is_per_bar() {
        assert!((changes(&sums([3.0, 1.0], 0.0, [0.0; 2]))[0] - 0.2).abs() < 1e-9);
    }

    #[test]
    fn moving_toward_the_analysts_rate_shortens_the_distance() {
        assert!((changes(&sums([2.0, 1.0], 4.0, [0.0; 2]))[1] + 0.1).abs() < 1e-9);
    }

    #[test]
    fn overshooting_the_analysts_rate_counts_the_distance_beyond_it() {
        assert!(changes(&sums([5.0, 3.0], 4.0, [0.0; 2]))[1].abs() < 1e-9);
    }

    #[test]
    fn the_open_change_is_in_points_of_the_share() {
        assert!((changes(&sums([0.0; 2], 0.0, [3.0, 2.0]))[2] - 10.0).abs() < 1e-9);
    }

    #[test]
    fn a_piece_missing_from_the_previous_run_is_left_out() {
        let result = crate::bootstrap::coverage::tests::result("a", 0, 0);
        assert_eq!(paired_counts(&result, &HashMap::new()), None);
    }

    #[test]
    fn a_piece_pairs_its_settled_changes_with_the_previous_runs() {
        let mut result = crate::bootstrap::coverage::tests::result("a", 0, 0);
        result.stability.settled_key = 3;
        let before = PieceStability { settled_key: 1, ..PieceStability::default() };
        let old = HashMap::from([("a", before)]);
        assert_eq!(paired_counts(&result, &old).map(|c| (c[1], c[2])), Some((3.0, 1.0)));
    }
}
