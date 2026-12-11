//! The phrase endings of the divisions held after each slice, each with the moments at which it is held.

use crate::heard::Heard;
use crate::output::cadences::held::extend_runs;
use crate::output::phrases::PlaceOutput;
use crate::readers::cadence::Cadence;
use crate::readers::phrase::Evidence;
use crate::readers::phrase::held::ending_slices_held;
use serde::Serialize;
use std::collections::BTreeMap;

/// A phrase ending that the division held after some slice has.
#[derive(Serialize)]
pub struct HeldEndingOutput {
    #[serde(flatten)]
    pub place: PlaceOutput,
    /// The runs of moments at which the division held has the ending,
    /// each given by the indices of its first and last slice.
    pub moments: Vec<(usize, usize)>,
}

/// Lists every phrase ending of the divisions held after each slice, in time order, given the cadences
/// of the reading held after each slice.
pub fn held_endings<'a>(
    moments: impl Iterator<Item = Heard<'a>>,
    cadences_held: &[Vec<Cadence>],
    place: impl Fn(usize) -> PlaceOutput,
) -> Vec<HeldEndingOutput> {
    let held_by_slice = ending_slices_held(moments, cadences_held, Evidence::ALL);
    runs_by_ending(&held_by_slice)
        .into_iter()
        .map(|(slice, moments)| HeldEndingOutput { place: place(slice), moments })
        .collect()
}

/// Returns, for each ending's slice, the runs of moments at which it is held.
fn runs_by_ending(held_by_slice: &[Vec<usize>]) -> BTreeMap<usize, Vec<(usize, usize)>> {
    let mut runs: BTreeMap<usize, Vec<(usize, usize)>> = BTreeMap::new();
    for (at, endings) in held_by_slice.iter().enumerate() {
        for &ending in endings {
            extend_runs(runs.entry(ending).or_default(), at);
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ending_dropped_and_held_again_has_two_runs() {
        let runs = runs_by_ending(&[vec![], vec![4], vec![], vec![4]]);
        assert_eq!(runs[&4], vec![(1, 1), (3, 3)]);
    }

    #[test]
    fn endings_are_listed_in_time_order() {
        let runs = runs_by_ending(&[vec![7], vec![2, 7]]);
        assert_eq!(runs.keys().copied().collect::<Vec<_>>(), vec![2, 7]);
    }
}
