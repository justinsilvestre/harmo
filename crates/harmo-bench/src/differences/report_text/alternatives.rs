//! Prints the alternatives offered by kind of difference from the first reading, and the moments misordered by
//! kind.

use crate::differences::alternative_kinds::{AlternativeTally, KindCounts};
use crate::differences::report_text::percent;
use crate::differences::summary::SetDifferences;

/// Kinds with fewer alternatives per moment than this, both unexplained and acceptable, and fewer moments
/// misordered than `SMALL_MISORDERED`, are merged into "other".
const SMALL_PER_MOMENT: f64 = 0.005;
const SMALL_MISORDERED: f64 = 0.001;
const OTHER: &str = "other";
const OVERVIEW_KINDS: usize = 3;

/// Prints, for each set, the kinds with the most unexplained alternatives per moment and the most moments misordered.
pub fn print_alternatives_overview(sets: &[SetDifferences]) {
    println!(
        "\nlargest kinds of unexplained alternatives per moment, and of moments misordered (% of frames), by set"
    );
    for set in sets {
        let tally = &set.alternatives;
        let mut kinds: Vec<_> = tally.kinds.iter().collect();
        kinds.sort_by_key(|(_, k)| std::cmp::Reverse(k.unexplained()));
        let per_moment = |n: u64| n as f64 / tally.frames.max(1) as f64;
        let unexplained: Vec<String> = kinds
            .iter()
            .take(OVERVIEW_KINDS)
            .map(|(n, k)| format!("{n} {:.3}", per_moment(k.unexplained())))
            .collect();
        kinds.sort_by_key(|(_, k)| std::cmp::Reverse(k.misordered));
        let misordered: Vec<String> = kinds
            .iter()
            .take(2)
            .map(|(n, k)| format!("{n} {:.2}", percent(k.misordered, tally.frames)))
            .collect();
        println!("{:<28} {}  |  misordered: {}", set.name, unexplained.join(" · "), misordered.join(" · "));
    }
}

/// Prints a set's alternatives by kind, most unexplained per moment first, with a row for all kinds together.
pub fn print_alternative_kinds(set: &SetDifferences) {
    let tally = &set.alternatives;
    println!(
        "\n== {}: alternatives by how they differ from the first reading offered (per moment, {} moments) ==",
        set.name, tally.frames
    );
    println!(
        "  {:<46} {:>11} {:>10} {:>7} {:>11} {:>10} {:>11} {:>11} {:>11}",
        "kind",
        "unexplained",
        "acceptable",
        "right",
        "written dif",
        "defensible",
        "key unexpl",
        "chord unexp",
        "misordered%"
    );
    for (name, counts) in table_rows(tally) {
        print_row(&name, &counts, tally.frames);
    }
    print_row("all", &tally.total(), tally.frames);
}

fn print_row(name: &str, counts: &KindCounts, frames: u64) {
    let per_moment = |n: u64| n as f64 / frames.max(1) as f64;
    let [right, rewritten, defensible, _, _] = counts.whole.map(per_moment);
    println!(
        "  {name:<46} {:>11.4} {:>10.4} {right:>7.4} {rewritten:>11.4} {defensible:>10.4} {:>11.4} {:>11.4} {:>11.2}",
        per_moment(counts.unexplained()),
        per_moment(counts.acceptable()),
        per_moment(counts.key_unexplained),
        per_moment(counts.chord_unexplained),
        percent(counts.misordered, frames)
    );
}

/// Returns the kinds, most unexplained alternatives first, with the small ones merged into a last row, "other".
pub fn table_rows(tally: &AlternativeTally) -> Vec<(String, KindCounts)> {
    let frames = tally.frames.max(1) as f64;
    let is_small = |k: &KindCounts| {
        let per_moment = |n: u64| n as f64 / frames;
        per_moment(k.unexplained().max(k.acceptable())) < SMALL_PER_MOMENT
            && per_moment(k.misordered) < SMALL_MISORDERED
    };
    let mut rows: Vec<(String, KindCounts)> = Vec::new();
    let mut other = KindCounts::default();
    for (name, counts) in &tally.kinds {
        match is_small(counts) {
            true => other.merge(counts),
            false => rows.push((name.clone(), counts.clone())),
        }
    }
    rows.sort_by_key(|(_, k)| std::cmp::Reverse(k.unexplained()));
    if other != KindCounts::default() {
        rows.push((OTHER.to_string(), other));
    }
    rows
}
