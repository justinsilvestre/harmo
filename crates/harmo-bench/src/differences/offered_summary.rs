//! A set's differences between the readings offered and the experts, as `differences --json` writes them by default.

use super::alternative_kinds::AlternativeTally;
use super::best_offered::BestOfferedTally;
use super::summary::SetDifferences;
use serde::Serialize;

#[derive(Serialize)]
pub struct OfferedSetDifferences<'a> {
    pub name: &'a str,
    pub pieces: usize,
    /// The best of the readings offered at each frame, and the error kinds where none is acceptable.
    pub best_offered: &'a BestOfferedTally,
    /// The alternatives offered, by how each differs from the first reading.
    pub alternatives: &'a AlternativeTally,
}

impl<'a> OfferedSetDifferences<'a> {
    pub fn of(set: &'a SetDifferences) -> OfferedSetDifferences<'a> {
        OfferedSetDifferences {
            name: &set.name,
            pieces: set.pieces,
            best_offered: &set.best_offered,
            alternatives: &set.alternatives,
        }
    }
}
