//! Prints the missed chords of each set (see `missed_chord`):
//! how many there are, and whether the chord is offered under them.

pub mod meter;

use crate::differences::missed_chord::tally::{MissedSide, MissedTally};
use crate::differences::report_text::percent;
use crate::differences::summary::SetDifferences;
use meter::print_missed_by_level;

/// How many error kinds each line names.
const KINDS_SHOWN: usize = 6;

/// Prints one line per set: missed chords, their frames, and their lengths.
pub fn print_missed_overview(sets: &[SetDifferences]) {
    println!(
        "\nmissed chords where the analysts agree: the analyst's root changes and the first-ranked reading's does not \
         within a sixteenth (chords by length: up to an eighth, a quarter, a half note, longer)"
    );
    println!(
        "{:<28} {:>7} {:>8} {:>6} {:>9} {:>6} {:>6} {:>6} {:>6}",
        "set", "chords", "frames", "%", "key right", "8th", "4th", "half", "longer"
    );
    for set in sets {
        let total = set.missed_chords.total();
        let lengths: String =
            total.lengths.iter().map(|&n| format!(" {:>6.1}", percent(n, total.chords))).collect();
        println!(
            "{:<28} {:>7} {:>8} {:>6.1} {:>9.1}{lengths}",
            set.name,
            total.chords,
            total.frames,
            percent(total.frames, set.frames),
            percent(set.missed_chords.key_right.frames, total.frames),
        );
    }
}

/// Prints, for one set, whether the chord is offered under its missed chords, with the key right and wrong.
pub fn print_missed_detail(set: &SetDifferences) {
    let missed: &MissedTally = &set.missed_chords;
    println!(
        "\nmissed chords ({:.1}% of frames; % of their frames unless stated)",
        percent(missed.total().frames, set.frames)
    );
    for (name, side) in
        [("all", &missed.total()), ("key right", &missed.key_right), ("key wrong", &missed.key_wrong)]
    {
        println!("  {name}: {} chords, {} frames", side.chords, side.frames);
        print_side(side);
    }
    print_missed_by_level(missed, print_side);
}

fn print_side(side: &MissedSide) {
    let frames = side.frames;
    let kinds = side.kinds.iter().map(|(name, n)| (name, percent(*n, frames)));
    println!("    error kinds kept: {}", largest(kinds, |share| format!("{share:.1}"), KINDS_SHOWN));
    println!("    chord offered by layer {:.1}", percent(side.offered, frames));
}

/// Names the entries with the largest values in magnitude, largest first, each with `format` of its value.
fn largest<'a>(
    values: impl Iterator<Item = (&'a String, f64)>,
    format: fn(f64) -> String,
    count: usize,
) -> String {
    let mut entries: Vec<(&String, f64)> = values.collect();
    entries.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    let named: Vec<String> =
        entries.iter().take(count).map(|(name, value)| format!("{name} {}", format(*value))).collect();
    named.join(" · ")
}
