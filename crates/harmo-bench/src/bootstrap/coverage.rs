//! Bootstrap intervals for the change in how often both experts' readings are offered where they differ.

use crate::bootstrap::{PairedPiece, RESAMPLES, bootstrap};
use crate::layer::coverage::{LAYERS, LayerCoverage};
use crate::report::{RunRecord, SetRecord};
use crate::runner::PieceResult;
use std::collections::HashMap;

const SEED: u64 = 2;

/// Prints, for each set with two experts, the change in how often both experts' readings are offered where they
/// differ, with each layer offered on its own, with a 95% interval from resampling the set's pieces, paired by id,
/// and the mean number offered in each layer in both runs.
pub fn print_layer_coverage_intervals(sets: &[SetRecord], results: &[PieceResult], previous: &RunRecord) {
    let old: HashMap<&str, &LayerCoverage> = previous
        .pieces
        .iter()
        .filter_map(|p| Some((p.id.as_str(), p.coverage.as_ref()?.layers.as_ref()?)))
        .collect();
    let old_sets: HashMap<&str, &SetRecord> = previous.sets.iter().map(|s| (s.name.as_str(), s)).collect();
    let means =
        |s: &SetRecord| s.agreement.as_ref().and_then(|a| a.layers.as_ref()).map(|l| l.mean_offered.clone());
    for set in sets.iter().filter(|s| s.agreement.is_some()) {
        let members: Vec<&PieceResult> =
            results.iter().filter(|r| set.name == "all" || r.sets.contains(&set.name)).collect();
        let (Some(now), Some(before)) = (means(set), old_sets.get(set.name.as_str()).and_then(|s| means(s)))
        else {
            continue;
        };
        let cells: Vec<String> = LAYERS
            .iter()
            .enumerate()
            .filter_map(|(layer, name)| {
                let pieces = paired_layer_pieces(&members, &old, layer);
                if pieces.is_empty() {
                    return None;
                }
                let interval = bootstrap(&pieces, RESAMPLES, SEED).into_iter().next()?;
                Some(format!(
                    "{name} {:+.3} [{:+.3},{:+.3}] at n {:.3} (previous {:.3})",
                    interval.change, interval.low, interval.high, now[layer], before[layer]
                ))
            })
            .collect();
        if !cells.is_empty() {
            println!("by layer, 95% vs previous: {:<22} {}", set.name, cells.join("  "));
        }
    }
}

/// Pairs each piece's coverage of one of `LAYERS` with the previous run's, leaving out pieces missing from either
/// run or where the experts do not differ in the layer.
pub fn paired_layer_pieces(
    members: &[&PieceResult],
    old: &HashMap<&str, &LayerCoverage>,
    layer: usize,
) -> Vec<PairedPiece> {
    let pair = |r: &&PieceResult| {
        let now = &r.agreement.as_ref()?.layers;
        let previous = old.get(r.id.as_str())?;
        let disagreements = now.disagreements[layer];
        (disagreements > 0).then(|| PairedPiece {
            frames: disagreements as f64,
            weighted_changes: vec![now.offered_both[layer] as f64 - previous.offered_both[layer] as f64],
        })
    };
    members.iter().filter_map(pair).collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::metrics::Agreement;

    pub(crate) fn result(id: &str, frames: u64, offered_both: u64) -> PieceResult {
        let layers = LayerCoverage {
            frames,
            disagreements: [frames; 3],
            offered_both: [offered_both; 3],
            ..Default::default()
        };
        let agreement = Agreement { frames, layers, ..Agreement::default() };
        PieceResult {
            id: id.into(),
            sets: vec![],
            slices: 0,
            seconds: 0.0,
            agreement: Some(agreement),
            offer_delays: None,
            revision_window: None,
            stability: Default::default(),
            key_status: Default::default(),
            committed_key: Default::default(),
            calibration: None,
            interpretive_spans: None,
            cadences: None,
            phrases: None,
            closure: None,
            practical: Default::default(),
            offered: Default::default(),
            offered_lists: Default::default(),
            layer_alternatives: Default::default(),
            timing: Default::default(),
        }
    }

    fn coverage(offered_both: u64) -> LayerCoverage {
        LayerCoverage {
            frames: 10,
            disagreements: [10; 3],
            offered_both: [offered_both; 3],
            ..Default::default()
        }
    }

    #[test]
    fn a_piece_pairs_its_change_in_offered_frames_with_its_disagreements() {
        let new = result("a", 10, 7);
        let old_coverage = coverage(4);
        let old = HashMap::from([("a", &old_coverage)]);
        let pieces = paired_layer_pieces(&[&new], &old, 2);
        assert_eq!(pieces, vec![PairedPiece { frames: 10.0, weighted_changes: vec![3.0] }]);
    }

    #[test]
    fn pieces_without_disagreements_are_left_out() {
        let new = result("a", 0, 0);
        let old_coverage = coverage(0);
        let old = HashMap::from([("a", &old_coverage)]);
        assert!(paired_layer_pieces(&[&new], &old, 2).is_empty());
    }

    #[test]
    fn pieces_missing_from_the_previous_run_are_left_out() {
        let new = result("a", 10, 7);
        assert!(paired_layer_pieces(&[&new], &HashMap::new(), 2).is_empty());
    }
}
