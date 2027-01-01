//! Prints, for the pieces with two analyses, where harmo places the label that two experts share, beside how often a third
//! expert would be expected to give it.

use crate::bootstrap::ratio::{Values, paired_values, values};
use crate::headline::figures::Ratio;
use crate::headline::table::{Table, interval_cell, value_cells};
use crate::offered::common_reading::{COLUMNS, by_collection, third_expert_rate};
use crate::report::headline::{CommonPair, Headline};

const THIRD_EXPERT: &str = "A third expert, for information: how often two experts give exactly the same label; the rate \
at which a third expert would be expected to give the label they share (the square root of that); and, where they agree, \
how often that label is offered, as in 4, how often exactly as they write it, how often it is ranked before any doubtful \
reading, and how often it is ranked first, each in expectation over the orders within a rank. Compare the last three with \
the third expert's rate.";

const DECIMALS: [usize; 6] = [1; 6];

/// Prints a table for each set named that holds pieces with two analyses, by collection and together.
pub fn print_third_expert(headline: &Headline) {
    println!("\n{THIRD_EXPERT}");
    for (set, _) in &headline.sets {
        let pieces = headline.common_readings(set);
        if pieces.is_empty() {
            continue;
        }
        let columns = COLUMNS[..1].iter().chain(&["third expert"]).chain(&COLUMNS[1..]);
        let mut table = Table::new(set, columns.map(|c| c.to_string()).collect());
        for (name, pieces) in by_collection(&pieces) {
            add_collection(&mut table, &format!("{name} ({})", pieces.len()), &pieces);
        }
        print!("\n{}", table.render());
    }
}

fn add_collection(table: &mut Table, name: &str, pieces: &[(&str, CommonPair)]) {
    let values = compared(pieces);
    let Some((before, changes)) = values.before.as_ref().zip(values.changes.as_ref()) else {
        table.row(name, value_cells(&with_rate(&values.after), &DECIMALS));
        return;
    };
    table.row(name, vec![]);
    table.row("  before", value_cells(&with_rate(before), &DECIMALS));
    table.row("  after", value_cells(&with_rate(&values.after), &DECIMALS));
    // The experts' own figures are the same in both runs.
    let changes = changes[1..].iter().map(|change| interval_cell(change, 1));
    table.row("  change", [String::new(), String::new()].into_iter().chain(changes).collect());
}

/// The figures before and after over the pieces of both runs, or this run's alone where the other has none of them.
fn compared(pieces: &[(&str, CommonPair)]) -> Values {
    let paired: Vec<(Vec<Ratio>, Vec<Ratio>)> = pieces
        .iter()
        .filter_map(|(_, (after, before))| Some((after.ratios(), before.as_ref()?.ratios())))
        .collect();
    let alone = || {
        let after: Vec<Vec<Ratio>> = pieces.iter().map(|(_, (after, _))| after.ratios()).collect();
        Values { before: None, after: values(&after), changes: None }
    };
    paired_values(&paired).unwrap_or_else(alone)
}

/// Puts the third expert's rate after the rate at which two experts agree.
fn with_rate(figures: &[f64]) -> Vec<f64> {
    [&[figures[0], third_expert_rate(figures[0])], &figures[1..]].concat()
}
