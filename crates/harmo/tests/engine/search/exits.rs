use harmo::engine::layers::Layers;
use harmo::engine::model::ChordHypothesisId;
use harmo::engine::model::{Function, KeyHypothesisId, Reading};
use harmo::engine::moment::Moment;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::exits::*;
use harmo::engine::test_layers::{chord_layer_of, chord_segment, key_layer_of, slice_of};
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};

fn reading(root: &str) -> Reading {
    let key = Key::new(tpc_from_name("C").unwrap(), Mode::Major);
    Reading {
        chord: Chord::new(tpc_from_name(root).unwrap(), Quality::Major),
        function: Function::diatonic(key),
    }
}

/// Returns the position of the chord exit of each key exit, from a beam of two key hypotheses,
/// in C major and in G major, that read one G major chord hypothesis.
fn shared_chord_exits() -> Vec<usize> {
    let g_major = reading("G").chord;
    let in_g = Function::diatonic(Key::new(tpc_from_name("G").unwrap(), Mode::Major));
    let none = KeyHypothesisId::NONE;
    let mut layers = Layers {
        chord: chord_layer_of(&[chord_segment(g_major)], &[ChordHypothesisId::NONE]),
        key: key_layer_of(&[ChordHypothesisId::new(0); 2], &[reading("G").function, in_g], &[none; 2]),
        ..Layers::default()
    };
    let slices = vec![slice_of(0.0, &[]); 2];
    layers.remember(&slices);
    let moment = Moment { slices: &slices, index: 1, layers: &layers };
    let rules = RuleSet::new(vec![], &Default::default()).unwrap();
    let exits = Exits::of(&moment, &[KeyHypothesisId::new(0), KeyHypothesisId::new(1)], &[], &rules);
    exits.keys.iter().map(|exit| exit.chord_exit).collect()
}

#[test]
fn key_hypotheses_that_read_one_chord_hypothesis_share_its_exit() {
    assert_eq!(shared_chord_exits(), [0, 0]);
}
