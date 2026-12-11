use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::key::relation::*;

fn label(key: &str, mode: &str, root: &str) -> Label {
    let root = tpc_from_name(root).unwrap();
    Label::new(Key::parse(key, mode).unwrap(), None, Chord::new(root, Quality::Major), root)
}

fn applied(key: &str, target: &str, root: &str) -> Label {
    let (key, target) = (Key::parse(key, "major").unwrap(), Key::parse(target, "major").unwrap());
    let root = tpc_from_name(root).unwrap();
    Label::new(key, Some(target), Chord::new(root, Quality::Major), root)
}

#[test]
fn a_minor_is_relative_to_c_major() {
    assert_eq!(relate_keys(&label("C", "major", "C"), &label("A", "minor", "A")), KeyRelation::Relative);
}

#[test]
fn e_flat_major_is_relative_to_c_minor() {
    let relation = relate_keys(&label("C", "minor", "C"), &label("E-", "major", "E-"));
    assert_eq!(relation, KeyRelation::Relative);
}

#[test]
fn g_major_is_the_dominant_of_c_major() {
    assert_eq!(relate_keys(&label("C", "major", "C"), &label("G", "major", "G")), KeyRelation::Dominant);
}

#[test]
fn f_major_is_the_subdominant_of_c_major() {
    let relation = relate_keys(&label("C", "major", "C"), &label("F", "major", "F"));
    assert_eq!(relation, KeyRelation::Subdominant);
}

#[test]
fn c_minor_is_parallel_to_c_major() {
    assert_eq!(relate_keys(&label("C", "major", "C"), &label("C", "minor", "G")), KeyRelation::Parallel);
}

#[test]
fn d_major_is_unrelated_to_c_major() {
    assert_eq!(relate_keys(&label("C", "major", "C"), &label("D", "major", "D")), KeyRelation::Other);
}

#[test]
fn expert_v_of_v_against_engine_v_in_the_dominant_is_expert_tonicizing() {
    let relation = relate_keys(&applied("C", "G", "D"), &label("G", "major", "D"));
    assert_eq!(relation, KeyRelation::ExpertTonicizes);
}

#[test]
fn engine_tonicizing_where_the_expert_modulates_is_tonicization() {
    let relation = relate_keys(&label("G", "major", "D"), &applied("C", "G", "D"));
    assert_eq!(relation, KeyRelation::EngineTonicizes);
}
