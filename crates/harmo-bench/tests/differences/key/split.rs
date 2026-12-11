use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::key::footing::{areas_without_tonic, key_areas};
use harmo_bench::differences::key::split::*;

fn key(tonic: &str, mode: &str) -> Key {
    Key::parse(tonic, mode).unwrap()
}

fn label(local: Key, tonicized: Option<Key>, root: &str, quality: Quality) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    Label::new(local, tonicized, chord, chord.root)
}

const NOWHERE: KeySurroundings = KeySurroundings { is_engine_key_near: false, is_area_without_tonic: false };

fn kind(expert: Label, engine: Label, around: KeySurroundings) -> KeySplitKind {
    classify_key_difference(&expert, &engine, around)
}

#[test]
fn same_chord_with_the_engine_key_near_is_pivot_placement() {
    let (c, g) = (key("C", "major"), key("G", "major"));
    let near = KeySurroundings { is_engine_key_near: true, ..NOWHERE };
    let found = kind(label(c, None, "D", Quality::Major), label(g, None, "D", Quality::Major), near);
    assert_eq!(found, KeySplitKind::Pivot);
}

#[test]
fn applied_dominant_against_the_tonicized_key_is_an_applied_chord() {
    let (c, g) = (key("C", "major"), key("G", "major"));
    let found = kind(label(c, Some(g), "D", Quality::Major), label(g, None, "D", Quality::Major), NOWHERE);
    assert_eq!(found, KeySplitKind::Applied);
}

#[test]
fn applied_chord_naming_another_chord_is_not_an_applied_chord_difference() {
    let (c, g) = (key("C", "major"), key("G", "major"));
    let found = kind(label(c, Some(g), "D", Quality::Major), label(g, None, "G", Quality::Major), NOWHERE);
    assert_eq!(found, KeySplitKind::RestChordDiffers);
}

#[test]
fn same_tonic_in_the_other_mode_is_parallel_mode() {
    let (c, cm) = (key("C", "major"), key("C", "minor"));
    let found = kind(label(c, None, "G", Quality::Major), label(cm, None, "C", Quality::Minor), NOWHERE);
    assert_eq!(found, KeySplitKind::Parallel);
}

#[test]
fn area_without_tonic_is_a_key_with_no_footing() {
    let (c, f) = (key("C", "major"), key("F", "major"));
    let footless = KeySurroundings { is_area_without_tonic: true, ..NOWHERE };
    let found = kind(label(c, None, "G", Quality::Major), label(f, None, "G", Quality::Minor), footless);
    assert_eq!(found, KeySplitKind::NoFooting);
}

#[test]
fn identical_chord_in_an_unrelated_place_is_the_rest_with_the_same_chord() {
    let (c, f) = (key("C", "major"), key("F", "major"));
    let found = kind(label(c, None, "C", Quality::Major), label(f, None, "C", Quality::Major), NOWHERE);
    assert_eq!(found, KeySplitKind::RestSameChord);
}

#[test]
fn tonic_six_four_is_not_a_tonic_label() {
    let c = key("C", "major");
    let chord = Chord::new(tpc_from_name("C").unwrap(), Quality::Major);
    assert!(!is_tonic_label(&Label::new(c, None, chord, tpc_from_name("G").unwrap())));
}

#[test]
fn areas_split_where_the_key_changes() {
    let (c, g) = (key("C", "major"), key("G", "major"));
    let (one, two) = (label(c, None, "G", Quality::Major), label(g, None, "G", Quality::Major));
    assert_eq!(key_areas(&[Some(one), Some(one), None, Some(two)]), vec![0..2, 3..4]);
}

#[test]
fn area_holding_its_tonic_is_not_marked() {
    let a = key("A", "minor");
    let (dominant, tonic) = (label(a, None, "E", Quality::Major), label(a, None, "A", Quality::Minor));
    assert_eq!(areas_without_tonic(&[Some(dominant), Some(tonic)]), vec![false, false]);
}
