//! The checks by which a change is kept or rejected (docs/measures.md, "Keeping a change"): which figures decide,
//! which way each is better, the tolerance of each, and the verdict on a change in one of them.

use super::bootstrap::Interval;
use super::headline::figures::{Figure, Layer};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Which way a figure gets better.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Better {
    Higher,
    Lower,
}

/// Whether a figure can show what a change improves, or only what it must not harm.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Improves,
    MustNotHarm,
}

/// A figure judged by the checks, one column at a time.
pub struct Check {
    /// The name under which its tolerances are recorded.
    pub id: &'static str,
    pub figure: Figure,
    pub columns: &'static [&'static str],
    pub better: Better,
    pub role: Role,
    /// Whether a rise is excused where the readings of the column's layer are earned (`poor_weight`).
    pub is_earnable: bool,
}

const LAYERS: &[&str] = &["whole", "key", "chord"];

/// What a poor reading, key or chord offered (against a tendency or unexplained) costs, in acceptable ones offered
/// (right, written differently or defensible), for each way of judging them: a change may raise the poor ones per
/// moment where it adds at least this many acceptable ones for each. Each is measured from a blind sample of what is
/// offered after the first on `tune` (`tools/practical/earned/`: whole readings, `keys2/`, `chords/`), counting one
/// judged plausible as +1, wrong as -1 and less usual or doubtful as 0, as the number of acceptable ones whose worth
/// makes up for one poor one, and is the upper end of its 95% interval rounded up to a tenth, and no less than zero
/// (docs/measures.md, "Keeping a change"). Keys and chords judged alone, in figures 2 and 2b, take the weight of the
/// keys and chords offered by layer. The wording of `EARNED` and `LAYER_EARNED` in `report_headline.rs` gives them.
pub fn poor_weight(layer: Layer) -> f64 {
    match layer {
        Layer::Whole => WHOLE_WEIGHT,
        Layer::Key => KEY_WEIGHT,
        Layer::Chord => CHORD_WEIGHT,
    }
}

/// Whole readings: 0.22 (95% interval -0.38 to 0.83).
const WHOLE_WEIGHT: f64 = 0.9;
/// Keys: -0.38 (-0.99 to 0.11), measured under verdict scheme 4. The poor keys offered are still judged plausible
/// more often than wrong, but less than half as often as the acceptable ones.
const KEY_WEIGHT: f64 = 0.2;
/// Chords: -0.05 (-0.85 to 0.73).
const CHORD_WEIGHT: f64 = 0.8;

pub const CHECKS: [Check; 6] = [
    Check {
        id: "acceptable offered",
        figure: Figure::Acceptable,
        columns: LAYERS,
        better: Better::Higher,
        role: Role::Improves,
        is_earnable: false,
    },
    Check {
        id: "poor readings offered per moment",
        figure: Figure::PoorPerMoment,
        columns: LAYERS,
        better: Better::Lower,
        role: Role::Improves,
        is_earnable: true,
    },
    Check {
        id: "both views offered",
        figure: Figure::BothOffered,
        columns: &["key", "chord", "key and chord"],
        better: Better::Higher,
        role: Role::Improves,
        is_earnable: false,
    },
    Check {
        id: "experts' shared reading",
        figure: Figure::SharedKept,
        columns: LAYERS,
        better: Better::Higher,
        role: Role::Improves,
        is_earnable: false,
    },
    Check {
        id: "poor layer offers per moment",
        figure: Figure::LayerPoor,
        columns: &["key", "chord"],
        better: Better::Lower,
        role: Role::Improves,
        is_earnable: true,
    },
    Check {
        id: "acceptable offered where the notes state no chord",
        figure: Figure::ThinAcceptable,
        columns: LAYERS,
        better: Better::Higher,
        role: Role::MustNotHarm,
        is_earnable: false,
    },
];

