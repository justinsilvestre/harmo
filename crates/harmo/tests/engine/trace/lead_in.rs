use harmo::engine::model::Reading;
use harmo::engine::moment::Moment;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::exits::Exits;
use harmo::engine::search::proposals::{LayerScores, Opening, ProposedChord};
use harmo::engine::search::{Config, analyze};
use harmo::engine::test_layers::i_v_i;
use harmo::engine::trace::lead_in::*;

/// For every slice of I–V–I where the best hypothesis opens a new segment, and every other hypothesis held
/// on the slice before, returns the sum of the rules' shares beside the difference of the two lead-ins as the
/// search scores them.
fn shares_beside_lead_ins() -> Vec<(f32, f32)> {
    let (slices, rules) =
        (i_v_i(), RuleSet::new(harmo::rules::default_rules(), &Default::default()).unwrap());
    let analysis = analyze(&slices, &rules, &Config::default());
    let layers = &analysis.layers;
    let mut pairs = Vec::new();
    for slice in 1..slices.len() {
        let opened = layers.key.ranking(slice).unwrap().get(0);
        let parent = layers.key.get(opened).previous;
        if layers.segment(opened).heard.start as usize != slice {
            continue;
        }
        let moment = Moment { slices: &slices, index: slice, layers };
        let chord = layers.chord_hypothesis_of(opened).unit;
        let proposed = [ProposedChord { chord: chord.chord, fit: 0.0, segment: chord }];
        let reading: Reading = layers.segment(opened).reading();
        let opening = Opening {
            reading,
            fit: LayerScores { chord: 0.0, key: 0.0 },
            chord_index: 0,
            bass: reading.chord.root,
            admitted: None,
        };
        for other in layers.key.ranking(slice - 1).unwrap().iter().filter(|&h| h != parent) {
            let exits = Exits::of(&moment, &[parent, other], &proposed, &rules);
            let lead_in = |position| exits.lead_in(position, &opening, &moment, &rules).score.total();
            let differences = trace_lead_in_difference(&analysis, &slices, &rules, (opened, other));
            pairs.push((differences.iter().map(|d| d.amount).sum(), lead_in(0) - lead_in(1)));
        }
    }
    pairs
}

#[test]
fn the_shares_add_up_to_the_difference_of_the_lead_ins() {
    let pairs = shares_beside_lead_ins();
    assert!(!pairs.is_empty() && pairs.iter().all(|(shares, gap)| (shares - gap).abs() < 0.02), "{pairs:?}");
}
