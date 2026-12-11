//! Where two experts give the same reading, how often a reading offered once settled is right or written
//! differently: whether the readings offered keep what the experts share.

use super::practical::Category;
use super::practical::tally::OfferedVerdict;
use harmo::offers::layer::ChordName;
use harmo::theory::label::Label;
use harmo::theory::label::matching::is_exact_match;
use serde::{Deserialize, Serialize};

/// The layers, in the order of every array below: the whole reading, the key alone and the chord alone.
pub const SHARED_LAYERS: [&str; 3] = ["whole", "key", "chord"];

/// Counts over the frames of each pair of experts that the main expert also labels.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SharedReading {
    /// Frames where the two experts write the layer the same.
    pub agreed: [u64; 3],
    /// Those frames where a reading offered is right or written differently in the layer.
    pub kept: [u64; 3],
}

impl SharedReading {
    /// Adds a frame on which the experts read `first` and `second` and the readings offered have `verdicts`.
    /// The layers compared are those of `LayerCoverage`, so that where the experts differ in a layer and where
    /// they agree in it divide the frames between them.
    pub fn add_frame(&mut self, verdicts: &[OfferedVerdict], (first, second): (&Label, &Label)) {
        let agrees = [
            is_exact_match(first, second),
            first.key == second.key,
            ChordName::of(first) == ChordName::of(second),
        ];
        let is_kept = |category: Category| category <= Category::Rewritten;
        let kept = [
            verdicts.iter().any(|v| is_kept(v.kind.category())),
            verdicts.iter().any(|v| is_kept(v.key)),
            verdicts.iter().any(|v| is_kept(v.chord)),
        ];
        for layer in 0..SHARED_LAYERS.len() {
            self.agreed[layer] += agrees[layer] as u64;
            self.kept[layer] += (agrees[layer] && kept[layer]) as u64;
        }
    }

    pub fn merge(&mut self, other: &SharedReading) {
        for layer in 0..SHARED_LAYERS.len() {
            self.agreed[layer] += other.agreed[layer];
            self.kept[layer] += other.kept[layer];
        }
    }
}
