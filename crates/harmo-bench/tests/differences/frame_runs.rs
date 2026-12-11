use harmo::pitch::tpc_from_name;
use harmo::score::frames::label_runs;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::frame_runs::*;

fn chord(root: &str) -> Option<Label> {
    let root = tpc_from_name(root).unwrap();
    Some(Label::new(Key::parse("C", "major").unwrap(), None, Chord::new(root, Quality::Major), root))
}

fn frames(roots: &str) -> Vec<Option<Label>> {
    roots.chars().map(|c| chord(&c.to_string())).collect()
}

#[test]
fn late_chord_change_is_a_shift() {
    assert!(is_shifted(&frames("CCGGGG"), &frames("CCCGGG"), 2, 2));
}

#[test]
fn early_chord_change_is_a_shift() {
    assert!(is_shifted(&frames("CCCCGG"), &frames("CCCGGG"), 3, 2));
}

#[test]
fn change_beyond_the_reach_is_not_a_shift() {
    assert!(!is_shifted(&frames("CGGGGG"), &frames("CCCCGG"), 1, 2));
}

#[test]
fn wrong_chord_far_from_any_change_is_not_a_shift() {
    assert!(!is_shifted(&frames("CCCCCC"), &frames("CCCFCC"), 3, 2));
}

#[test]
fn runs_split_at_each_change() {
    assert_eq!(label_runs(&frames("CCGF")), vec![(0, 2), (2, 3), (3, 4)]);
}

#[test]
fn run_bounds_cover_the_equal_neighbors() {
    assert_eq!(run_bounds(&frames("CGGGF"), 2), (1, 4));
}

#[test]
fn key_runs_measure_each_pair_of_keys() {
    let g = Key::parse("G", "major").unwrap();
    let engine: Vec<_> = frames("CCCC")
        .into_iter()
        .enumerate()
        .map(|(i, l)| l.map(|l| if i < 3 { Label { key: g, ..l } } else { l }))
        .collect();
    assert_eq!(key_run_lengths(&frames("CCCC"), &engine), vec![3, 3, 3, 1]);
}

#[test]
fn changes_are_counted_between_labels() {
    assert_eq!(count_changes(frames("CCGGC").into_iter()), 2);
}
