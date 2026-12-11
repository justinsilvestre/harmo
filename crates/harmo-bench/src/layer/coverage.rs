//! How often both analysts' readings are offered where they disagree,
//! with each layer offered on its own (see `layer_offers`).

use harmo::offers::layer::{ChordName, LayerOffers};
use harmo::theory::label::Label;
use harmo::theory::label::matching::is_exact_match;
use serde::{Deserialize, Serialize};

/// The layers, in the order of every array below: key, chord, and the whole label, key and chord together.
pub const LAYERS: [&str; 3] = ["key", "chord", "key and chord"];

/// Counts over the frames of a pair of analysts.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LayerCoverage {
    pub frames: u64,
    /// Frames where the analysts disagree on the layer.
    pub disagreements: [u64; 3],
    /// Those frames where both analysts' readings of the layer are offered.
    pub offered_both: [u64; 3],
    /// Sum over frames of the number of readings offered in the layer.
    pub offered_readings: [u64; 3],
}

/// The rates of one set.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct LayerSummary {
    /// For each of `LAYERS`, the share of disagreeing frames where both readings are offered.
    pub coverage: Vec<f64>,
    /// For each of `LAYERS`, the mean number of readings offered per frame.
    pub mean_offered: Vec<f64>,
}

impl LayerCoverage {
    /// Adds a frame on which the analysts read `first` and `second`.
    pub fn add_frame(&mut self, offers: &LayerOffers, (first, second): (&Label, &Label)) {
        self.frames += 1;
        let has_key = |l: &Label| offers.keys.contains(&l.key);
        let has_chord = |l: &Label| offers.chords.contains(&ChordName::of(l));
        let has_numeral = |l: &Label| offers.numerals.iter().any(|n| is_exact_match(n, l));
        let differs = [
            first.key != second.key,
            ChordName::of(first) != ChordName::of(second),
            !is_exact_match(first, second),
        ];
        let covered = [
            has_key(first) && has_key(second),
            has_chord(first) && has_chord(second),
            has_numeral(first) && has_numeral(second),
        ];
        let counts = [offers.keys.len(), offers.chords.len(), offers.numerals.len()];
        for layer in 0..LAYERS.len() {
            self.disagreements[layer] += differs[layer] as u64;
            self.offered_both[layer] += (differs[layer] && covered[layer]) as u64;
            self.offered_readings[layer] += counts[layer] as u64;
        }
    }

    pub fn merge(&mut self, other: &LayerCoverage) {
        self.frames += other.frames;
        for layer in 0..LAYERS.len() {
            self.disagreements[layer] += other.disagreements[layer];
            self.offered_both[layer] += other.offered_both[layer];
            self.offered_readings[layer] += other.offered_readings[layer];
        }
    }

    pub fn summary(&self) -> LayerSummary {
        let ratio = |a: u64, b: u64| if b == 0 { 0.0 } else { a as f64 / b as f64 };
        LayerSummary {
            coverage: (0..3).map(|l| ratio(self.offered_both[l], self.disagreements[l])).collect(),
            mean_offered: (0..3).map(|l| ratio(self.offered_readings[l], self.frames)).collect(),
        }
    }
}
