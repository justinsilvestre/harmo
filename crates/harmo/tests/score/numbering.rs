use harmo::score::model::Measure;
use harmo::score::numbering::*;

fn restored(numbers: &[&str]) -> Vec<String> {
    let mut measures: Vec<Measure> = numbers
        .iter()
        .map(|n| Measure { number: n.to_string(), start: 0.0, duration: 4.0, beats: 4, beat_type: 4 })
        .collect();
    restore_stray_numbers(&mut measures);
    measures.into_iter().map(|m| m.number).collect()
}

#[test]
fn stray_run_between_sequential_numbers_is_renumbered() {
    assert_eq!(restored(&["7", "185", "186", "10"]), ["7", "8", "9", "10"]);
}

#[test]
fn repeated_stray_number_keeps_its_repeat() {
    assert_eq!(restored(&["3", "268", "268", "5"]), ["3", "4", "4", "5"]);
}

#[test]
fn stray_number_after_suffixed_number_is_renumbered() {
    assert_eq!(restored(&["8a", "196", "10a"]), ["8a", "9", "10a"]);
}

#[test]
fn numbering_that_restarts_stays() {
    assert_eq!(restored(&["85", "1", "2"]), ["85", "1", "2"]);
}

#[test]
fn skipped_number_stays() {
    assert_eq!(restored(&["6", "8", "9", "9", "10"]), ["6", "8", "9", "9", "10"]);
}

#[test]
fn jump_that_never_falls_back_stays() {
    assert_eq!(restored(&["3", "40", "41", "42"]), ["3", "40", "41", "42"]);
}

#[test]
fn unnumbered_measures_stay() {
    assert_eq!(restored(&["3", "X1", "4"]), ["3", "X1", "4"]);
}
