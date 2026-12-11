//! Bootstrap intervals for the change in the practical verdicts of the readings offered from a previous run:
//! the best of them at each frame, the alternatives after the first, and how many readings are offered.

use crate::bootstrap::practical::SEED;
use crate::bootstrap::{Interval, RESAMPLES, bootstrap_statistic};
use crate::practical::CATEGORIES;
use crate::practical::counts::{PracticalCounts, by_category};
use crate::report::{RunRecord, SetRecord};
use crate::runner::PieceResult;
use std::collections::HashMap;

/// A piece's counts in this run and in the previous one.
type PairedCounts<'a> = (&'a PracticalCounts, &'a PracticalCounts);

/// Prints, for each set, the change from `previous` with a 95% interval from resampling the set's pieces,
/// paired by id: in each category's share of the best offered reading, in points; in alternatives
/// per labelled frame, in all and by category; in each category's share of the alternatives, in points;
/// and in readings offered per labelled frame. Pieces without labelled frames in either run are left out.
pub fn print_offered_intervals(sets: &[SetRecord], results: &[PieceResult], previous: &RunRecord) {
    let old: HashMap<&str, &PracticalCounts> =
        previous.pieces.iter().filter_map(|p| Some((p.id.as_str(), p.practical.as_ref()?))).collect();
    for set in sets {
        let members = results.iter().filter(|r| set.name == "all" || r.sets.contains(&set.name));
        let pairs: Vec<PairedCounts> = members
            .filter_map(|r| Some((&r.practical, *old.get(r.id.as_str())?)))
            .filter(|(now, before)| now.frames > 0 && before.frames > 0)
            .collect();
        if !pairs.is_empty() {
            print_set(&set.name, &pairs);
        }
    }
}

fn print_set(name: &str, pairs: &[PairedCounts]) {
    let best = per_frame_changes(pairs, |c| by_category(&c.offered_best).to_vec(), 100.0);
    println!("offered verdict, 95% vs previous: {name:<22} {}", category_cells(&best, 2));
    let alternatives = per_frame_changes(pairs, alternative_counts, 1.0);
    let (total, by_kind) = (format_interval(&alternatives[0], 3), category_cells(&alternatives[1..], 3));
    println!("alternatives per frame, 95% vs previous: {name:<22} all {total}   {by_kind}");
    let shares = category_cells(&alternative_share_changes(pairs), 2);
    println!("alternatives' share, 95% vs previous: {name:<22} {shares}");
    let readings = per_frame_changes(pairs, |c| vec![c.offered_readings], 1.0);
    println!("readings offered per frame, 95% vs previous: {name:<22} {}", format_interval(&readings[0], 3));
}

/// The alternatives of a piece: their total, then the number in each category.
pub fn alternative_counts(counts: &PracticalCounts) -> Vec<u64> {
    let by_kind = by_category(&counts.alternatives);
    [by_kind.iter().sum()].into_iter().chain(by_kind).collect()
}

/// Returns, for each of the counts that `counts` gives, the change in that count per labelled frame,
/// times `scale`. Each piece weighs by its frames in this run, as the other practical intervals do.
pub fn per_frame_changes(
    pairs: &[PairedCounts],
    counts: impl Fn(&PracticalCounts) -> Vec<u64>,
    scale: f64,
) -> Vec<Interval> {
    let row = |&(now, before): &PairedCounts| {
        let frames = now.frames as f64;
        let rate = |old: u64| frames * old as f64 / before.frames as f64;
        let changes = counts(now).into_iter().zip(counts(before)).map(|(new, old)| new as f64 - rate(old));
        [frames].into_iter().chain(changes).collect()
    };
    let rows: Vec<Vec<f64>> = pairs.iter().map(row).collect();
    bootstrap_statistic(&rows, (RESAMPLES, SEED), |sums| {
        sums[1..].iter().map(|s| scale * s / sums[0]).collect()
    })
}

/// Returns the change in each category's share of the alternatives, in points.
/// Each share is a ratio of sums over the resampled pieces, taken in each run and then subtracted.
pub fn alternative_share_changes(pairs: &[PairedCounts]) -> Vec<Interval> {
    let width = 1 + CATEGORIES.len();
    let to_f64 = |c: &PracticalCounts| alternative_counts(c).into_iter().map(|n| n as f64);
    let rows: Vec<Vec<f64>> =
        pairs.iter().map(|&(now, before)| to_f64(now).chain(to_f64(before)).collect()).collect();
    let share = |sums: &[f64], i: usize| 100.0 * sums[1 + i] / sums[0];
    let change =
        |sums: &[f64]| (0..CATEGORIES.len()).map(|i| share(sums, i) - share(&sums[width..], i)).collect();
    bootstrap_statistic(&rows, (RESAMPLES, SEED), change)
}

fn category_cells(intervals: &[Interval], decimals: usize) -> String {
    let cell = |(category, interval): (&crate::practical::Category, &Interval)| {
        format!("{} {}", category.name(), format_interval(interval, decimals))
    };
    CATEGORIES.iter().zip(intervals).map(cell).collect::<Vec<_>>().join("   ")
}

fn format_interval(interval: &Interval, decimals: usize) -> String {
    let Interval { change, low, high } = interval;
    format!("{change:+.decimals$} [{low:+.decimals$},{high:+.decimals$}]")
}
