//! Prints the differences of the readings offered from the experts: the best of them at each frame, the error kinds where none is
//! acceptable, and the alternatives by kind of difference.

use crate::differences::report_text::alternatives::{print_alternative_kinds, print_alternatives_overview};
use crate::differences::report_text::detail::{common_pairs, format_example};
use crate::differences::report_text::{GROUPS, is_subset, percent};
use crate::differences::summary::SetDifferences;
use crate::judging_point::JudgingPoint;
use crate::practical::CATEGORIES;

const KINDS_WITH_EXAMPLES: usize = 6;
const EXAMPLES_PER_KIND: usize = 2;

/// Prints an overview of every set, then the details of each set that is not a subset of another,
/// judged at `EvalConfig::judged_at`, with up to `places` places drawn at random from each kind of frame where nothing acceptable is offered.
pub fn print_offered_report(sets: &[SetDifferences], settled_lag: f64, places: usize) {
    print_best_overview(sets, settled_lag);
    print_alternatives_overview(sets);
    for set in sets.iter().filter(|s| !is_subset(&s.name, sets)) {
        print_unacceptable_kinds(set);
        if places > 0 {
            print_drawn_places(set, places);
        }
        print_alternative_kinds(set);
    }
}

fn print_best_overview(sets: &[SetDifferences], settled_lag: f64) {
    println!("\nbest reading offered (% of frames), and the frames with none acceptable by group");
    for point in JudgingPoint::ALL {
        println!("\njudged {}", point.text(settled_lag));
        print_best_table(sets, point);
    }
    if let Some(set) = sets.first() {
        println!("\nthe rest of this report is judged {}", set.judged_at.text(settled_lag));
    }
}

fn print_best_table(sets: &[SetDifferences], point: JudgingPoint) {
    let categories: String = CATEGORIES.iter().map(|c| format!("{:>21}", c.name())).collect();
    let groups: String = GROUPS.iter().map(|(_, short)| format!("{short:>15}")).collect();
    println!("{:<28} {:>8}{categories}{groups}", "set", "frames");
    for set in sets {
        let best = set.best_offered.at(point);
        let shares: String =
            best.best.iter().map(|n| format!("{:>21.1}", percent(*n, best.frames))).collect();
        let group_share = |group: &str| {
            let frames: u64 = best.kinds.values().filter(|k| k.group == group).map(|k| k.frames).sum();
            format!("{:>15.1}", percent(frames, best.frames))
        };
        let groups: String = GROUPS.iter().map(|(group, _)| group_share(group)).collect();
        println!("{:<28} {:>8}{shares}{groups}", set.name, best.frames);
    }
}

fn print_unacceptable_kinds(set: &SetDifferences) {
    let best = set.best_offered.at(set.judged_at);
    println!(
        "\n== {}: frames with no acceptable reading offered ({:.1}% of {} frames), \
         by error kind of the first reading offered (% of all frames) ==",
        set.name,
        percent(best.unacceptable(), best.frames),
        best.frames
    );
    let mut kinds: Vec<_> = best.kinds.iter().collect();
    kinds.sort_by_key(|(_, kind)| std::cmp::Reverse(kind.frames));
    for (name, kind) in &kinds {
        let share = percent(kind.frames, best.frames);
        println!("  {name:<58} {share:>5.1} {:>8}{}", kind.frames, common_pairs(kind));
    }
    println!("examples (piece m<measure> frames: expert / first reading offered)");
    for (name, kind) in kinds.iter().filter(|(_, k)| k.group != "disagreement").take(KINDS_WITH_EXAMPLES) {
        println!("  {name}");
        kind.examples.iter().take(EXAMPLES_PER_KIND).for_each(|e| println!("    {}", format_example(e)));
    }
}

/// Prints, for each kind where the experts agree, up to `count` of its places drawn at random.
fn print_drawn_places(set: &SetDifferences, count: usize) {
    println!(
        "\n{}: places drawn at random from each kind, each with a chance in proportion to its frames \
         (piece MEASURE.BEAT frames: expert / first reading offered)",
        set.name
    );
    let best = set.best_offered.at(set.judged_at);
    let mut kinds: Vec<_> = best.kinds.iter().filter(|(_, k)| k.group != "disagreement").collect();
    kinds.sort_by_key(|(_, kind)| std::cmp::Reverse(kind.frames));
    for (name, kind) in kinds {
        println!("  {name}");
        for place in kind.places.iter().take(count) {
            let (piece, at, frames) = (&place.piece, &place.at, place.frames);
            println!("    {piece} {at} {frames}: {} / {}", place.expert, place.engine);
        }
    }
}
