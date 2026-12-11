//! Bootstrap intervals for the change in how soon expert readings are first offered:
//! the share offered within a beat and the share not offered, in each layer of `DELAY_LAYERS`.

use crate::bootstrap::{Interval, RESAMPLES, bootstrap_statistic};
use crate::offer::delay::{DELAY_LAYERS, LayerDelays};
use crate::report::{RunRecord, SetRecord};
use crate::runner::PieceResult;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const SEED: u64 = 6;

/// The counts of one piece in one layer behind its offer delay shares.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct PieceDelays {
    pub labels: u64,
    pub within_beat: u64,
    pub within_bar: u64,
    /// The labels whose reading was offered before the search ended.
    pub offered: u64,
}

impl PieceDelays {
    pub fn of(delays: &LayerDelays) -> PieceDelays {
        PieceDelays {
            labels: delays.labels,
            within_beat: delays.within_beat,
            within_bar: delays.within_bar,
            offered: delays.delays.len() as u64,
        }
    }
}

/// Prints, for each set and layer, the change in the share of labels offered within a beat
/// and in the share not offered, with 95% intervals from resampling the set's pieces, paired by id.
/// Pieces missing from either run, or without these counts in the previous run, are left out.
pub fn print_delay_intervals(sets: &[SetRecord], results: &[PieceResult], previous: &RunRecord) {
    let old: HashMap<&str, &[PieceDelays]> =
        previous.pieces.iter().filter_map(|p| Some((p.id.as_str(), p.offer_delays.as_deref()?))).collect();
    if old.is_empty() {
        println!("offer delay, 95% vs previous: the previous run lacks the counts per piece");
        return;
    }
    for set in sets {
        let members: Vec<&PieceResult> =
            results.iter().filter(|r| set.name == "all" || r.sets.contains(&set.name)).collect();
        for (index, layer) in DELAY_LAYERS.iter().enumerate() {
            let pieces: Vec<Vec<f64>> =
                members.iter().filter_map(|r| paired_counts(r, &old, index)).collect();
            if pieces.is_empty() {
                continue;
            }
            let intervals = bootstrap_statistic(&pieces, (RESAMPLES, SEED), changes);
            println!(
                "offer delay, 95% vs previous: {:<22} {:<5} within a beat {}  not offered {}",
                set.name,
                layer.feature(),
                format_interval(&intervals[0]),
                format_interval(&intervals[1])
            );
        }
    }
}

/// The counts of a piece in one layer in both runs: labels, labels offered within a beat
/// and labels offered, now and then before.
fn paired_counts(
    result: &PieceResult,
    old: &HashMap<&str, &[PieceDelays]>,
    layer: usize,
) -> Option<Vec<f64>> {
    let before = old.get(result.id.as_str())?.get(layer)?;
    let now = PieceDelays::of(result.offer_delays.as_ref()?.get(layer)?);
    let counts =
        [now.labels, now.within_beat, now.offered, before.labels, before.within_beat, before.offered];
    Some(counts.into_iter().map(|c| c as f64).collect())
}

/// From summed counts, the change in points in the share offered within a beat and in the share not offered.
fn changes(sums: &[f64]) -> Vec<f64> {
    let share = |part: f64, whole: f64| if whole == 0.0 { 0.0 } else { 100.0 * part / whole };
    let within_beat = share(sums[1], sums[0]) - share(sums[4], sums[3]);
    let not_offered = share(sums[0] - sums[2], sums[0]) - share(sums[3] - sums[5], sums[3]);
    vec![within_beat, not_offered]
}

fn format_interval(interval: &Interval) -> String {
    format!("{:+.3} [{:+.3},{:+.3}]", interval.change, interval.low, interval.high)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn delays(labels: u64, within_beat: u64, offered: u64) -> PieceDelays {
        PieceDelays { labels, within_beat, within_bar: within_beat, offered }
    }

    fn result_with(delays: [PieceDelays; 3]) -> PieceResult {
        let mut result = crate::bootstrap::coverage::tests::result("a", 0, 0);
        let layer = |d: PieceDelays| LayerDelays {
            labels: d.labels,
            within_beat: d.within_beat,
            within_bar: d.within_bar,
            within_two_bars: d.offered,
            delays: vec![0.0; d.offered as usize],
        };
        result.offer_delays = Some(delays.map(layer));
        result
    }

    #[test]
    fn the_within_beat_change_is_in_points_of_the_share() {
        assert!((changes(&[10.0, 6.0, 10.0, 10.0, 5.0, 10.0])[0] - 10.0).abs() < 1e-9);
    }

    #[test]
    fn the_not_offered_change_counts_the_labels_not_offered() {
        assert!((changes(&[10.0, 0.0, 7.0, 10.0, 0.0, 9.0])[1] - 20.0).abs() < 1e-9);
    }

    #[test]
    fn a_piece_pairs_its_counts_with_the_previous_runs_in_the_same_layer() {
        let result = result_with([delays(4, 1, 2), delays(4, 3, 4), delays(4, 2, 3)]);
        let before = [delays(4, 0, 0), delays(4, 2, 3), delays(4, 0, 0)];
        let old = HashMap::from([("a", &before[..])]);
        assert_eq!(paired_counts(&result, &old, 1), Some(vec![4.0, 3.0, 4.0, 4.0, 2.0, 3.0]));
    }

    #[test]
    fn a_piece_missing_from_the_previous_run_is_left_out() {
        let result = result_with([delays(4, 1, 2); 3]);
        assert_eq!(paired_counts(&result, &HashMap::new(), 0), None);
    }

    #[test]
    fn a_piece_without_delays_now_is_left_out() {
        let result = crate::bootstrap::coverage::tests::result("a", 0, 0);
        let before = [delays(4, 0, 0); 3];
        let old = HashMap::from([("a", &before[..])]);
        assert_eq!(paired_counts(&result, &old, 0), None);
    }

    #[test]
    fn piece_delays_count_the_labels_offered() {
        let layer = LayerDelays { labels: 5, delays: vec![0.5, 2.0], ..LayerDelays::default() };
        assert_eq!(PieceDelays::of(&layer).offered, 2);
    }
}
