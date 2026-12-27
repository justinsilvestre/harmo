use harmo::engine::hypothesis::HypothesisId;
use harmo::engine::layers::Layers;
use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::again::{Differs, HeardAgain, Part};
use harmo::engine::search::decisions::SliceDecisions;
use harmo::engine::search::{Analysis, Config, analyze};
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};

const RECORDED: Config = Config {
    safety_stop: 0,
    record_holding: false,
    record_decisions: true,
    listener_order: harmo::engine::search::listener::order::Order::Proposed,
    texture_analysis: false,
};

fn heard(name: &str) -> (Vec<Slice>, RuleSet, Analysis) {
    let path = format!("../../tests/fixtures/{name}.musicxml");
    let slices = slice_score(&read_score(std::path::Path::new(&path)).unwrap());
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let analysis = analyze(&slices, &rules, &RECORDED);
    (slices, rules, analysis)
}

#[test]
fn a_slice_heard_again_gives_what_the_search_kept_and_dropped() {
    for name in ["cadence", "modulation", "tonicization"] {
        let (slices, rules, analysis) = heard(name);
        for index in (0..slices.len()).rev() {
            let again = HeardAgain::at((&analysis.layers, &slices), index, (&rules, &RECORDED));
            let again = again.unwrap_or_else(|differs| panic!("{name}: {differs}"));
            assert_eq!(SliceDecisions::again(&again), analysis.decisions[index]);
        }
    }
}

/// Hears a slice of the modulation again after what the search stored of it is changed.
fn after(change: impl Fn(&mut Layers, usize)) -> Option<Differs> {
    let (slices, rules, analysis) = heard("modulation");
    let mut layers = analysis.layers;
    let index = slices.len() - 1;
    let first = layers.key.slice_starts[index] as usize;
    change(&mut layers, first);
    HeardAgain::at((&layers, &slices), index, (&rules, &RECORDED)).err()
}

#[test]
fn a_slice_that_does_not_give_what_the_search_stored_is_an_error() {
    let what = |change: &dyn Fn(&mut Layers, usize)| after(change).map(|differs| differs.what);
    assert_eq!(what(&|_, _| ()), None);
    let parent = |layers: &mut Layers, first: usize| layers.key.hypotheses[first].parent = HypothesisId::NONE;
    assert_eq!(what(&parent), Some(Part::Reading));
    let chord = |layers: &mut Layers, first: usize| {
        let reads = layers.key.hypotheses[first].reads.0 as usize;
        layers.chord.hypotheses[reads].unit.members_heard ^= 1;
    };
    assert_eq!(what(&chord), Some(Part::Chord));
    let reasons = |layers: &mut Layers, first: usize| {
        let other = layers.reasons.iter().find(|why| **why != layers.reasons[first]);
        layers.reasons[first] = *other.expect("the search gives several reasons");
    };
    assert_eq!(what(&reasons), Some(Part::Reasons));
    let left = |layers: &mut Layers, _: usize| {
        layers.keys_heard.last_mut().expect("the search has heard a slice").by_all.settled.clear();
    };
    assert_eq!(what(&left), Some(Part::KeysHeard));
    let held = |layers: &mut Layers, _: usize| {
        layers.key.hypotheses.pop();
    };
    assert_eq!(what(&held), Some(Part::Count));
}
