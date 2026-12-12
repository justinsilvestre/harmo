use harmo::engine::model::{Category, KeyHypothesisId, KeySegment};
use harmo::engine::model::{Function, Reading};
use harmo::engine::test_layers::key_segment;
use harmo::offers::key_status::*;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};

fn key(name: &str) -> Key {
    Key::new(tpc_from_name(name).unwrap(), Mode::Major)
}

fn segment(root: &str, function: Function) -> KeySegment {
    let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
    key_segment(Reading { chord, function })
}

fn applied(in_key: &str, target: &str) -> Function {
    Function { tonicized: Some(key(target)), category: Category::Applied, ..Function::diatonic(key(in_key)) }
}

#[test]
fn an_applied_dominant_against_the_dominant_of_its_target_is_a_question_of_scope() {
    let rivalry = key_rivalry(&segment("D", applied("C", "G")), &segment("D", Function::diatonic(key("G"))));
    assert_eq!(rivalry, KeyRivalry::Scope);
}

#[test]
fn a_chord_diatonic_in_both_keys_is_a_common_chord() {
    let rivalry =
        key_rivalry(&segment("C", Function::diatonic(key("C"))), &segment("C", Function::diatonic(key("G"))));
    assert_eq!(rivalry, KeyRivalry::CommonChord);
}

#[test]
fn a_chord_applied_from_both_keys_is_another_same_chord_rivalry() {
    let rivalry = key_rivalry(&segment("A", applied("C", "D")), &segment("A", applied("G", "D")));
    assert_eq!(rivalry, KeyRivalry::SameChord);
}

#[test]
fn different_chords_are_a_different_chord_rivalry() {
    let rivalry =
        key_rivalry(&segment("C", Function::diatonic(key("C"))), &segment("G", Function::diatonic(key("G"))));
    assert_eq!(rivalry, KeyRivalry::DifferentChord);
}

#[test]
fn a_status_is_open_when_its_rival_lies_within_the_margin() {
    let status = KeyStatus {
        leader: KeyHypothesisId::new(0),
        rival: Some(KeyRival { hypothesis: KeyHypothesisId::new(1), gap: 0.5, reading: None }),
        open_by_states: None,
    };
    assert!(status.is_open(1.0));
}

#[test]
fn a_status_without_a_rival_is_settled() {
    let status = KeyStatus { leader: KeyHypothesisId::new(0), rival: None, open_by_states: None };
    assert!(!status.is_open(1.0));
}

#[test]
fn a_status_open_by_the_listener_states_is_open_whatever_the_margin() {
    let status = KeyStatus {
        leader: KeyHypothesisId::new(0),
        rival: Some(KeyRival { hypothesis: KeyHypothesisId::new(1), gap: 9.0, reading: None }),
        open_by_states: Some(true),
    };
    assert!(status.is_open(1.0));
}
