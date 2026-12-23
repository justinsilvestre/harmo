use harmo::rules::key::group_boundary::begins_group;
use harmo::score::slicing::{Slice, SliceNote};

/// Slices of one note each, struck at the start of each, `lengths` quarter notes long; a length below zero is a
/// rest of that length.
fn line(lengths: &[f64]) -> Vec<Slice> {
    let mut start = 0.0;
    let mut slices = Vec::new();
    for &length in lengths {
        let note =
            SliceNote { tpc: 0, midi: 60, attacked: true, onset_level: 2, part: 0, voice: 1, melody: true };
        let notes = if length > 0.0 { vec![note] } else { vec![] };
        let duration = length.abs();
        slices.push(Slice {
            start,
            duration,
            notes,
            measure: 0,
            metric_level: 2,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        });
        start += duration;
    }
    slices
}

#[test]
fn a_note_after_a_longer_gap_than_those_beside_it_begins_a_group() {
    assert!(begins_group(&line(&[1.0, 1.0, 2.0, 1.0, 1.0]), 3));
}

#[test]
fn a_note_after_a_rest_begins_a_group() {
    assert!(begins_group(&line(&[1.0, 1.0, 1.0, -1.0, 1.0, 1.0]), 4));
}

#[test]
fn a_note_in_an_even_run_begins_no_group() {
    assert!(!begins_group(&line(&[1.0, 1.0, 1.0, 1.0, 1.0]), 3));
}

#[test]
fn a_note_before_a_gap_as_long_as_the_one_before_it_begins_no_group() {
    assert!(!begins_group(&line(&[1.0, 1.0, 2.0, 2.0, 1.0]), 3));
}

#[test]
fn the_note_after_a_fermata_begins_a_group() {
    let mut slices = line(&[1.0, 1.0, 1.0, 1.0, 1.0]);
    slices[3..].iter_mut().for_each(|slice| slice.phrase = 1);
    assert!(begins_group(&slices, 3));
}
