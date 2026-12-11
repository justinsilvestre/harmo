//! Prints what later listening corrects and spoils on each set: the reading held at the moment
//! against the reading ranked first at the end, and the kinds of the frames that change between them.

use crate::differences::flows::{FlowTally, Flows};
use crate::differences::report_text::percent;
use crate::differences::summary::SetDifferences;
use std::collections::BTreeMap;

/// How many error kinds each list shows.
const KIND_LIMIT: usize = 10;

/// Prints the four flows for every set, counting as correct the main expert's label (right), and that label or one
/// written differently from it.
pub fn print_flows_overview(sets: &[SetDifferences]) {
    println!(
        "\nthe reading ranked first at the moment against the reading ranked first at the end (% of frames)"
    );
    let header = format!("{:>8} {:>8} {:>8} {:>8}", "both", "correct", "spoil", "neither");
    println!("{:<28} {:<28} {header}", "set", "counted as correct");
    for set in sets {
        for (measure, flows) in
            [("right", &set.flows.right), ("right or written differently", &set.flows.written_differently)]
        {
            println!("{:<28} {measure:<28} {}", set.name, flow_cells(flows, set.frames));
        }
    }
}

/// Prints the spoiled and the corrected frames of one set by error kind and by shape.
pub fn print_flow_kinds(set: &SetDifferences) {
    let FlowTally { spoiled_kinds, corrected_kinds, spoiled_shapes, corrected_shapes, .. } = &set.flows;
    let lists = [
        ("spoiled, by the error kind at the end", spoiled_kinds),
        ("spoiled, by how the reading at the end differs", spoiled_shapes),
        ("corrected, by the moment's error kind", corrected_kinds),
        ("corrected, by how the moment's reading differs", corrected_shapes),
    ];
    println!("\nwhat later listening spoils and corrects on {} (% of frames)", set.name);
    for (title, counts) in lists {
        println!("  {title}");
        for (name, frames) in largest(counts).into_iter().take(KIND_LIMIT) {
            println!("    {:>6.2}  {name}", percent(frames, set.frames));
        }
    }
}

fn flow_cells(flows: &Flows, frames: u64) -> String {
    let cells = [flows.both_right, flows.corrected, flows.spoiled, flows.both_wrong];
    cells.iter().map(|&count| format!("{:>8.2}", percent(count, frames))).collect::<Vec<_>>().join(" ")
}

/// Returns the entries of a tally, most frames first.
pub fn largest(counts: &BTreeMap<String, u64>) -> Vec<(&str, u64)> {
    let mut entries: Vec<(&str, u64)> =
        counts.iter().map(|(name, &frames)| (name.as_str(), frames)).collect();
    entries.sort_by_key(|&(_, frames)| std::cmp::Reverse(frames));
    entries
}
