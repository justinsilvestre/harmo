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
         held: a hypothesis held when the readings are offered holds the reading; never held: none does)"
    );
    println!(
        "  {:<32} {:<10} {:>7} {:>22} {:>6} | {:>12} {:>6} {:>6}",
        "class", "layer", "frames", "first is either expert's", "both", "unproducible", "held", "never"
    );
    let mut total = ClassTally::default();
    for (name, class) in classes {
        print_class((name, &class.layer), class);
        total.merge(class);
    }
    print_class(("all", ""), &total);
}

fn print_class((name, layer): (&str, &str), class: &ClassTally) {
    println!(
        "  {name:<32} {layer:<10} {:>7} {:>22.1} {:>6.1} | {:>12} {:>6} {:>6}",
        class.frames,
        percent(class.top_matches_either, class.frames),
        percent(class.both_offered, class.frames),
        class.missing_unproducible,
        class.missing_held,
        class.missing_never_held
    );
}
