//! Prints the practical verdicts: how much of the music each reading has right,
//! right but written differently, as a defensible alternative, against a tendency, and unexplained.

use crate::practical::counts::{DELAYS, KindCounts, PracticalCounts, by_category};
use crate::practical::{CATEGORIES, Category, KINDS, Kind};
use crate::report::SetRecord;

/// The index into `DELAYS` of the delay that the other figures at the time use.
pub const STANDARD_DELAY: usize = 2;

/// Prints, for each set, the share of labelled frames in each category for the reading ranked first
/// at the end and at the time, and how much of the unexplained music has an expert's reading offered.
pub fn print_practical(sets: &[SetRecord]) {
    let columns: String = CATEGORIES.iter().map(|c| format!("{:>21}", c.name())).collect();
    println!(
        "\n{:<28} {:<34}{columns} {:>30}",
        "practical verdict (%)", "reading", "unexplained, expert's offered"
    );
    for set in sets {
        let Some(counts) = &set.practical else {
            continue;
        };
        for (reading, kinds) in rows(counts) {
            let offered = if reading == FINAL { unexplained_offered(counts) } else { String::new() };
            println!("{:<28} {reading:<34}{} {offered:>30}", set.name, shares(kinds, counts.frames));
        }
        let offered = format!("offered, best of {:.2}", mean_offered(counts));
        println!("{:<28} {offered:<34}{}", set.name, shares(&counts.offered_best, counts.frames));
        let alternatives: u64 = counts.alternatives.iter().sum();
        let row = shares(&counts.alternatives, alternatives);
        println!("{:<28} {:<34}{row}", set.name, "offered alternatives, of them");
        for category in &CATEGORIES[1..] {
            let name = format!("  {} by kind", category.name());
            println!("{:<28} {name:<34}{}", "", kinds_of(counts, *category));
        }
        if let Some(row) = peer_row(counts) {
            println!("{:<28} {:<34}{row}", "", "  second expert against the main");
        }
    }
}

const FINAL: &str = "first at the end";

/// The rows of a set: the reading ranked first at the end, the same against the main expert alone where that differs,
/// and the reading at the time at each delay.
fn rows(counts: &PracticalCounts) -> Vec<(String, &KindCounts)> {
    let mut rows = vec![(FINAL.to_string(), &counts.any)];
    if counts.main != counts.any {
        rows.push(("first at the end, main expert alone".to_string(), &counts.main));
    }
    for (delay, kinds) in DELAYS.iter().zip(&counts.at_time) {
        rows.push((format!("at the time, {delay} quarter notes on"), kinds));
    }
    rows
}

fn shares(kinds: &KindCounts, frames: u64) -> String {
    by_category(kinds).iter().map(|&count| format!("{:>21.1}", percent(count, frames))).collect()
}

/// Returns the row of the second expert's labels judged against the main expert's, where the set has them.
fn peer_row(counts: &PracticalCounts) -> Option<String> {
    (counts.peer_frames > 0).then(|| shares(&counts.peer, counts.peer_frames))
}

/// Returns the share of the unexplained frames of the reading ranked first at the end where an expert's reading is offered.
fn unexplained_offered(counts: &PracticalCounts) -> String {
    let unexplained = Category::Unexplained as usize;
    format!(
        "{:.1}",
        percent(by_category(&counts.offered)[unexplained], by_category(&counts.any)[unexplained])
    )
}

/// Lists the kinds of the category with the share of the music where the reading ranked first at the end is of each.
fn kinds_of(counts: &PracticalCounts, category: Category) -> String {
    let kinds = KINDS.iter().filter(|kind| kind.category() == category);
    let cell =
        |kind: Kind| format!("{} {:.1}", kind.name(), percent(counts.any[kind.index()], counts.frames));
    kinds.map(|&kind| cell(kind)).collect::<Vec<_>>().join(", ")
}

/// Returns the mean number of readings offered at a labelled frame.
pub fn mean_offered(counts: &PracticalCounts) -> f64 {
    if counts.frames == 0 { 0.0 } else { counts.offered_readings as f64 / counts.frames as f64 }
}

pub fn percent(part: u64, whole: u64) -> f64 {
    if whole == 0 { 0.0 } else { 100.0 * part as f64 / whole as f64 }
}
