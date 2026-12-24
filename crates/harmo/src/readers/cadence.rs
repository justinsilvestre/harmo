//! Cadence detection: a reader over the key layer's hypotheses that names the cadences they imply.
//!
//! The detector does not take part in the search. It reads a sequence of key segments, as a hypothesis
//! holds them, and judges each segment that opens by the rules in `rules`, every one of which cites its
//! sources. `reader` applies it to the readings held at each moment and to the reading ranked first at the end.

pub mod arrival;
pub mod borne_out;
pub mod chords;
pub mod detector;
mod half;
pub mod hearing;
pub mod judgment;
mod meter;
pub mod reader;
pub mod repeats;
mod restatement;
mod returns;
pub mod rules;
mod standing;
pub mod trace;

use crate::theory::key::Key;
use serde::Serialize;

/// A cadence type, in the terms of DCML's annotation standard, which follows Caplin's definitions.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize)]
pub enum CadenceKind {
    /// Perfect authentic cadence.
    Pac,
    /// Imperfect authentic cadence.
    Iac,
    /// Half cadence.
    Half,
    /// Deceptive cadence.
    Deceptive,
    /// Evaded cadence, which the detector does not name.
    Evaded,
    /// Plagal cadence, which the detector does not name.
    Plagal,
}

impl CadenceKind {
    pub const ALL: [CadenceKind; 6] = [
        CadenceKind::Pac,
        CadenceKind::Iac,
        CadenceKind::Half,
        CadenceKind::Deceptive,
        CadenceKind::Evaded,
        CadenceKind::Plagal,
    ];

    /// Parses DCML's abbreviation, such as "PAC" or "HC".
    pub fn parse(text: &str) -> Option<CadenceKind> {
        let kind = match text {
            "PAC" => CadenceKind::Pac,
            "IAC" => CadenceKind::Iac,
            "HC" => CadenceKind::Half,
            "DC" => CadenceKind::Deceptive,
            "EC" => CadenceKind::Evaded,
            "PC" => CadenceKind::Plagal,
            _ => return None,
        };
        Some(kind)
    }

    pub fn abbreviation(self) -> &'static str {
        match self {
            CadenceKind::Pac => "PAC",
            CadenceKind::Iac => "IAC",
            CadenceKind::Half => "HC",
            CadenceKind::Deceptive => "DC",
            CadenceKind::Evaded => "EC",
            CadenceKind::Plagal => "PC",
        }
    }
}

/// A detected cadence: the slice on which its final chord arrives, its type and the key it confirms.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct Cadence {
    pub slice: usize,
    pub kind: CadenceKind,
    pub key: Key,
}
