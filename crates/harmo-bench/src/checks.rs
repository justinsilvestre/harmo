//! The checks by which a change is kept or rejected (docs/measures.md, "Keeping a change"): which figures decide,
//! which way each is better, and the verdict on a change in one of them.

use super::bootstrap::Interval;
use super::headline::figures::{FIRST_K_COLUMNS, Figure};

/// Which way a figure gets better.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Better {
    Higher,
    Lower,
}

/// Whether a figure can show what a change improves, or only what it should not make worse.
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
    /// Whether a rise is judged from a sample of what was added, and neither passes nor fails by the figure alone.
    pub rise_needs_judging: bool,
}

const LAYERS: &[&str] = &["whole", "key", "chord"];

pub const CHECKS: [Check; 6] = [
    Check {
        id: "acceptable offered",
        figure: Figure::Acceptable,
        columns: LAYERS,
        better: Better::Higher,
        role: Role::Improves,
        rise_needs_judging: false,
    },
    Check {
        id: "doubtful readings offered per moment",
        figure: Figure::DoubtfulPerMoment,
        columns: LAYERS,
        better: Better::Lower,
        role: Role::Improves,
        rise_needs_judging: true,
    },
    Check {
        id: "both views offered",
        figure: Figure::BothOffered,
        columns: &["key", "chord", "key and chord"],
        better: Better::Higher,
        role: Role::Improves,
        rise_needs_judging: false,
    },
    Check {
        id: "experts' shared reading",
        figure: Figure::SharedKept,
        columns: LAYERS,
        better: Better::Higher,
        role: Role::Improves,
        rise_needs_judging: false,
    },
    Check {
        id: "doubtful layer offers per moment",
        figure: Figure::LayerDoubtful,
        columns: &["key", "chord"],
        better: Better::Lower,
        role: Role::Improves,
        rise_needs_judging: true,
    },
    Check {
        id: "acceptable offered where the notes state no chord",
        figure: Figure::ThinAcceptable,
        columns: LAYERS,
        better: Better::Higher,
        role: Role::MustNotHarm,
        rise_needs_judging: false,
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
        rise_needs_judging: false,
    },
    Check {
        id: "expected doubtful before the first acceptable",
        figure: Figure::DoubtfulBeforeAcceptable,
        columns: LAYERS,
        better: Better::Lower,
        role: Role::Order,
        rise_needs_judging: false,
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
    /// A rise in doubtful readings wholly above zero: a sample of what was added has to be judged
    /// (docs/workflow.md, "When a change makes something worse").
    NeedsJudging,
    /// The interval lies wholly on the worse side.
    Fails,
}

impl Verdict {
    /// Reports whether the check doesn't fail the change.
    pub fn passes(self) -> bool {
        self != Verdict::Fails
    }

    /// A short word for tables.
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Better => "better",
            Verdict::Unchanged => "passes",
            Verdict::NeedsJudging => "rose: judge a sample",
            Verdict::Fails => "FAILS",
        }
    }
}

/// Judges a change in a check's figure by its interval.
pub fn judge(change: &Interval, check: &Check) -> Verdict {
    let (is_worse, is_better) = match check.better {
        Better::Higher => (change.high < 0.0, change.low > 0.0),
        Better::Lower => (change.low > 0.0, change.high < 0.0),
    };
    if is_better {
        Verdict::Better
    } else if !is_worse {
        Verdict::Unchanged
    } else if check.rise_needs_judging {
        Verdict::NeedsJudging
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
        assert_eq!(judge(&interval(-0.4, -0.7, -0.1), &CHECKS[0]), Verdict::Fails);
    }

    #[test]
    fn a_change_whose_interval_spans_zero_is_unchanged() {
        assert_eq!(judge(&interval(2.0, -0.1, 4.0), &CHECKS[1]), Verdict::Unchanged);
    }

    #[test]
    fn a_fall_in_what_should_fall_is_better() {
        assert_eq!(judge(&interval(-0.2, -0.3, -0.1), &CHECKS[1]), Verdict::Better);
    }

    #[test]
    fn a_rise_in_doubtful_readings_needs_judging() {
        assert_eq!(judge(&interval(0.03, 0.02, 0.04), &CHECKS[1]), Verdict::NeedsJudging);
        assert!(Verdict::NeedsJudging.passes());
    }

    #[test]
    fn a_rise_in_the_doubtful_readings_listed_before_a_good_one_fails() {
        assert_eq!(judge(&interval(0.03, 0.02, 0.04), &ORDER_CHECKS[1]), Verdict::Fails);
    }
}
