use harmo::engine::ruleset::Overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::pitch::tpc_from_name;
use harmo::rules::default_rules;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::layer::producibility::*;
use harmo_bench::differences::producibility::Gap;

fn rules() -> RuleSet {
    RuleSet::new(default_rules(), &Overrides::new()).unwrap()
}

fn slice(names: &[&str]) -> Slice {
    let note = |(i, name): (usize, &&str)| SliceNote {
        voice: 1,
        tpc: tpc_from_name(name).unwrap(),
        midi: 60 + i as i32,
        attacked: true,
        onset_level: 0,
        part: 0,
        melody: false,
    };
    let notes = names.iter().enumerate().map(note).collect();
    Slice {
        start: 0.0,
        duration: 1.0,
        notes,
        measure: 0,
        metric_level: 0,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    }
}

/// A major chord on raised four in C major, which the key's vocabulary lacks.
fn sharp_four() -> Label {
    let root = tpc_from_name("F#").unwrap();
    Label::new(Key::parse("C", "major").unwrap(), None, Chord::new(root, Quality::Major), root)
}

#[test]
fn a_chord_outside_the_key_leaves_the_whole_label_unproducible() {
    let gaps = find_layer_gaps(&rules(), &sharp_four(), &[slice(&["F#", "A#", "C#"])]);
    assert_eq!(gaps.joint, Some(Gap::ChordNotInKey));
}

#[test]
fn a_chord_outside_the_key_can_still_be_produced_as_a_chord() {
    let gaps = find_layer_gaps(&rules(), &sharp_four(), &[slice(&["F#", "A#", "C#"])]);
    assert_eq!(gaps.chord, None);
}

#[test]
fn a_chord_missing_from_the_notes_is_not_proposed_as_a_chord() {
    let gaps = find_layer_gaps(&rules(), &sharp_four(), &[slice(&["C", "E"])]);
    assert_eq!(gaps.chord, Some(Gap::NotProposed));
}
