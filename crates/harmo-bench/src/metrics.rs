//! The counts over the frames that two experts both label.

use super::practice_explained::{PracticeExplained, PracticeSummary};
use serde::{Deserialize, Serialize};

/// Counts over the frames that two experts of a piece both label, summed over every pair of experts.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Agreement {
    pub frames: u64,
    /// How much of the experts' difference each of several equivalences accounts for.
    pub practice: PracticeExplained,
}

impl Agreement {
    pub fn merge(&mut self, other: &Agreement) {
        self.frames += other.frames;
        self.practice.merge(&other.practice);
    }

    pub fn summary(&self) -> AgreementSummary {
        AgreementSummary { practice: Some(self.practice.summary()) }
    }
}

/// The figures of a set over the frames that two experts both label. Older runs lack them, and runs saved before
/// the verdicts replaced the old measures hold figures by those measures as well, which are not read.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AgreementSummary {
    /// How much of the experts' difference each of several equivalences accounts for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub practice: Option<PracticeSummary>,
}