/// The verdict of a check on the change in one column of a figure, in one set or collection.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// The interval lies wholly on the better side of zero.
    Better,
    /// The interval does not lie wholly on either side of zero.
    Unchanged,
    /// The interval lies wholly on the worse side, but the change is no larger than the tolerance.
    WithinTolerance,
    /// A rise in poor readings larger than the tolerance, excused because the layer's readings are earned.
    Earned,
    /// Worse beyond the tolerance, and not excused.
    Fails,
}

impl Verdict {
    /// Reports whether the verdict lets the change be kept.
    pub fn passes(self) -> bool {
        self != Verdict::Fails
    }

    /// A short word for tables.
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Better => "better",
            Verdict::Unchanged => "passes",
            Verdict::WithinTolerance => "within tolerance",
            Verdict::Earned => "allowed: earned",
            Verdict::Fails => "FAILS",
        }
    }
}

/// Judges a change against its tolerance. `earned` is the change in the earned figure of the column's layer,
/// where the check is earnable.
pub fn judge(change: &Interval, tolerance: f64, better: Better, earned: Option<&Interval>) -> Verdict {
    let (is_worse, is_better) = match better {
        Better::Higher => (change.high < 0.0, change.low > 0.0),
        Better::Lower => (change.low > 0.0, change.high < 0.0),
    };
    if is_better {
        Verdict::Better
    } else if !is_worse {
        Verdict::Unchanged
    } else if change.change.abs() <= tolerance {
        Verdict::WithinTolerance
    } else if earned.is_some_and(|earned| earned.high >= 0.0) {
        Verdict::Earned
    } else {
        Verdict::Fails
    }
}

/// The tolerances of each set and collection: for each check, one per column.
type Tolerances = BTreeMap<String, BTreeMap<String, Vec<f64>>>;

/// The measured tolerances, recorded by `tools/checks/tolerances.py`.
const TOLERANCES: &str = include_str!("tolerances.json");

fn tolerances() -> &'static Tolerances {
    static PARSED: OnceLock<Tolerances> = OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(TOLERANCES).expect("src/bench/tolerances.json is valid"))
}

/// Returns the tolerance of a column of a check in a set or collection, or `None` where none was measured.
pub fn tolerance(set: &str, check: &Check, column: usize) -> Option<f64> {
    tolerances().get(set)?.get(check.id)?.get(column).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interval(change: f64, low: f64, high: f64) -> Interval {
        Interval { change, low, high }
    }

    #[test]
    fn a_fall_wholly_below_zero_beyond_the_tolerance_fails() {
        assert_eq!(judge(&interval(-0.6, -0.9, -0.3), 0.5, Better::Higher, None), Verdict::Fails);
    }

    #[test]
    fn a_fall_within_the_tolerance_passes() {
        assert_eq!(judge(&interval(-0.4, -0.7, -0.1), 0.5, Better::Higher, None), Verdict::WithinTolerance);
    }

    #[test]
    fn a_change_whose_interval_spans_zero_is_unchanged() {
        assert_eq!(judge(&interval(2.0, -0.1, 4.0), 0.5, Better::Lower, None), Verdict::Unchanged);
    }

    #[test]
    fn a_fall_in_what_should_fall_is_better() {
        assert_eq!(judge(&interval(-0.2, -0.3, -0.1), 0.0, Better::Lower, None), Verdict::Better);
    }

    #[test]
    fn an_earned_rise_is_allowed() {
        let earned = interval(-0.01, -0.03, 0.01);
        assert_eq!(judge(&interval(0.03, 0.02, 0.04), 0.01, Better::Lower, Some(&earned)), Verdict::Earned);
    }

    #[test]
    fn an_unearned_rise_fails() {
        let earned = interval(-0.02, -0.03, -0.01);
        assert_eq!(judge(&interval(0.03, 0.02, 0.04), 0.01, Better::Lower, Some(&earned)), Verdict::Fails);
    }

    #[test]
    fn every_recorded_tolerance_names_a_check() {
        let ids: Vec<&str> = CHECKS.iter().map(|check| check.id).collect();
        assert!(tolerances().values().flat_map(|checks| checks.keys()).all(|id| ids.contains(&id.as_str())));
    }
}
