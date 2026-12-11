mod arrival;

use harmo::engine::chord::hooks::ChordCloseContext;
use harmo::engine::chord::hooks::ChordHistory;
use harmo::engine::test_layers::chord_segment;
use harmo::pitch::tpc_from_name;
use harmo::rules::chord::bass::*;
use harmo::score::slicing::{Slice, SliceNote};
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;

/// A slice of one bass note, attacked, at the given metric level.
fn slice(midi: i32, name: &str, metric_level: u8) -> Slice {
    let tpc = tpc_from_name(name).unwrap();
    let note =
        SliceNote { voice: 1, tpc, midi, attacked: true, part: 0, melody: false, onset_level: metric_level };
    Slice {
        start: 0.0,
        duration: 1.0,
        notes: vec![note],
        measure: 0,
        metric_level,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
    }
}

/// Scores a C major segment over the given slices.
fn score(slices: &[Slice]) -> f32 {
    let segment = chord_segment(Chord::new(tpc_from_name("C").unwrap(), Quality::Major));
    bass_change(
        &ChordCloseContext { segment: &segment, slices, next_slice: None, history: ChordHistory::empty(&[]) },
        &RULES[0].default_params(),
    )
}

#[test]
fn a_bass_moving_to_the_third_on_a_beat_counts_as_a_change() {
    assert_eq!(score(&[slice(48, "C", 4), slice(52, "E", 2)]), -1.0);
}

#[test]
fn a_bass_moving_off_a_beat_is_no_change() {
    assert_eq!(score(&[slice(48, "C", 4), slice(52, "E", 1)]), 0.0);
}

#[test]
fn an_alberti_figure_is_no_change() {
    let figure = [slice(48, "C", 4), slice(55, "G", 1), slice(52, "E", 2), slice(55, "G", 1)];
    assert_eq!(score(&figure), 0.0);
}

#[test]
fn a_leap_above_the_bass_register_is_no_change() {
    assert_eq!(score(&[slice(48, "C", 4), slice(64, "E", 2)]), 0.0);
}
