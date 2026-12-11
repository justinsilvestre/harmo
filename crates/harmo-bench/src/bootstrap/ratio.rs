//! The values of a figure made of ratios summed over pieces, before and after a change,
//! with a 95% interval for each change from resampling the pieces, paired by id.

use crate::bootstrap::{Interval, RESAMPLES, bootstrap_statistic};
use crate::headline::figures::Ratio;

const SEED: u64 = 7;

/// A figure's values over a set of pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    pub before: Option<Vec<f64>>,
    pub after: Vec<f64>,
    /// The change in each value, with its interval, where there is a previous run.
    pub changes: Option<Vec<Interval>>,
}

/// Returns each ratio's value over the pieces: its parts summed over its wholes summed, times its scale.
pub fn values(pieces: &[Vec<Ratio>]) -> Vec<f64> {
    let Some(first) = pieces.first() else {
        return vec![];
    };
    let sum = |index: usize, of: fn(&Ratio) -> f64| pieces.iter().map(|p| of(&p[index])).sum::<f64>();
    let value =
        |(index, ratio): (usize, &Ratio)| ratio.scale * sum(index, |r| r.part) / sum(index, |r| r.whole);
    first.iter().enumerate().map(value).collect()
}

/// Returns the values before and after over the pieces present in both runs, each piece given as
/// its ratios (after, before), with the 95% interval of each change.
pub fn paired_values(pieces: &[(Vec<Ratio>, Vec<Ratio>)]) -> Option<Values> {
    let first = &pieces.first()?.0;
    let scales: Vec<f64> = first.iter().map(|ratio| ratio.scale).collect();
    let width = scales.len();
    let counts: Vec<Vec<f64>> = pieces.iter().map(|(after, before)| flatten(after, before)).collect();
    let changes = |sums: &[f64]| {
        let value =
            |offset: usize, index: usize| scales[index] * sums[offset + index] / sums[offset + width + index];
        (0..width).map(|index| value(0, index) - value(2 * width, index)).collect()
    };
    let intervals = bootstrap_statistic(&counts, (RESAMPLES, SEED), changes);
    let (after, before): (Vec<Vec<Ratio>>, Vec<Vec<Ratio>>) = pieces.iter().cloned().unzip();
    Some(Values { before: Some(values(&before)), after: values(&after), changes: Some(intervals) })
}

/// Lays out a piece's counts for resampling: the parts after, the wholes after, the parts before, the wholes before.
fn flatten(after: &[Ratio], before: &[Ratio]) -> Vec<f64> {
    let parts = |ratios: &[Ratio]| ratios.iter().map(|r| r.part).collect::<Vec<_>>();
    let wholes = |ratios: &[Ratio]| ratios.iter().map(|r| r.whole).collect::<Vec<_>>();
    [parts(after), wholes(after), parts(before), wholes(before)].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn share(part: f64, whole: f64) -> Ratio {
        Ratio { part, whole, scale: 100.0 }
    }

    #[test]
    fn a_value_sums_the_parts_over_the_wholes() {
        assert_eq!(values(&[vec![share(1.0, 4.0)], vec![share(1.0, 6.0)]]), vec![20.0]);
    }

    #[test]
    fn the_change_is_after_less_before() {
        let pieces = [(vec![share(3.0, 10.0)], vec![share(1.0, 10.0)])];
        assert_eq!(paired_values(&pieces).unwrap().changes.unwrap()[0].change, 20.0);
    }

    #[test]
    fn identical_pieces_give_a_point_interval() {
        let pieces = vec![(vec![share(3.0, 10.0)], vec![share(1.0, 10.0)]); 3];
        let interval = paired_values(&pieces).unwrap().changes.unwrap()[0];
        assert_eq!((interval.low, interval.high), (20.0, 20.0));
    }
}
