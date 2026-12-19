//! Ranks the cadence readings of one arrival: those the same key reading may be heard to make, and those
//! that the other hypotheses held imply.

use crate::readers::Finding;
use crate::readers::cadence::Cadence;
use serde::Serialize;

/// A cadence's type and key, without its place.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct CadenceReading {
    /// PAC, IAC, HC or DC.
    pub kind: &'static str,
    pub key: String,
}

impl CadenceReading {
    pub fn of(cadence: &Cadence) -> CadenceReading {
        CadenceReading { kind: cadence.kind.abbreviation(), key: cadence.key.name() }
    }
}

/// A cadence reading of an arrival, or no cadence.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Ranked {
    pub cadence: Option<CadenceReading>,
    /// Where the reading's cadence arrives, when that is not where the held cadence arrives.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub time: Option<f64>,
    /// True when the key reading that holds the cadence may itself be heard to make this one instead,
    /// which its rules rank below the held cadence.
    pub within_reading: bool,
    /// The rules that decided the reading, or for no cadence the rule that rejected one, with what it found.
    pub trace: Vec<Finding>,
}

impl Ranked {
    /// A reading that another hypothesis of the beam implies for the same arrival.
    pub fn implied(cadence: Option<CadenceReading>, trace: Vec<Finding>) -> Ranked {
        Ranked { cadence, time: None, within_reading: false, trace }
    }
}

/// Returns the readings that hypotheses imply other than the held one, each once, as the first hypothesis implying
/// it gives it, in the order of the hypotheses.
pub fn rank_alternatives(implied: &[Ranked], held: Option<CadenceReading>) -> Vec<Ranked> {
    let mut ranked: Vec<Ranked> = Vec::new();
    for reading in implied.iter().filter(|r| r.cadence != held) {
        if !ranked.iter().any(|r| r.cadence == reading.cadence) {
            ranked.push(reading.clone());
        }
    }
    ranked
}
