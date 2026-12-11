//! The counts over the frames that two experts both label.

use super::layer::coverage::{LayerCoverage, LayerSummary};
use super::practice_explained::{PracticeExplained, PracticeSummary};
use super::shared_reading::SharedReading;
use serde::{Deserialize, Serialize};

/// Counts over the frames that two experts of a piece both label, summed over every pair of experts.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Agreement {
    pub frames: u64,
    /// Where the experts differ, how often both their readings are offered, with each layer offered on its own.
    pub layers: LayerCoverage,
    /// How much of the experts' difference each of several equivalences accounts for.
    pub practice: PracticeExplained,
    /// Where the experts give the same reading, how often a reading offered once settled keeps it.
    pub shared: SharedReading,
}

impl Agreement {
    pub fn merge(&mut self, other: &Agreement) {
        self.frames += other.frames;
        self.layers.merge(&other.layers);
        self.practice.merge(&other.practice);
        self.shared.merge(&other.shared);
    }

    pub fn summary(&self) -> AgreementSummary {
        AgreementSummary {
            layers: Some(self.layers.summary()),
            practice: Some(self.practice.summary()),
            shared: Some(self.shared.clone()),
        }
    }
}

/// The figures of a set over the frames that two experts both label. Older runs lack them, and runs saved before
/// the verdicts replaced the old measures hold figures by those measures as well, which are not read.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgreementSummary {
    /// Where the experts differ, how often both their readings are offered, with each layer offered on its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layers: Option<LayerSummary>,
    /// How much of the experts' difference each of several equivalences accounts for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practice: Option<PracticeSummary>,
    /// Where the experts give the same reading, how often a reading offered once settled keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<SharedReading>,
}
