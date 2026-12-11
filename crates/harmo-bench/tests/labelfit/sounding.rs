use harmo::score::model::{Measure, Note, Score};
use harmo::score::slicing::slice_score;
use harmo_bench::labelfit::sounding::*;

fn sounding(notes: &[(f64, f64, i32)]) -> Sounding {
    let note = |&(onset, duration, tpc): &(f64, f64, i32)| Note {
        onset,
        duration,
        tpc,
        midi: 60,
        part: 0,
        tied_from_previous: false,
        has_fermata: false,
        voice: 1,
    };
    let measure = Measure { number: "1".into(), start: 0.0, duration: 4.0, beats: 4, beat_type: 4 };
    let score =
        Score { notes: notes.iter().map(note).collect(), measures: vec![measure], ..Score::default() };
    Sounding::new(&slice_score(&score))
}

#[test]
fn chord_tones_share_is_weighted_by_duration() {
    let sounding = sounding(&[(0.0, 3.0, 0), (3.0, 1.0, 2)]);
    assert_eq!(sounding.fit(0.0, 4.0, pitch_class_set([0])).share(), Some(0.75));
}

#[test]
fn partial_span_counts_only_its_part_of_a_note() {
    let sounding = sounding(&[(0.0, 4.0, 0), (0.0, 4.0, 1)]);
    assert_eq!(sounding.fit(1.0, 2.0, pitch_class_set([0])), Fit { chord_tones: 1.0, total: 2.0 });
}

#[test]
fn silent_span_has_no_share() {
    let sounding = sounding(&[(0.0, 1.0, 0)]);
    assert_eq!(sounding.fit(2.0, 3.0, pitch_class_set([0])).share(), None);
}
