//! Prints the split of key errors: each kind of key difference, how much of it is labelling practice
//! and how much error, the key areas without a tonic, and the longest runs of error.

use crate::differences::key::split::KEY_SPLIT_KINDS;
use crate::differences::key::split::tally::{PIVOT_REACH, SplitCounts};
use crate::differences::report_text::percent;
use crate::differences::summary::SetDifferences;

/// Prints, for every set, the share of frames with the key wrong, the part that is practice,
/// and the part that is error in each kind.
pub fn print_key_split_overview(sets: &[SetDifferences]) {
    println!(
        "\nkey errors split by kind: error part (the key neither right nor written differently, and the chord not the expert's), % of frames"
    );
    let columns: String = KEY_SPLIT_KINDS.iter().map(|k| format!("{:>9}", k.short_name())).collect();
    println!("{:<28} {:>7} {:>8} {:>6}{columns}", "set", "key", "practice", "error");
    for set in sets {
        let total = totals(set);
        let errors: String = KEY_SPLIT_KINDS
            .iter()
            .map(|k| format!("{:>9.2}", percent(counts(set, k.name()).error, set.frames)))
            .collect();
        let practice = total.frames - total.error;
        println!(
            "{:<28} {:>7.1} {:>8.1} {:>6.1}{errors}",
            set.name,
            percent(total.frames, set.frames),
            percent(practice, set.frames),
            percent(total.error, set.frames)
        );
    }
}

/// Prints each kind's frames, practice and error on one set, the key areas without a tonic,
/// and the longest runs of error in each kind.
pub fn print_key_split(set: &SetDifferences) {
    println!(
        "\nkey errors split by kind, in order of precedence (% of the set's frames; pivot reach {PIVOT_REACH} quarter notes)"
    );
    println!(
        "  {:<30} {:>8} {:>6} {:>32} {:>8} {:>8} {:>6}",
        "kind", "frames", "%", "key right or written differently", "chord", "error", "%"
    );
    for kind in KEY_SPLIT_KINDS {
        let c = counts(set, kind.name());
        println!(
            "  {:<30} {:>8} {:>6.2} {:>32} {:>8} {:>8} {:>6.2}",
            kind.label(),
            c.frames,
            percent(c.frames, set.frames),
            c.key_credited,
            c.same_chord,
            c.error,
            percent(c.error, set.frames)
        );
    }
    let f = &set.key_split.footing;
    println!(
        "  key areas of the reading ranked first: {} without a tonic, {:.2}% of frames, key right {:.1}%; {} with one, key right {:.1}%",
        f.areas_without_tonic,
        percent(f.frames_without_tonic, set.frames),
        percent(f.right_without_tonic, f.frames_without_tonic),
        f.areas_with_tonic,
        percent(f.right_with_tonic, f.frames_with_tonic)
    );
    print_error_detail(set);
    for kind in KEY_SPLIT_KINDS {
        for e in &counts(set, kind.name()).examples {
            println!(
                "    {}: {:>5} {} m. {}: {} | engine {}",
                kind.label(),
                e.frames,
                e.piece,
                e.measure,
                e.expert,
                e.engine
            );
        }
    }
}

/// Prints, for each kind with error frames, how many share the expert's root and the key relations most frequent.
fn print_error_detail(set: &SetDifferences) {
    for kind in KEY_SPLIT_KINDS {
        let c = counts(set, kind.name());
        if c.error == 0 {
            continue;
        }
        let mut relations: Vec<(&String, &u64)> = c.error_relations.iter().collect();
        relations.sort_by_key(|(_, frames)| std::cmp::Reverse(**frames));
        let top: Vec<String> = relations
            .iter()
            .take(6)
            .map(|(name, f)| format!("{name} {:.2}", percent(**f, set.frames)))
            .collect();
        println!(
            "  {} error: same root {:.2}%; by key relation: {}",
            kind.label(),
            percent(c.error_same_root, set.frames),
            top.join(" · ")
        );
    }
}

fn counts(set: &SetDifferences, name: &str) -> SplitCounts {
    set.key_split.kind(name)
}

fn totals(set: &SetDifferences) -> SplitCounts {
    set.key_split.total()
}
