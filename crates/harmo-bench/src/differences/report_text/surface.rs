//! Prints the surface split of each set: accuracy and analyst agreement by class,
//! error kinds by class, and the longest root errors in the hard class where the analysts agree.

use crate::differences::report_text::percent;
use crate::differences::summary::SetDifferences;
use crate::surface::counts::{ClassCounts, REPORTED_CLASSES};

/// Prints, for every set, each class's share of labelled frames, the first-ranked reading's root, chord and
/// full accuracy in it and, on pieces with two analyses, how often the analysts agree on the root
/// and the chord and how often the reading ranked first at the end has the root and chord they agree on.
pub fn print_surface_overview(sets: &[SetDifferences]) {
    println!("\nsurface split: whether the notes under the main analyst's label spell its chord (%)");
    println!(
        "{:<38} {:>6} {:>6} {:>6} {:>6}  {:>8} {:>6} {:>6} {:>8} {:>8}",
        "set, class", "share", "root", "chord", "right", "2 anal.", "agr rt", "agr ch", "cons rt", "cons ch"
    );
    for set in sets {
        let counts = &set.surface.counts;
        println!("{} ({} labelled frames)", set.name, counts.labelled());
        for (class, name) in REPORTED_CLASSES {
            println!("  {name:<36} {}", class_cells(&counts.reported(class), counts.labelled()));
        }
    }
}

fn class_cells(c: &ClassCounts, labelled: u64) -> String {
    let own = format!(
        "{:>6.1} {:>6.1} {:>6.1} {:>6.1}",
        percent(c.frames, labelled),
        percent(c.root, c.frames),
        percent(c.chord, c.frames),
        percent(c.full, c.frames)
    );
    if c.paired == 0 {
        return own;
    }
    format!(
        "{own}  {:>8} {:>6.1} {:>6.1} {:>8.1} {:>8.1}",
        c.paired,
        percent(c.agree_root, c.paired),
        percent(c.agree_chord, c.paired),
        percent(c.consensus_root, c.agree_root),
        percent(c.consensus_chord, c.agree_chord)
    )
}

/// Prints the frames of each error kind in the clear and hard classes, most frames first.
pub fn print_surface_kinds(set: &SetDifferences) {
    println!("\nerror kinds in the clear and hard classes of the surface split (% of the class's frames)");
    let counts = &set.surface.counts;
    let (clear, hard) = (counts.clear.frames, counts.hard().frames);
    let mut kinds: Vec<(&String, &[u64; 2])> = set.surface.kinds.iter().collect();
    kinds.sort_by_key(|(_, frames)| std::cmp::Reverse(frames[0] + frames[1]));
    println!("  {:<58} {:>8} {:>6} {:>8} {:>6}", "kind", "clear", "%", "hard", "%");
    for (name, [in_clear, in_hard]) in kinds {
        println!(
            "  {name:<58} {in_clear:>8} {:>6.1} {in_hard:>8} {:>6.1}",
            percent(*in_clear, clear),
            percent(*in_hard, hard)
        );
    }
}

/// Prints the longest runs of hard frames where both analysts agree on the root and the reading ranked first at the end does not.
pub fn print_hard_runs(set: &SetDifferences) {
    if set.surface.runs.is_empty() {
        return;
    }
    println!(
        "\n{}: longest wrong-root runs in the hard class where both analysts agree on the root\n  (frames, piece, measures, main | second analyst, engine (frames), sounding pitches in quarters)",
        set.name
    );
    for run in &set.surface.runs {
        println!(
            "  {:>5} {} m. {}: {} | {}; engine {}; sounding {}",
            run.frames, run.piece, run.measures, run.main, run.second, run.engine, run.sounding
        );
    }
}
