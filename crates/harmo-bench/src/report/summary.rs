//! Prints `bench`'s default summary: for each figure that decides, its change with its interval and verdict in each
//! set named, the collections where a check fails, and the verdict. `bench --detail` prints the figures in full.

use crate::bootstrap::ratio::Values;
use crate::checks::{CHECKS, Check, ORDER_CHECKS, Role, Verdict};
use crate::headline::figures::{FIRST_K_COLUMNS, Figure, RANK_COLUMNS};
use crate::headline::table::{Table, interval_cell, value_cells};
use crate::report::checks::{
    Decision, JUDGE_ADDED, Judged, check_decimals, decide, judge_check, judged_collections, order_note,
    print_no_verdict, unchecked_note,
};
use crate::report::headline::{Headline, print_preferred, unpaired_order};
use crate::report::third_expert::print_third_expert;
use crate::results::set_names::row_name;

/// A figure as the summary shows it: a check, or a figure shown without a verdict, with its decimals.
enum Row {
    Check(&'static str, &'static Check),
    Shown(&'static str, Figure, &'static [&'static str], usize),
}

/// The figures in the order of docs/measures.md, each with the short name that the summary gives it.
const ROWS: [Row; 20] = [
    Row::Check("1 acceptable offered", &CHECKS[0]),
    Row::Check("2 doubtful per moment", &CHECKS[1]),
    Row::Check("2b doubtful by layer", &CHECKS[4]),
    Row::Shown("nothing offered (for information)", Figure::NothingOffered, &["share"], 2),
    Row::Check("3 both views offered", &CHECKS[2]),
    Row::Check("4 shared reading offered", &CHECKS[3]),
    Row::Check("no chord stated, acceptable", &CHECKS[5]),
    Row::Shown("order (for information)", Figure::Order, &["share"], 2),
    Row::Shown("R1 acceptable within first k ranks", Figure::RankAcceptable, &FIRST_K_COLUMNS, 2),
    Row::Shown("  readings in first k ranks", Figure::RankReadings, &RANK_COLUMNS, 2),
    Row::Shown("R2 doubtful in ranks before first acceptable", Figure::RankDoubtfulBefore, &LAYERS, 4),
    Row::Check("E1 expected acceptable among first k", &ORDER_CHECKS[0]),
    Row::Check("E2 expected doubtful before first acceptable", &ORDER_CHECKS[1]),
    Row::Shown("  first decided by a tie", Figure::FirstByChance, &BY_CHANCE_COLUMNS, 2),
    Row::Shown("doubtful readings by rank (for information)", Figure::DoubtfulStanding, &STANDING_COLUMNS, 2),
    Row::Shown(
        "first rank only doubtful (for information)",
        Figure::FirstDoubtfulOnly,
        &FIRST_DOUBTFUL_COLUMNS,
        2,
    ),
    Row::Shown("doubtful above some acceptable (for information)", Figure::DoubtfulAboveSome, &["share"], 2),
    Row::Shown(
        "acceptable below some doubtful (for information)",
        Figure::AcceptableBelowSome,
        &["share"],
        2,
    ),
    Row::Shown(
        "doubtful above an acceptable, mean (for information)",
        Figure::DoubtfulAboveAcceptable,
        &["mean"],
        3,
    ),
    Row::Shown(
        "doubtful above the lower expert reading, mean (for information)",
        Figure::DoubtfulAboveLower,
        &["mean"],
        3,
    ),
];

/// Returns the short name that the summary gives a check.
pub fn short_name(check: &Check) -> &'static str {
    let named = |row: &Row| match row {
        Row::Check(name, c) if c.id == check.id => Some(*name),
        _ => None,
    };
    ROWS.iter().find_map(named).unwrap_or(check.id)
}

/// The columns of `Figure::FirstByChance`.
pub const BY_CHANCE_COLUMNS: [&str; 4] = ["first rank shared", "whole", "key", "chord"];

/// The columns of `Figure::DoubtfulStanding`: the share of the doubtful readings above every acceptable one, level with
/// the first, below it, and at moments with none.
pub const STANDING_COLUMNS: [&str; 4] = ["above", "level", "below", "none acceptable"];

/// The columns of `Figure::FirstDoubtfulOnly`.
pub const FIRST_DOUBTFUL_COLUMNS: [&str; 3] = ["all", "acceptable below", "none offered"];

/// The columns of the figures given for the whole reading, the key alone and the chord alone.
const LAYERS: [&str; 3] = ["whole", "key", "chord"];

/// The figures of the table beside a reference run: a name, this run's figure, the reference run's figure, the
/// columns and the decimals. The rank figures of this run stand beside the reference run's readings at the same
/// numbers of readings.
const BESIDE_ROWS: [(&str, Figure, Figure, &[&str], usize); 6] = [
    ("R1 within first k ranks", Figure::RankAcceptable, Figure::EqualAcceptable, &FIRST_K_COLUMNS, 2),
    ("  readings", Figure::RankReadings, Figure::EqualReadings, &RANK_COLUMNS, 2),
    ("R2 doubtful in ranks before", Figure::RankDoubtfulBefore, Figure::RankDoubtfulBefore, &LAYERS, 4),
    ("E1 expected among first k", Figure::FirstAcceptable, Figure::FirstAcceptable, &FIRST_K_COLUMNS, 2),
    (
        "E2 expected doubtful before",
        Figure::DoubtfulBeforeAcceptable,
        Figure::DoubtfulBeforeAcceptable,
        &LAYERS,
        4,
    ),
    ("first decided by a tie", Figure::FirstByChance, Figure::FirstByChance, &BY_CHANCE_COLUMNS, 1),
];

/// Prints the summary of the figures, the failing collections and the verdict.
pub fn print_summary(headline: &Headline) {
    let shown = if headline.has_previous() { "change from the previous run" } else { "this run's figures" };
    println!("\nThe readings offered at each moment, judged at the end of the piece: {shown}");
    print_figures(headline);
    if headline.has_previous() {
        println!("2 and 2b count only the moments where both versions offer something");
    }
    println!(
        "\nThe readings preferred beside all those offered, for information (docs/measures.md, \"The readings preferred\")"
    );
    print_preferred(headline);
    print_third_expert(headline);
    let unpaired = unpaired_order(headline);
    if headline.has_previous() && !unpaired.is_empty() {
        println!(
            "order not paired by moment in {}: the previous run does not record it",
            unpaired.join(", ")
        );
    }
    if headline.is_judged() {
        print_failing_collections(headline);
    }
    if !headline.not_comparable.is_empty() {
        print_no_verdict(&headline.not_comparable);
    } else if let Some(decision) = decide(headline) {
        let named: Vec<&str> = headline.sets.iter().map(|(set, _)| set.as_str()).collect();
        println!("\n{}", order_note(headline));
        if let Some(note) = unchecked_note(&decision.unchecked) {
            println!("{note}");
        }
        println!("{}", verdict_line(&named, &decision));
    }
    print_beside(headline);
}

/// Prints the order figures of the run beside this one, for reference: this run's and the other's over the pieces
/// of each set that both hold, with no verdict.
pub fn print_beside(headline: &Headline) {
    let Some(beside) = &headline.beside else {
        return;
    };
    let columns = headline.sets.iter().flat_map(|(set, _)| [set.clone(), beside.name.clone()]).collect();
    let mut table = Table::new("order figures", columns);
    let mut pieces = vec![];
    for (id, figure, other, columns, decimals) in BESIDE_ROWS {
        let by_set: Vec<_> =
            headline.sets.iter().map(|(set, _)| headline.beside_values(set, (figure, other))).collect();
        for (column, name) in columns.iter().enumerate() {
            let cells = by_set
                .iter()
                .flat_map(|values| match values {
                    Some(v) => [v.this[column], v.beside[column]].map(|x| format!("{x:.decimals$}")),
                    None => ["-".to_string(), "-".to_string()],
                })
                .collect();
            table.row(&format!("{id}, {name}"), cells);
        }
        pieces = by_set.iter().map(|v| v.as_ref().map_or(0, |v| v.pieces)).collect();
    }
    println!(
        "\nOrder figures beside {} (a reference, not judged against), over the pieces of each set that both runs hold. \
Beside R1, the reference run's readings are counted at the same number of readings as this run's first k ranks hold \
at each moment (its whole list where shorter):",
        beside.name
    );
    println!("{}", table.render().trim_end());
    let counts: Vec<String> = headline
        .sets
        .iter()
        .zip(&pieces)
        .map(|((set, _), &n)| format!("{set} {n} of {}", headline.piece_count(set)))
        .collect();
    println!("pieces compared: {}", counts.join(", "));
}

/// Prints one table of every figure, with a column of changes and one of verdicts for each set named. Where a
/// figure fails or is better in some set, a row beneath it gives its value before and after.
fn print_figures(headline: &Headline) {
    let columns = headline.sets.iter().flat_map(|(set, _)| [set.clone(), "verdict".to_string()]).collect();
    let mut table = Table::new("figure", columns);
    for row in &ROWS {
        match row {
            Row::Check(name, check) => add_check(&mut table, headline, (name, check)),
            Row::Shown(name, figure, columns, decimals) => {
                add_shown(&mut table, headline, (name, *figure, columns), *decimals)
            }
        }
    }
    println!("\n{}", table.render().trim_end());
}

fn add_check(table: &mut Table, headline: &Headline, (name, check): (&str, &'static Check)) {
    let decimals = check_decimals(check);
    let by_set: Vec<(Option<Values>, Vec<Judged>)> = headline
        .sets
        .iter()
        .map(|(set, _)| {
            let judged = if headline.is_judged() { judge_check(headline, set, check) } else { vec![] };
            (headline.values(set, check.figure), judged)
        })
        .collect();
    for (column, layer) in check.columns.iter().enumerate() {
        let mut cells = vec![];
        let mut details = vec![];
        for (values, judged) in &by_set {
            let judged = judged.get(column);
            let change = values.as_ref().map_or("-".to_string(), |v| change_cell(v, column, decimals));
            let word = |j: &Judged| match check.role == Role::Order && !headline.offers_unchanged {
                true => "info".to_string(),
                false => j.verdict.word().to_string(),
            };
            cells.extend([change, judged.map_or(String::new(), word)]);
            let notable = judged.filter(|j| {
                matches!(j.verdict, Verdict::Fails | Verdict::Better) || j.check.role == Role::Order
            });
            let detail = notable
                .zip(values.as_ref())
                .map_or(String::new(), |(_, v)| before_after(v, column, decimals));
            details.extend([detail, String::new()]);
        }
        table.row(&format!("{name}, {layer}").replace(", share", ""), cells);
        if details.iter().any(|d| !d.is_empty()) {
            table.row("    before → after", details);
        }
    }
}

fn add_shown(
    table: &mut Table,
    headline: &Headline,
    (name, figure, columns): (&str, Figure, &[&str]),
    decimals: usize,
) {
    for (column, layer) in columns.iter().enumerate() {
        let cells = headline
            .sets
            .iter()
            .flat_map(|(set, _)| {
                let values = headline.values(set, figure);
                [values.map_or("-".to_string(), |v| change_cell(&v, column, decimals)), String::new()]
            })
            .collect();
        table.row(&format!("{name}, {layer}").replace(", share", ""), cells);
        if figure == Figure::NothingOffered && headline.has_previous() {
            table.row("    before → after", shares_before_and_after(headline, figure, column, decimals));
        }
    }
}

/// A figure's value in the previous run and in this one for each set named, with an empty cell under each verdict.
fn shares_before_and_after(
    headline: &Headline,
    figure: Figure,
    column: usize,
    decimals: usize,
) -> Vec<String> {
    let cells = |(set, _): &(String, Vec<String>)| {
        let values = headline.values(set, figure);
        [values.map_or(String::new(), |v| before_after(&v, column, decimals)), String::new()]
    };
    headline.sets.iter().flat_map(cells).collect()
}

/// The change in a column with its interval, or its value where there is no previous run.
fn change_cell(values: &Values, column: usize, decimals: usize) -> String {
    match &values.changes {
        Some(changes) => changes.get(column).map_or("-".to_string(), |c| interval_cell(c, decimals)),
        None => value_cells(&values.after[column..=column], &[decimals]).concat(),
    }
}

fn before_after(values: &Values, column: usize, decimals: usize) -> String {
    let Some(before) = &values.before else {
        return String::new();
    };
    let [before, after] = [before[column], values.after[column]].map(|v| format!("{v:.decimals$}"));
    format!("{before} → {after}")
}

/// Prints, for each set named, the collections judged on their own where some check fails or doubtful readings
/// rise, each with the figures concerned.
fn print_failing_collections(headline: &Headline) {
    for (set, collections) in &headline.sets {
        let judged: Vec<&String> = judged_collections(headline, collections).collect();
        let lines: Vec<String> = judged.iter().filter_map(|c| collection_line(headline, c)).collect();
        if judged.is_empty() {
            continue;
        }
        match lines.len() {
            0 => println!("\n{set}: all {} collections judged pass", judged.len()),
            listed => println!(
                "\n{set}: in {listed} of {} collections judged, a check fails or doubtful readings rise",
                judged.len()
            ),
        }
        for line in lines {
            println!("  {line}");
        }
    }
}

/// Names a collection's failing figures and its rises in doubtful readings, grouped by figure, such as
/// `1 acceptable offered (whole, chord)`, or returns nothing where every check passes.
fn collection_line(headline: &Headline, collection: &str) -> Option<String> {
    let grouped = |verdict: Verdict| -> Vec<String> {
        ROWS.iter()
            .filter_map(|row| {
                let Row::Check(name, check) = row else {
                    return None;
                };
                if check.role == Role::Order && !headline.offers_unchanged {
                    return None;
                }
                let judged: Vec<Judged> = judge_check(headline, collection, check);
                let layers: Vec<&str> =
                    judged.iter().filter(|j| j.verdict == verdict).map(|j| check.columns[j.column]).collect();
                (!layers.is_empty())
                    .then(|| format!("{name} ({})", layers.join(", ")).replace(" (share)", ""))
            })
            .collect()
    };
    let (failing, rising) = (grouped(Verdict::Fails), grouped(Verdict::NeedsJudging));
    if failing.is_empty() && rising.is_empty() {
        return None;
    }
    let mut line = format!("{}: fails {}", row_name(collection), failing.join("; "));
    if failing.is_empty() {
        line = format!("{}: no check fails", row_name(collection));
    }
    if !rising.is_empty() {
        line += &format!("; judge a sample of {}", rising.join("; "));
    }
    Some(line)
}

/// The verdict with the number of figures better, failing and rising in doubtful readings.
fn verdict_line(named_sets: &[&str], decision: &Decision) -> String {
    let is_named = |judged: &&Judged| named_sets.contains(&judged.set.as_str());
    let named = decision.failures.iter().filter(is_named).count();
    let in_collections = decision.failures.len() - named;
    let mut line = format!(
        "{}: {} better, {named} failing in the sets named and {in_collections} in collections",
        decision.outcome().text(),
        decision.gains.len()
    );
    line += ".";
    if !decision.to_judge.is_empty() {
        let count = decision.to_judge.len();
        line += &format!(" {JUDGE_ADDED} ({count} {}).", if count == 1 { "figure" } else { "figures" });
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bootstrap::Interval;

    fn judged(set: &str, verdict: Verdict) -> Judged {
        let change = Interval { change: -1.0, low: -2.0, high: -0.5 };
        Judged { set: set.to_string(), check: &CHECKS[0], column: 0, change, verdict }
    }

    #[test]
    fn the_verdict_counts_failures_in_the_sets_named_apart_from_collections() {
        let failures = vec![judged("tune", Verdict::Fails), judged("tune-wir", Verdict::Fails)];
        let decision = Decision { gains: vec![], failures, to_judge: vec![], unchecked: vec![] };
        assert_eq!(
            verdict_line(&["tune"], &decision),
            "REJECTED by the checks: 0 better, 1 failing in the sets named and 1 in collections."
        );
    }

    #[test]
    fn the_verdict_keeps_a_change_better_somewhere_and_failing_nowhere() {
        let gains = vec![judged("tune", Verdict::Better)];
        let decision = Decision { gains, failures: vec![], to_judge: vec![], unchecked: vec![] };
        assert!(verdict_line(&["tune"], &decision).starts_with("KEPT"));
    }

    #[test]
    fn a_rise_in_doubtful_readings_leaves_the_verdict_to_a_judged_sample() {
        let (gains, to_judge) =
            (vec![judged("tune", Verdict::Better)], vec![judged("tune", Verdict::NeedsJudging)]);
        let decision = Decision { gains, failures: vec![], to_judge, unchecked: vec![] };
        let line = verdict_line(&["tune"], &decision);
        assert!(line.starts_with("NEEDS JUDGING"));
        assert!(line.ends_with("judge a sample of what was added (1 figure)."));
    }

    #[test]
    fn a_change_is_not_kept_while_a_check_could_not_be_made() {
        let gains = vec![judged("tune", Verdict::Better)];
        let decision = Decision { gains, failures: vec![], to_judge: vec![], unchecked: vec![&CHECKS[4]] };
        assert!(verdict_line(&["tune"], &decision).starts_with("NO VERDICT"));
    }

    #[test]
    fn a_failure_rejects_a_change_though_a_check_could_not_be_made() {
        let failures = vec![judged("tune", Verdict::Fails)];
        let decision = Decision { gains: vec![], failures, to_judge: vec![], unchecked: vec![&CHECKS[4]] };
        assert!(verdict_line(&["tune"], &decision).starts_with("REJECTED"));
    }

    #[test]
    fn every_check_has_a_short_name() {
        assert!(CHECKS.iter().chain(&ORDER_CHECKS).all(|check| short_name(check) != check.id));
    }

    #[test]
    fn a_figure_shows_its_values_before_and_after() {
        let values = Values { before: Some(vec![95.8]), after: vec![93.72], changes: None };
        assert_eq!(before_after(&values, 0, 2), "95.80 → 93.72");
    }
}
