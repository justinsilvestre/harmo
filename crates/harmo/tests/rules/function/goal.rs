use harmo::engine::key::contexts::KeyTransitionContext;
use harmo::engine::model::{Category, Function, Reading};
use harmo::engine::test_layers::{history_after, key_segment, path_of, slice_of};
use harmo::pitch::tpc_from_name;
use harmo::rules::function::goal::*;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;

fn major(tonic: &str) -> Key {
    Key::parse(tonic, "major").unwrap()
}

/// A reading of a chord on `root` in `key` major, applied to `target` major if one is given.
fn reading(key: &str, root: &str, quality: Quality, target: Option<&str>) -> Reading {
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    let category = if target.is_some() { Category::Applied } else { Category::Diatonic };
    Reading { chord, function: Function { key: major(key), tonicized: target.map(major), category } }
}

/// Scores `function.goal_reached` for moving, after the readings of `path` in turn,
/// to `next` over a slice on which the named notes, lowest first, are struck together.
fn score_after(path: &[Reading], next: Reading, names: &[&str]) -> f32 {
    let path = path_of(&path.iter().copied().map(key_segment).collect::<Vec<_>>());
    let history = history_after(&path, &[]);
    let previous = path.segment(history.last);
    let notes: Vec<(&str, i32)> = names.iter().enumerate().map(|(i, &n)| (n, 43 + 5 * i as i32)).collect();
    let slice = slice_of(0.0, &notes);
    let context = KeyTransitionContext::new(Some(&previous), &next, &slice, history);
    goal_reached(&context, &[])
}

fn dominant_seventh_in_c() -> Reading {
    reading("C", "G", Quality::DominantSeventh, None)
}

fn applied_to_v_in_c() -> Reading {
    reading("C", "D", Quality::DominantSeventh, Some("G"))
}

#[test]
fn a_dominant_moving_to_the_tonic_triad_reaches_its_goal() {
    let tonic = reading("C", "C", Quality::Major, None);
    assert_eq!(score_after(&[dominant_seventh_in_c()], tonic, &["C", "G", "C", "E"]), 1.0);
}

#[test]
fn a_dominant_moving_to_a_complete_submediant_does_not_reach_its_goal() {
    let tonic = reading("C", "C", Quality::Major, None);
    assert_eq!(score_after(&[dominant_seventh_in_c()], tonic, &["A", "C", "E", "C"]), 0.0);
}

#[test]
fn a_dominant_moving_to_a_tonic_six_four_does_not_reach_its_goal() {
    let tonic = reading("C", "C", Quality::Major, None);
    assert_eq!(score_after(&[dominant_seventh_in_c()], tonic, &["G", "C", "E"]), 0.0);
}

#[test]
fn a_dominant_whose_goal_is_heard_in_another_key_does_not_reach_it() {
    let subdominant_of_g = reading("G", "C", Quality::Major, None);
    assert_eq!(score_after(&[dominant_seventh_in_c()], subdominant_of_g, &["C", "G", "C", "E"]), 0.0);
}

#[test]
fn the_goal_is_remembered_through_a_run_of_dominants_on_the_same_root() {
    let path = [reading("C", "G", Quality::Major, None), dominant_seventh_in_c()];
    let tonic = reading("C", "C", Quality::Major, None);
    assert_eq!(score_after(&path, tonic, &["C", "G", "C", "E"]), 1.0);
}

#[test]
fn an_applied_dominant_moving_to_its_target_reaches_its_goal() {
    let target = reading("C", "G", Quality::Major, None);
    assert_eq!(score_after(&[applied_to_v_in_c()], target, &["G", "D", "G", "B"]), 1.0);
}

#[test]
fn an_applied_dominant_reaches_its_goal_heard_as_the_tonic_of_a_new_key() {
    let applied_to_iv = reading("C", "C", Quality::DominantSeventh, Some("F"));
    let tonic_of_f = reading("F", "F", Quality::Major, None);
    assert_eq!(score_after(&[applied_to_iv], tonic_of_f, &["F", "C", "F", "A"]), 1.0);
}

#[test]
fn a_chord_applied_to_v_reaches_its_goal_through_a_cadential_six_four() {
    let tonic = reading("C", "C", Quality::Major, None);
    assert_eq!(score_after(&[applied_to_v_in_c()], tonic, &["G", "C", "E"]), 1.0);
}

#[test]
fn an_applied_dominant_whose_goal_is_not_heard_earns_nothing_and_loses_nothing() {
    let tonic = reading("C", "C", Quality::Major, None);
    assert_eq!(score_after(&[applied_to_v_in_c()], tonic, &["C", "G", "C", "E"]), 0.0);
}

#[test]
fn an_applied_dominant_moving_to_a_complete_submediant_of_its_target_does_not_reach_its_goal() {
    let target = reading("C", "G", Quality::Major, None);
    assert_eq!(score_after(&[applied_to_v_in_c()], target, &["E", "G", "B", "G"]), 0.0);
}
