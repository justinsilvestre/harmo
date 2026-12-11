//! Quantiles of a list of values, as reported for figures measured once per piece.

use serde::{Deserialize, Serialize};

/// The share of values below each reported quantile, in the order of `Quantiles::values`.
pub const QUANTILE_SHARES: [f64; 5] = [0.1, 0.25, 0.5, 0.75, 0.9];

/// The quantiles of some values, with how many there are and the largest.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Quantiles {
    pub count: usize,
    /// The value at each of `QUANTILE_SHARES`, interpolated between the nearest two values.
    pub values: Vec<f64>,
    pub max: f64,
}

/// Returns the quantiles of `values`, or `None` if there are none.
pub fn quantiles(values: &[f64]) -> Option<Quantiles> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let max = *sorted.last()?;
    let values = QUANTILE_SHARES.iter().map(|&share| interpolate(&sorted, share)).collect();
    Some(Quantiles { count: sorted.len(), values, max })
}

/// Returns the value a share `share` of the way through `sorted`, which is not empty.
fn interpolate(sorted: &[f64], share: f64) -> f64 {
    let position = share * (sorted.len() - 1) as f64;
    let (below, above) = (position.floor() as usize, position.ceil() as usize);
    let weight = position - below as f64;
    sorted[below] + weight * (sorted[above] - sorted[below])
}
