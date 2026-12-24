use harmo::engine::model::KeyHypothesisId;
use harmo::offers::offered::key_changes::{OfferedKeyChange, Turn};
use harmo::score::slicing::Slice;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_bench::key_changes::{KeyChangeCounts, count_key_changes};

const C: Key = Key { tonic: 0, mode: Mode::Major };
const G: Key = Key { tonic: 1, mode: Mode::Major };

/// Ten bars of a whole note each.
fn slices() -> Vec<Slice> {
    let slice = |index: usize| Slice {
        start: index as f64 * 4.0,
        duration: 4.0,
        notes: vec![],
        measure: index,
        metric_level: 4,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    (0..10).map(slice).collect()
}

/// An expert's frames, in C up to bar 5 and in G from there on.
fn to_g_in_bar_five() -> Vec<Option<Label>> {
    let label = |key: Key| Some(Label::new(key, None, Chord::new(key.tonic, Quality::Major), key.tonic));
    (0..320).map(|frame| label(if frame < 160 { C } else { G })).collect()
}

fn counted(from: Key, to: Key, (first, last): (usize, usize)) -> KeyChangeCounts {
    let none = KeyHypothesisId::NONE;
    let turn = Turn { from, to, at: first, together: vec![], hearers: vec![], through: (none, none) };
    count_key_changes(&[OfferedKeyChange { first, last, turn }], &slices(), &[&to_g_in_bar_five()])
}

#[test]
fn a_change_offered_where_the_expert_begins_the_new_key_is_met() {
    assert_eq!(counted(C, G, (4, 6)).labels_offered, 1);
}

#[test]
fn a_change_offered_elsewhere_is_not_met() {
    assert_eq!(counted(C, G, (7, 7)).labels_offered, 0);
}

#[test]
fn a_change_between_other_keys_is_not_met() {
    assert_eq!(counted(G, C, (5, 5)).matched, 0);
}

/// The range of two bars, with a quarter note either way, covers 10 of the 40 quarter notes.
#[test]
fn a_longer_range_is_met_more_often_by_chance() {
    assert!((counted(C, G, (4, 6)).by_chance - 0.25).abs() < 1e-3);
}
