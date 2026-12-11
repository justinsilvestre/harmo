//! How often readings held a given score gap below the best turn out to be an analyst's.
//!
//! For every frame that the main analyst labels, the distinct readings of its slice
//! held in the beam a short time later (see `EvalConfig::offer_lag`) are taken out to `REACH`:
//! whole readings, each with the gap between the best score of the beam and the best score
//! of a hypothesis holding it, and keys and chords, each with its shortfall (see `layer_offers`).
//! The readings are counted by band of gap, with those that match any analyst of the piece
//! at the frame, so that on a piece with two analyses the second analyst's reading counts too.
//! No count limits the readings, and no rule or offer uses these figures.

use super::layer::frames::held_readings;
use super::offer::layer::{LayerReading, OFFER_LAYERS, OfferLayer};
use super::runner::{BenchPiece, EvalConfig, slice_values_by_frame};
use harmo::engine::search::Analysis;
use harmo::offers::layer::by_shortfall;
use harmo::offers::offered::holders::lagged_beam;
use harmo::theory::label::Label;
use serde::{Deserialize, Serialize};

/// The largest gap counted.
pub const REACH: f32 = 8.0;

/// The upper end of each band of gap. The first band holds the gap 0 alone,
/// and each later one the gaps above the previous end up to its own.
/// The bands are a quarter wide up to a gap of 2 and half a point wide up to 3,
/// where the offer margins are chosen.
pub const GAP_BANDS: [f32; 14] = [0.0, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0, 6.0, 8.0];

/// The lists of readings measured, in the order of `Calibration::lists`.
pub const CALIBRATION_LISTS: [OfferLayer; 3] = OFFER_LAYERS;

const EPSILON: f32 = 1e-4;

/// Counts for one list of readings.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct ListCalibration {
    /// The readings held in each band of gap.
    pub readings: [u64; GAP_BANDS.len()],
    /// Those that match the main analyst.
    pub matching: [u64; GAP_BANDS.len()],
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Calibration {
    pub frames: u64,
    pub lists: [ListCalibration; CALIBRATION_LISTS.len()],
}

/// The distinct readings of one slice held in a beam, each with its gap from the best,
/// for each of `CALIBRATION_LISTS`.
pub type GappedReadings = [Vec<(LayerReading, f32)>; CALIBRATION_LISTS.len()];

impl Calibration {
    /// Adds a frame on which the analysts read `truths`.
    pub fn add_frame(&mut self, held: &GappedReadings, truths: &[Label]) {
        self.frames += 1;
        for (list, readings) in self.lists.iter_mut().zip(held) {
            let matches = |reading: &LayerReading| truths.iter().any(|truth| reading.matches(truth));
            readings.iter().for_each(|(reading, gap)| list.add(*gap, matches(reading)));
        }
    }

    pub fn merge(&mut self, other: &Calibration) {
        self.frames += other.frames;
        for (mine, theirs) in self.lists.iter_mut().zip(&other.lists) {
            (0..GAP_BANDS.len()).for_each(|b| mine.readings[b] += theirs.readings[b]);
            (0..GAP_BANDS.len()).for_each(|b| mine.matching[b] += theirs.matching[b]);
        }
    }
}

impl ListCalibration {
    fn add(&mut self, gap: f32, matches: bool) {
        if let Some(band) = band_of(gap) {
            self.readings[band] += 1;
            self.matching[band] += matches as u64;
        }
    }
}

/// Returns the band of gap that holds `gap`, or `None` beyond the last.
pub fn band_of(gap: f32) -> Option<usize> {
    GAP_BANDS.iter().position(|&end| gap <= end + EPSILON)
}

/// Counts the readings held at every frame of the piece that the main analyst labels.
pub fn calibration(analysis: &Analysis, piece: &BenchPiece, config: &EvalConfig) -> Calibration {
    let slices = &piece.slices;
    let at_slice = |at: usize| gapped_readings(analysis, piece, at, config);
    let per_slice: Vec<GappedReadings> = (0..slices.len()).map(at_slice).collect();
    let labels = &piece.analyses[0].1;
    let frames = slice_values_by_frame(slices, labels.len(), &per_slice);
    let mut calibration = Calibration::default();
    for (frame, held) in frames.iter().enumerate().filter(|(frame, _)| labels[*frame].is_some()) {
        let truths: Vec<Label> = piece.analyses.iter().filter_map(|(_, labels)| labels[frame]).collect();
        calibration.add_frame(held, &truths);
    }
    calibration
}

/// Returns the readings of slice `at` held within `REACH` in the beam a short time later.
fn gapped_readings(
    analysis: &Analysis,
    piece: &BenchPiece,
    at: usize,
    config: &EvalConfig,
) -> GappedReadings {
    let Some(beam) = lagged_beam(analysis, &piece.slices, at, config.offers.offer_lag) else {
        return Default::default();
    };
    let score = |hypothesis| analysis.layers.score(hypothesis);
    let best = beam.first().map_or(0.0, score);
    let close = beam.iter().take_while(|&n| best - score(n) <= REACH);
    let held = held_readings(analysis, close, at, score);
    CALIBRATION_LISTS.map(|list| within_reach(held.iter().map(|(v, l)| (*v, list.reading_of(l))), best))
}

/// Returns the distinct values of `held` within `REACH` of `best`, each with its gap, smallest first.
fn within_reach<T: PartialEq>(held: impl Iterator<Item = (f32, T)>, best: f32) -> Vec<(T, f32)> {
    by_shortfall(held, best, REACH, usize::MAX)
}
