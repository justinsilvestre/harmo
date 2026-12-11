//! Paired piece-level bootstrap intervals for the change in a figure from a previous run.

pub mod coverage;
pub mod delay;
pub mod offered;
pub mod practical;
pub mod ratio;
pub mod stability;

pub const RESAMPLES: usize = 1000;
/// The seed of the intervals that share one.
pub const SEED: u64 = 1;

/// A piece present in both runs.
#[derive(Clone, Debug, PartialEq)]
pub struct PairedPiece {
    pub frames: f64,
    /// For each figure, the change in rate times the piece's frames.
    pub weighted_changes: Vec<f64>,
}

/// A change in percentage points with its 95% percentile interval.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub change: f64,
    pub low: f64,
    pub high: f64,
}

/// Resamples `pieces` with replacement and returns, for each column,
/// the frame-weighted change in percentage points with the 2.5th and 97.5th percentiles
/// of the resampled changes.
pub fn bootstrap(pieces: &[PairedPiece], resamples: usize, seed: u64) -> Vec<Interval> {
    let counts: Vec<Vec<f64>> = pieces
        .iter()
        .map(|p| [p.frames].into_iter().chain(p.weighted_changes.iter().copied()).collect())
        .collect();
    let percent_of_frames = |sums: &[f64]| sums[1..].iter().map(|s| 100.0 * s / sums[0]).collect();
    bootstrap_statistic(&counts, (resamples, seed), percent_of_frames)
}

/// Resamples `pieces`, each a vector of counts, with replacement, and returns, for each value of
/// `statistic` taken over the counts summed across the pieces, its value over all pieces
/// with the 2.5th and 97.5th percentiles of its resampled values.
pub fn bootstrap_statistic(
    pieces: &[Vec<f64>],
    (resamples, seed): (usize, u64),
    statistic: impl Fn(&[f64]) -> Vec<f64>,
) -> Vec<Interval> {
    let width = pieces[0].len();
    let mut rng = SplitMix64(seed);
    let mut sums = vec![0.0; width];
    let mut samples: Vec<Vec<f64>> = Vec::new();
    for _ in 0..resamples {
        sums.iter_mut().for_each(|s| *s = 0.0);
        for _ in 0..pieces.len() {
            let piece = &pieces[rng.below(pieces.len())];
            sums.iter_mut().zip(piece).for_each(|(s, c)| *s += c);
        }
        let values = statistic(&sums);
        samples.resize_with(values.len(), || Vec::with_capacity(resamples));
        samples.iter_mut().zip(values).for_each(|(column, v)| column.push(v));
    }
    let mut totals = vec![0.0; width];
    pieces.iter().for_each(|p| totals.iter_mut().zip(p).for_each(|(t, c)| *t += c));
    statistic(&totals)
        .into_iter()
        .zip(samples)
        .map(|(change, column)| percentile_interval(change, column))
        .collect()
}

/// Returns the interval from the resampled values, leaving out those that are undefined (NaN), as a share
/// is in a resample with nothing to divide.
fn percentile_interval(change: f64, mut samples: Vec<f64>) -> Interval {
    samples.retain(|v| !v.is_nan());
    if samples.is_empty() {
        return Interval { change, low: f64::NAN, high: f64::NAN };
    }
    samples.sort_by(f64::total_cmp);
    let index = |q: f64| ((q * samples.len() as f64) as usize).min(samples.len() - 1);
    Interval { change, low: samples[index(0.025)], high: samples[index(0.975).saturating_sub(1)] }
}

/// The SplitMix64 generator (Steele, Lea and Flood 2014), which is enough for resampling.
struct SplitMix64(u64);

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Returns a value in `0..n`, by taking the high bits of a 128-bit product.
    fn below(&mut self, n: usize) -> usize {
        ((self.next() as u128 * n as u128) >> 64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(frames: f64, change: f64) -> PairedPiece {
        PairedPiece { frames, weighted_changes: vec![change * frames] }
    }

    #[test]
    fn the_same_seed_gives_the_same_intervals() {
        let pieces = [piece(10.0, 0.1), piece(30.0, -0.2), piece(5.0, 0.05)];
        assert_eq!(bootstrap(&pieces, 200, 7), bootstrap(&pieces, 200, 7));
    }

    #[test]
    fn identical_changes_give_a_point_interval() {
        let pieces = [piece(10.0, 0.01), piece(30.0, 0.01)];
        let interval = bootstrap(&pieces, 100, 1)[0];
        assert!([interval.change, interval.low, interval.high].iter().all(|v| (v - 1.0).abs() < 1e-9));
    }

    #[test]
    fn the_change_is_weighted_by_frames() {
        let pieces = [piece(30.0, 0.04), piece(10.0, 0.0)];
        assert!((bootstrap(&pieces, 10, 1)[0].change - 3.0).abs() < 1e-9);
    }

    #[test]
    fn the_interval_spans_the_extremes_of_two_pieces() {
        let pieces = [piece(10.0, 0.0), piece(10.0, 0.02)];
        let interval = bootstrap(&pieces, 1000, 1)[0];
        assert_eq!((interval.low, interval.high), (0.0, 2.0));
    }

    #[test]
    fn below_stays_in_range() {
        let mut rng = SplitMix64(3);
        assert!((0..1000).all(|_| rng.below(7) < 7));
    }
}
