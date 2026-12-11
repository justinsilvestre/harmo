//! Prints the disagreement table: for each class,
//! how often the engine matches or offers the analysts' readings on the class's layer,
//! and why missing readings are missing.

use crate::differences::report_text::percent;
use crate::differences::tally::class::ClassTally;

pub fn print_disagreements(classes: &[(String, ClassTally)]) {
    let frames: u64 = classes.iter().map(|(_, c)| c.frames).sum();
    if frames == 0 {
        return;
    }
    println!(
        "\ndisagreements ({frames} frames, per pair of analysts): % of the class's frames, then missing readings by reason\n  \
         (both offered and missing readings judged on the class's layer: key, chord or the joint list of whole readings;\n  \
         below: rank among the layer's distinct readings in the beam, shortfall from the best;\n  \
         not in the beam: last holders pruned by beam width, by the limit on chord hypotheses,\n  \
         mean quarter notes after the frame at which those were pruned, cut at proposal, never held)"
    );
    println!(
        "  {:<32} {:<10} {:>7} {:>22} {:>6} | {:>12} {:>20} | {:>6} {:>8} {:>5} {:>6} {:>6}",
        "class",
        "layer",
        "frames",
        "first is either expert's",
        "both",
        "unproducible",
        "below (rank, gap)",
        "width",
        "chords",
        "after",
        "cut",
        "never"
    );
    let mut total = ClassTally::default();
    for (name, class) in classes {
        print_class((name, &class.layer), class);
        total.merge(class);
    }
    print_class(("all", ""), &total);
}

fn print_class((name, layer): (&str, &str), class: &ClassTally) {
    let below = class.missing_below_cutoff.max(1) as f64;
    println!(
        "  {name:<32} {layer:<10} {:>7} {:>22.1} {:>6.1} | {:>12} {:>7} ({:>4.1}, {:>4.1}) | {:>6} {:>8} {:>5.1} {:>6} {:>6}",
        class.frames,
        percent(class.top_matches_either, class.frames),
        percent(class.both_offered, class.frames),
        class.missing_unproducible,
        class.missing_below_cutoff,
        class.below_cutoff_rank as f64 / below,
        class.below_cutoff_gap / below,
        class.missing_cut_by_width,
        class.missing_cut_by_chord_hypotheses,
        class.mean_pruned_after(),
        class.missing_cut_at_proposal,
        class.missing_never_held
    );
}
