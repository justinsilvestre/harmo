//! The checks by which a change is kept or rejected (docs/measures.md, "Keeping a change"): which figures decide,
//! which way each is better, and the verdict on a change in one of them.

use super::bootstrap::Interval;
use super::headline::figures::{FIRST_K_COLUMNS, Figure, Layer};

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
    /// An order figure: it judges only a change that leaves the readings offered at every moment the same as a set,
    /// and is shown for information otherwise.
    Order,
}

/// A figure judged by the checks, one column at a time.
pub struct Check {
    /// The name by which reports refer to it.
    pub id: &'static str,
    pub figure: Figure,
    pub columns: &'static [&'static str],
    pub better: Better,
    pub role: Role,
    /// Whether a rise is excused where the readings of the column's layer are earned (`doubtful_weight`).
    pub is_earnable: bool,
}

const LAYERS: &[&str] = &["whole", "key", "chord"];

/// What a doubtful reading, key or chord offered (against a tendency or unexplained) costs, in acceptable ones offered
/// (right, written differently or defensible), for each way of judging them: a change may raise the doubtful ones per
/// moment where it adds at least this many acceptable ones for each. Each is measured from a blind sample of what is
/// offered after the first on `tune` under verdict scheme 10 (`tools/practical/earned/scheme10/`), counting one
/// judged plausible as +1, wrong as -1 and less usual or doubtful as 0, as the number of acceptable ones whose worth
/// makes up for one doubtful one, and is the upper end of its 95% interval rounded up to a tenth, and no less than zero
/// (docs/measures.md, "Keeping a change"). Nothing is returned where the interval has no upper end, since the
/// acceptable ones aren't shown to be worth more than nothing: then no number of them makes up for a doubtful one. Keys and
/// chords judged alone, in figures 2 and 2b, take the weight of the keys and chords offered by layer. The wording of
/// `EARNED` and `LAYER_EARNED` in `report/headline.rs` gives them.
pub fn doubtful_weight(layer: Layer) -> Option<f64> {
    match layer {
        Layer::Whole => Some(WHOLE_WEIGHT),
        Layer::Key => Some(KEY_WEIGHT),
        // Chords: 6.83 (95% interval 2.96 to infinity).
        Layer::Chord => None,
    }
}

/// Whole readings: 3.17 (95% interval 1.63 to 13.76).
const WHOLE_WEIGHT: f64 = 13.8;
/// Keys: 0.61 (0.14 to 1.20).
const KEY_WEIGHT: f64 = 1.2;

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
        id: "doubtful readings offered per moment",
        figure: Figure::DoubtfulPerMoment,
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
        id: "doubtful layer offers per moment",
        figure: Figure::LayerDoubtful,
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

/// The order figures that decide (docs/measures.md, "A change that only reorders"): those at equal numbers of
/// readings, each its expected value over the orders within each rank. They decide only a change that leaves the
/// readings offered at every moment the same as a set: it is kept where the expected acceptable among the first 1 or
/// 2 readings is better on `tune`, for some layer, and no expected figure is worse in any set or collection. The rank
/// figures are reported beside them and decide nothing, since they can rise just because ranks grow larger.
pub const ORDER_CHECKS: [Check; 2] = [
    Check {
        id: "expected acceptable among the first k",
        figure: Figure::FirstAcceptable,
        columns: &FIRST_K_COLUMNS,
        better: Better::Higher,
        role: Role::Order,
        is_earnable: false,
    },
    Check {
        id: "expected doubtful before the first acceptable",
        figure: Figure::DoubtfulBeforeAcceptable,
        columns: LAYERS,
        better: Better::Lower,
        role: Role::Order,
        is_earnable: false,
    },
];

/// The largest k of acceptable among the first k whose gain can keep a change that only reorders.
pub const ORDER_GAIN_K: usize = 2;

/// The verdict of a check on the change in one column of a figure, in one set or collection.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// The interval lies wholly on the better side of zero.
    Better,
    /// The interval does not lie wholly on either side of zero.
    Unchanged,
    /// A rise in doubtful readings wholly above zero, excused because the layer's readings are earned.
    Earned,
    /// The interval lies wholly on the worse side, and the change is not excused.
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
            Verdict::Earned => "allowed: earned",
            Verdict::Fails => "FAILS",
        }
    }
}

/// Judges a change by its interval. `earned` is the change in the earned figure of the column's layer,
/// where the check is earnable.
pub fn judge(change: &Interval, better: Better, earned: Option<&Interval>) -> Verdict {
    let (is_worse, is_better) = match better {
        Better::Higher => (change.high < 0.0, change.low > 0.0),
        Better::Lower => (change.low > 0.0, change.high < 0.0),
    };
    if is_better {
        Verdict::Better
    } else if !is_worse {
        Verdict::Unchanged
    } else if earned.is_some_and(|earned| earned.high >= 0.0) {
        Verdict::Earned
    } else {
        Verdict::Fails
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interval(change: f64, low: f64, high: f64) -> Interval {
        Interval { change, low, high }
    }

    #[test]
    fn a_fall_wholly_below_zero_fails() {
        assert_eq!(judge(&interval(-0.4, -0.7, -0.1), Better::Higher, None), Verdict::Fails);
    }

    #[test]
    fn a_change_whose_interval_spans_zero_is_unchanged() {
        assert_eq!(judge(&interval(2.0, -0.1, 4.0), Better::Lower, None), Verdict::Unchanged);
    }

    #[test]
    fn a_fall_in_what_should_fall_is_better() {
        assert_eq!(judge(&interval(-0.2, -0.3, -0.1), Better::Lower, None), Verdict::Better);
    }

    #[test]
    fn an_earned_rise_is_allowed() {
        let earned = interval(-0.01, -0.03, 0.01);
        assert_eq!(judge(&interval(0.03, 0.02, 0.04), Better::Lower, Some(&earned)), Verdict::Earned);
    }

    #[test]
    fn an_unearned_rise_fails() {
        let earned = interval(-0.02, -0.03, -0.01);
        assert_eq!(judge(&interval(0.03, 0.02, 0.04), Better::Lower, Some(&earned)), Verdict::Fails);
    }
}
