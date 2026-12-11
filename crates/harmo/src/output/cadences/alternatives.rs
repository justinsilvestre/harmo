//! Ranks the cadence readings of one arrival: those the same key reading may be heard to make, and those
//! that the other hypotheses of a beam imply.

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

/// A cadence reading of an arrival, or no cadence, with the score gap of the best hypothesis implying it.
#[derive(Serialize, Clone, PartialEq, Debug)]
pub struct Ranked {
    pub cadence: Option<CadenceReading>,
    pub score_gap: f32,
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
    pub fn implied(cadence: Option<CadenceReading>, score_gap: f32, trace: Vec<Finding>) -> Ranked {
        Ranked { cadence, score_gap, time: None, within_reading: false, trace }
    }
}

/// The ranking of one arrival's cadence readings against the reading the reading ranked first at the end holds.
#[derive(PartialEq, Debug)]
pub struct Ranking {
    /// The score gap of the held reading, when some hypothesis implies it.
    pub own_gap: Option<f32>,
    /// The other readings, smallest gap first.
    pub alternatives: Vec<Ranked>,
}

/// Ranks the readings that hypotheses imply, each given with its hypothesis's score gap, as offered
/// readings are ranked: each reading once, at its smallest gap, smallest first, and at most `count`
/// readings counting the held one.
pub fn rank_alternatives(implied: &[Ranked], held: Option<CadenceReading>, count: usize) -> Ranking {
    let mut ranked: Vec<Ranked> = Vec::new();
    let mut by_gap = implied.to_vec();
    by_gap.sort_by(|a, b| a.score_gap.total_cmp(&b.score_gap));
    for reading in by_gap {
        if !ranked.iter().any(|r| r.cadence == reading.cadence) {
            ranked.push(reading);
        }
    }
    let own_gap = ranked.iter().find(|r| r.cadence == held).map(|r| r.score_gap);
    let others = ranked.into_iter().filter(|r| r.cadence != held);
    Ranking { own_gap, alternatives: others.take(count.saturating_sub(1)).collect() }
}

/// Puts the readings that the held cadence's own key reading may make first among the alternatives, at the
/// held cadence's score gap, in the order its rules rank them.
pub fn with_readings_within(ranking: Ranking, within: Vec<Ranked>) -> Ranking {
    let mut alternatives = within;
    alternatives.extend(ranking.alternatives);
    Ranking { own_gap: ranking.own_gap, alternatives }
}
