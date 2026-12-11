//! Prints a compact text report of set differences.

pub mod alternatives;
pub mod detail;
pub mod disagreements;
pub mod flows;
pub mod key_split;
pub mod lines;
pub mod missed;
pub mod offered;
pub mod surface;

use super::key::dependence::ChordLayerCounts;
use super::summary::SetDifferences;
use crate::equivalence::EQUIVALENCES;
use detail::print_detail;
use flows::{print_flow_kinds, print_flows_overview};
use key_split::{print_key_split, print_key_split_overview};
use lines::{print_lines, print_lines_overview};
use missed::print_missed_overview;
use surface::{print_hard_runs, print_surface_kinds, print_surface_overview};

/// Error groups in the order of the overview table, with their column names.
pub const GROUPS: [(&str, &str); 9] = [
    ("key", "key"),
    ("root", "root"),
    ("quality", "quality"),
    ("inversion", "inversion"),
    ("function", "function"),
    ("unproducible", "unproducible"),
    ("timing", "timing"),
    ("disagreement", "experts differ"),
    ("no reading", "no reading"),
];

/// Prints an overview of every set, then the details of each set that is not a subset of another.
pub fn print_report(sets: &[SetDifferences]) {
    print_overview(sets);
    for set in sets.iter().filter(|s| !is_subset(&s.name, sets)) {
        print_detail(set);
        print_surface_kinds(set);
        print_key_split(set);
        print_lines(set);
        print_flow_kinds(set);
    }
    print_surface_overview(sets);
    print_key_split_overview(sets);
    print_flows_overview(sets);
    sets.iter().for_each(print_hard_runs);
}

fn print_overview(sets: &[SetDifferences]) {
    println!(
        "\nframes lost, by group (% of frames; right: the reading ranked first at the end is the main expert's label)"
    );
    let columns: String = GROUPS.iter().map(|(_, short)| format!("{short:>15}")).collect();
    println!("{:<28} {:>8} {:>6} {:>28}{columns}", "set", "frames", "right", "right or written differently");
    for set in sets {
        let shares: String =
            GROUPS.iter().map(|(group, _)| format!("{:>15.1}", group_share(set, group))).collect();
        let (right, rewritten) = (percent(set.correct, set.frames), percent(set.equivalent, set.frames));
        println!("{:<28} {:>8} {right:>6.1} {rewritten:>28.1}{shares}", set.name, set.frames);
    }
    print_credits(sets);
    println!("\nlargest kinds by set (% of frames)");
    for set in sets {
        let top: Vec<String> = set
            .kinds
            .iter()
            .take(4)
            .map(|(name, k)| format!("{name} {:.1}", percent(k.frames, set.frames)))
            .collect();
        println!("{:<28} {}", set.name, top.join(" · "));
    }
    print_key_dependence(sets);
    print_lines_overview(sets);
    print_missed_overview(sets);
}

fn print_credits(sets: &[SetDifferences]) {
    println!("\nframes written differently from the main expert's label, by equivalence (% of frames)");
    let columns: String = EQUIVALENCES.iter().map(|e| format!("{:>9}", e.name())).collect();
    println!("{:<28}{columns}", "set");
    for set in sets {
        let credited = |name: &str| set.credits.get(name).copied().unwrap_or(0);
        let shares: String = EQUIVALENCES
            .iter()
            .map(|e| format!("{:>9.1}", percent(credited(e.name()), set.frames)))
            .collect();
        println!("{:<28}{shares}", set.name);
    }
}

fn print_key_dependence(sets: &[SetDifferences]) {
    println!(
        "\nchord layer with the key right and wrong (% of frames; last column: % of chord-wrong frames with the key right)"
    );
    println!("{:<29}{:<47}key wrong", "", "key right");
    let side = format!("{:>8} {:>8} {:>9} {:>6} {:>6}", "frames", "quality", "inversion", "root", "chord");
    println!("{:<28} {side}  {side} {:>8}", "set", "share");
    for set in sets {
        let counts = &set.key_dependence;
        let (right, wrong) = (format_layer(&counts.key_right), format_layer(&counts.key_wrong));
        let share = 100.0 * counts.chord_wrong_key_right_share();
        println!("{:<28} {right}  {wrong} {share:>8.1}", set.name);
    }
}

fn format_layer(counts: &ChordLayerCounts) -> String {
    let rate = |part: u64| percent(part, counts.frames);
    format!(
        "{:>8} {:>8.1} {:>9.1} {:>6.1} {:>6.1}",
        counts.frames,
        rate(counts.quality),
        rate(counts.inversion),
        rate(counts.root),
        rate(counts.chord)
    )
}

fn group_share(set: &SetDifferences, group: &str) -> f64 {
    let frames = set.groups.iter().find(|(name, _)| name == group).map_or(0, |(_, frames)| *frames);
    percent(frames, set.frames)
}

/// Reports whether the set is a per-corpus subset of another listed set, such as "tune-wir" of "tune".
pub fn is_subset(name: &str, sets: &[SetDifferences]) -> bool {
    sets.iter().any(|s| name.strip_prefix(s.name.as_str()).is_some_and(|rest| rest.starts_with('-')))
}

pub fn percent(part: u64, whole: u64) -> f64 {
    if whole == 0 { 0.0 } else { 100.0 * part as f64 / whole as f64 }
}
