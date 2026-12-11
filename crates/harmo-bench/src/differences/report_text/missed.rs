//! Prints the missed chords of each set (see `missed_chord`):
//! how many there are, and what the beam holds of the analyst's chord under them.

pub mod meter;

use crate::differences::missed_chord::counts::{AbsenceTally, EvidenceTally, HoldTally, RankTally};
use crate::differences::missed_chord::tally::{MissedSide, MissedTally};
use crate::differences::report_text::percent;
use crate::differences::summary::SetDifferences;
use meter::print_missed_by_level;

/// How many error kinds and rules each line names.
const KINDS_SHOWN: usize = 6;
const RULES_SHOWN: usize = 8;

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

/// Prints, for one set, what the beam holds under its missed chords, with the key right and wrong.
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
    println!("    offer beam: {}", format_hold(&side.offer, frames));
    println!("      chord offered by layer {:.1}", percent(side.offered, frames));
    println!("      chord missing: {}", format_absence(&side.absent, frames));
    println!("    own slice's beam: {}", format_hold(&side.own, frames));
    print_evidence(&side.evidence);
}

fn format_hold(hold: &HoldTally, frames: u64) -> String {
    format!(
        "chord {}; root {}; boundary at the onset {:.1}",
        format_rank(&hold.chord, frames),
        format_rank(&hold.root, frames),
        percent(hold.chord_boundary, frames)
    )
}

fn format_rank(rank: &RankTally, frames: u64) -> String {
    let behind = rank.behind.max(1) as f64;
    format!(
        "leads {:.1}, behind {:.1} (rank {:.1}, shortfall {:.2}), absent {:.1}",
        percent(rank.leads, frames),
        percent(rank.behind, frames),
        rank.behind_rank as f64 / behind,
        rank.behind_shortfall / behind,
        percent(frames - rank.leads - rank.behind, frames)
    )
}

fn format_absence(absent: &AbsenceTally, frames: u64) -> String {
    format!(
        "unproducible {:.1}, cut by width {:.1}, by chord hypotheses {:.1}, at proposal {:.1}, never held {:.1}",
        percent(absent.unproducible, frames),
        percent(absent.cut_by_width, frames),
        percent(absent.cut_by_chord_hypotheses, frames),
        percent(absent.cut_at_proposal, frames),
        percent(absent.never_held, frames)
    )
}

fn print_evidence(evidence: &EvidenceTally) {
    let count = evidence.frames.max(1) as f64;
    println!(
        "    rules holding the chord behind in the offer beam ({} frames, mean gap {:.2}; mean share per frame, + favours the reading ranked first)",
        evidence.frames,
        evidence.gap / count
    );
    for (layer, sums) in [("chord", &evidence.chord_rules), ("key", &evidence.key_rules)] {
        let total: f64 = sums.values().sum();
        let named = largest(
            sums.iter().map(|(rule, sum)| (rule, sum / count)),
            |mean| format!("{mean:+.2}"),
            RULES_SHOWN,
        );
        println!("      {layer} layer {:+.2}: {named}", total / count);
    }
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
