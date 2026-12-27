use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::Analysis;
use harmo::engine::search::analyze;
use harmo::engine::test_layers::slice_of;
use harmo::offers::config::OfferConfig;
use harmo::offers::main_line::MainLine;
use harmo::output::held_starts::*;
use harmo::rules::default_rules;
use harmo::score::slicing::Slice;

/// The slices and analysis of A minor, C, D7, G, in which the listener first hears
/// a chord in a key that the main line gives up.
fn revised() -> (Vec<Slice>, Analysis) {
    let a_minor = [("A", 45), ("C", 64), ("E", 69)];
    let c = [("C", 48), ("E", 64), ("G", 67)];
    let d7 = [("D", 50), ("F#", 66), ("A", 69), ("C", 72)];
    let g = [("G", 43), ("B", 62), ("D", 67)];
    let chords: [&[(&str, i32)]; 4] = [&a_minor, &c, &d7, &g];
    let slices: Vec<Slice> = chords.iter().enumerate().map(|(i, chord)| slice_of(i as f64, chord)).collect();
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let analysis = analyze(&slices, &rules, &OfferConfig::default().engine);
    (slices, analysis)
}

#[test]
fn no_held_start_is_the_start_of_a_span_of_the_main_line() {
    let (slices, analysis) = revised();
    let line = MainLine::of(&analysis, &slices, &OfferConfig::default());
    let starts = held_start_slices(&line, &slices);
    assert!(starts.iter().all(|at| line.whole().iter().all(|chord| chord.span.slices.0 != *at)));
}

#[test]
fn every_start_of_a_held_segment_is_a_held_start_or_begins_a_span() {
    let (slices, analysis) = revised();
    let line = MainLine::of(&analysis, &slices, &OfferConfig::default());
    let starts = held_start_slices(&line, &slices);
    let known = |at: usize| starts.contains(&at) || line.whole().iter().any(|c| c.span.slices.0 == at);
    let mut held = (0..slices.len()).flat_map(|at| line.after(at));
    assert!(held.all(|chord| known(chord.span.slices.0)));
}
