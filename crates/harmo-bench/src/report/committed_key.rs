//! Prints the committed key at the time beside the key at the time of the best hypothesis,
//! with 95% intervals for the differences, resampling each set's pieces (see `committed_key`).

use crate::bootstrap::{Interval, RESAMPLES, SEED, bootstrap_statistic};
use crate::committed_key_counts::{CommittedKeyCounts, KeyAtTime};
use crate::report::SetRecord;
use crate::runner::PieceResult;
use harmo::offers::committed_key::KEY_BELIEFS;

/// Prints, for each set, the present key at the time and the committed key under each belief.
pub fn print_committed_keys(sets: &[SetRecord], results: &[PieceResult]) {
    println!(
        "\n{:<28} {:<10} {:>9} {:>10} {:>9} {:>7} {:>7}  differences from the present, 95%: key right, key \
         acceptable, changes per bar, undone per bar",
        "committed key at the time", "belief", "key right", "acceptable", "changes", "undone", "share"
    );
    for set in sets {
        let members: Vec<&CommittedKeyCounts> = results
            .iter()
            .filter(|r| set.name == "all" || r.sets.contains(&set.name))
            .map(|r| &r.committed_key)
            .collect();
        if members.is_empty() {
            continue;
        }
        print_set(&set.name, &members);
    }
}

fn print_set(name: &str, members: &[&CommittedKeyCounts]) {
    let mut total = CommittedKeyCounts::default();
    members.iter().for_each(|m| total.merge(m));
    println!("{name:<28} {:<10} {}", "present", cells(&total.present, total.bars));
    for (index, belief) in KEY_BELIEFS.iter().enumerate() {
        let pieces: Vec<Vec<f64>> = members.iter().map(|m| paired(m, index)).collect();
        let intervals = bootstrap_statistic(&pieces, (RESAMPLES, SEED), differences);
        let committed = cells(&total.committed[index], total.bars);
        println!("{:<28} {:<10} {committed}  {}", "", belief.name(), describe(&intervals));
    }
}

/// The key right and the key acceptable (right, written differently or defensible) in percent, then changes and undone changes per bar and the share undone.
fn cells(counts: &KeyAtTime, bars: u64) -> String {
    let percent = |part: u64| 100.0 * rate(part as f64, counts.frames as f64);
    let per_bar = |part: u64| rate(part as f64, bars as f64);
    format!(
        "{:>9.1} {:>10.1} {:>9.3} {:>7.3} {:>7.1}",
        percent(counts.right),
        percent(counts.acceptable),
        per_bar(counts.changes),
        per_bar(counts.undone),
        100.0 * rate(counts.undone as f64, counts.changes as f64)
    )
}

/// The bars of a piece, then the present counts and those of the committed key under belief `index`.
fn paired(counts: &CommittedKeyCounts, index: usize) -> Vec<f64> {
    let present = counts.present.values();
    let committed = counts.committed[index].values();
    std::iter::once(counts.bars as f64).chain(present).chain(committed).collect()
}

/// From summed counts, the committed key less the present one: the key right and the key acceptable in points,
/// changes and undone changes per bar.
fn differences(sums: &[f64]) -> Vec<f64> {
    let (bars, present, committed) = (sums[0], &sums[1..6], &sums[6..11]);
    let percent = |counts: &[f64], at: usize| 100.0 * rate(counts[at], counts[0]);
    let per_bar = |counts: &[f64], at: usize| rate(counts[at], bars);
    vec![
        percent(committed, 1) - percent(present, 1),
        percent(committed, 2) - percent(present, 2),
        per_bar(committed, 3) - per_bar(present, 3),
        per_bar(committed, 4) - per_bar(present, 4),
    ]
}

fn rate(part: f64, whole: f64) -> f64 {
    if whole == 0.0 { 0.0 } else { part / whole }
}

fn describe(intervals: &[Interval]) -> String {
    let format = |i: &Interval, digits: usize| {
        format!("{:+.digits$} [{:+.digits$},{:+.digits$}]", i.change, i.low, i.high)
    };
    [format(&intervals[0], 2), format(&intervals[1], 2), format(&intervals[2], 3), format(&intervals[3], 3)]
        .join("  ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sums for 10 bars and 10 frames in each source.
    fn sums(present: [f64; 4], committed: [f64; 4]) -> Vec<f64> {
        let source = |c: [f64; 4]| [10.0, c[0], c[1], c[2], c[3]];
        std::iter::once(10.0).chain(source(present)).chain(source(committed)).collect()
    }

    #[test]
    fn the_key_difference_is_in_points() {
        assert!((differences(&sums([5.0, 0.0, 0.0, 0.0], [6.0, 0.0, 0.0, 0.0]))[0] - 10.0).abs() < 1e-9);
    }

    #[test]
    fn the_change_difference_is_per_bar() {
        assert!((differences(&sums([0.0, 0.0, 3.0, 0.0], [0.0, 0.0, 1.0, 0.0]))[2] + 0.2).abs() < 1e-9);
    }

    #[test]
    fn the_cells_give_the_share_of_changes_undone() {
        let counts = KeyAtTime { frames: 4, right: 2, acceptable: 3, changes: 4, undone: 2 };
        assert_eq!(cells(&counts, 8), "     50.0       75.0     0.500   0.250    50.0");
    }
}
