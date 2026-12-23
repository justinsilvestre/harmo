//! A set's differences between the readings offered and the experts, as `differences --json` writes them by default.

use super::alternative_kinds::AlternativeTally;
use super::best_offered::BestOfferedTally;
use super::summary::SetDifferences;
use crate::judging_point::JudgingPoint;
use serde::Serialize;

#[derive(Serialize)]
pub struct OfferedSetDifferences<'a> {
    pub name: &'a str,
    pub pieces: usize,
    /// The point at which the readings offered are judged.
    pub judged_at: JudgingPoint,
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
            judged_at: set.judged_at,
            best_offered: set.best_offered.at(set.judged_at),
            alternatives: &set.alternatives,
        }
    }
}
