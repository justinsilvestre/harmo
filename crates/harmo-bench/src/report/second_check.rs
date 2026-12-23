//! Prints `bench`'s second check: the figures of the checks judged two bars after each moment, beside those judged at
//! the end of the piece, with the gap between the two and the change from the previous run. It decides nothing.

use crate::checks::{CHECKS, Check, ORDER_CHECKS, Verdict};
use crate::headline::table::{Table, interval_cell};
use crate::judging_point::JudgingPoint;
use crate::report::checks::{check_decimals, judge_check};
use crate::report::headline::Headline;
use crate::report::summary::short_name;

/// The figures judged at the end of the piece and two bars after each moment, which `settled_lag` gives.
pub struct SecondCheck<'h, 'a> {
    pub at_end: &'h Headline<'a>,
    pub two_bars: &'h Headline<'a>,
    pub settled_lag: f64,
}

impl SecondCheck<'_, '_> {
    /// Prints a table for each set named: the checks, and where `with_order` holds the order figures as well.
    pub fn print(&self, with_order: bool) {
        let title =
            format!("Second check: the readings offered {}", JudgingPoint::TwoBars.text(self.settled_lag));
        println!("\n{title}\n{}", "-".repeat(title.len()));
        println!(
            "\nThese show how the engine does while it listens. They decide nothing, but a large gap between them and \
the figures judged at the end points to a fault. The gap is the figure at the end less the figure while listening."
        );
        let reasons = &self.two_bars.not_comparable;
        if !reasons.is_empty() {
            println!(
                "No change is given, since the previous run cannot be judged here: {}.",
                reasons.join("; ")
            );
        }
        let order: &[Check] = if with_order { &ORDER_CHECKS } else { &[] };
        for (set, _) in &self.at_end.sets {
            let mut columns = vec!["at the end", "while listening", "gap"];
            if self.two_bars.is_judged() {
                columns.extend(["change while listening", ""]);
            }
            let mut table = Table::new(set, columns.into_iter().map(String::from).collect());
            for check in CHECKS.iter().chain(order) {
                self.add_rows(&mut table, set, check);
            }
            println!("\n{}", table.render().trim_end());
        }
    }

    fn add_rows(&self, table: &mut Table, set: &str, check: &'static Check) {
        let values = |headline: &Headline| headline.values_now(set, check.figure);
        let (Some(end), Some(two_bars)) = (values(self.at_end), values(self.two_bars)) else { return };
        let judged = if self.two_bars.is_judged() { judge_check(self.two_bars, set, check) } else { vec![] };
        let decimals = check_decimals(check);
        for (column, layer) in check.columns.iter().enumerate() {
            let (end, two_bars) = (end[column], two_bars[column]);
            let mut cells = vec![
                format!("{end:.decimals$}"),
                format!("{two_bars:.decimals$}"),
                format!("{:+.decimals$}", end - two_bars),
            ];
            if let Some(judged) = judged.get(column) {
                cells.extend([interval_cell(&judged.change, decimals), word(judged.verdict).to_string()]);
            }
            table.row(&format!("{}, {layer}", short_name(check)), cells);
        }
    }
}

/// The verdict on a change as the second check words it, which fails nothing.
fn word(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Better => "better",
        Verdict::Unchanged => "",
        Verdict::Earned => "worse, but earned",
        Verdict::Fails => "worse",
    }
}
