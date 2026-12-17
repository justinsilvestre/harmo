use harmo::score::model::{Measure, Note, Score};
use harmo::score::slicing::{Reckoning, slice_score_with};

/// A quarter note of middle C at `onset`.
fn note(onset: f64) -> Note {
    Note {
        onset,
        duration: 1.0,
        tpc: 0,
        midi: 60,
        part: 0,
        voice: 1,
        tied_from_previous: false,
        has_fermata: false,
    }
}

/// Two notes written two quarter notes apart, the first after ten triplet eighths, whose sum reckoned one by one
/// comes out a little more than the second's onset less two.
fn drifted_score() -> Score {
    let after_triplets = (0..10).fold(0.0, |time, _| time + 1.0 / 3.0);
    let measure = Measure { number: "1".into(), start: 0.0, duration: 8.0, beats: 8, beat_type: 4 };
    let notes = vec![note(after_triplets), note(16.0 / 3.0)];
    Score { notes, measures: vec![measure], ..Score::default() }
}

#[test]
fn as_read_two_slices_two_quarter_notes_apart_can_be_reckoned_further_apart() {
    let slices = slice_score_with(&drifted_score(), Reckoning::default());
    let starts: Vec<f64> = slices.iter().filter(|s| !s.notes.is_empty()).map(|s| s.start).collect();
    assert!(starts[0] + 2.0 > starts[1]);
}

#[test]
fn on_the_grid_two_slices_two_quarter_notes_apart_are_exactly_that_far_apart() {
    let slices = slice_score_with(&drifted_score(), Reckoning { grid_times: true, ..Reckoning::default() });
    let starts: Vec<f64> = slices.iter().filter(|s| !s.notes.is_empty()).map(|s| s.start).collect();
    assert!(starts[0] + 2.0 <= starts[1]);
}
