use harmo::score::meter::*;
use harmo::score::model::Measure;

fn measure(beats: u32, beat_type: u32, duration: f64) -> Measure {
    Measure { number: "1".into(), start: 0.0, duration, beats, beat_type }
}

#[test]
fn third_beat_of_common_time_is_stronger_than_second() {
    let m = measure(4, 4, 4.0);
    assert!(metric_level(&m, 2.0) > metric_level(&m, 1.0));
}

#[test]
fn compound_meter_beats_are_dotted_quarters() {
    assert_eq!(metric_level(&measure(6, 8, 3.0), 1.5), 2);
}

#[test]
fn pickup_positions_are_measured_from_the_barline() {
    assert_eq!(metric_level(&measure(3, 4, 1.0), 0.0), 2);
}

#[test]
fn offbeat_eighth_is_a_subdivision() {
    assert_eq!(metric_level(&measure(3, 4, 3.0), 0.5), 1);
}

/// A piece in 4/4 of the given measure lengths, in quarter notes.
fn measures(lengths: &[f64]) -> Vec<Measure> {
    let starts = lengths.iter().scan(0.0, |start, length| {
        let measure =
            Measure { number: "1".into(), start: *start, duration: *length, beats: 4, beat_type: 4 };
        *start += length;
        Some(measure)
    });
    starts.collect()
}

#[test]
fn a_short_last_measure_is_an_upbeat_by_default() {
    assert_eq!(metric_level_among(&measures(&[1.0, 4.0, 3.0]), 2, 0.0, ShortMeasures::Upbeats), 2);
}

#[test]
fn a_short_last_measure_paired_begins_on_a_downbeat() {
    assert_eq!(metric_level_among(&measures(&[1.0, 4.0, 3.0]), 2, 0.0, ShortMeasures::Paired), 4);
}

#[test]
fn the_first_of_two_short_measures_that_make_one_begins_on_a_downbeat() {
    assert_eq!(metric_level_among(&measures(&[1.0, 3.0, 1.0, 4.0]), 1, 0.0, ShortMeasures::Paired), 4);
}

#[test]
fn the_second_of_two_short_measures_that_make_one_is_an_upbeat() {
    assert_eq!(metric_level_among(&measures(&[1.0, 3.0, 1.0, 4.0]), 2, 0.0, ShortMeasures::Paired), 2);
}

#[test]
fn an_unpaired_short_measure_within_the_piece_is_an_upbeat_when_paired() {
    assert_eq!(metric_level_among(&measures(&[1.0, 4.0, 3.0, 4.0, 3.0]), 2, 0.0, ShortMeasures::Paired), 2);
}

#[test]
fn an_unpaired_short_measure_within_the_piece_begins_on_a_downbeat_when_only_openings_are_upbeats() {
    assert_eq!(
        metric_level_among(&measures(&[1.0, 4.0, 3.0, 4.0, 3.0]), 2, 0.0, ShortMeasures::OpeningsOnly),
        4
    );
}

#[test]
fn the_opening_pickup_is_an_upbeat_when_only_openings_are_upbeats() {
    assert_eq!(metric_level_among(&measures(&[1.0, 4.0, 3.0]), 0, 0.0, ShortMeasures::OpeningsOnly), 2);
}

#[test]
fn a_short_last_measure_begins_on_a_downbeat_when_only_the_last_is_measured_from_its_barline() {
    assert_eq!(metric_level_among(&measures(&[1.0, 4.0, 3.0]), 2, 0.0, ShortMeasures::LastOnly), 4);
}

#[test]
fn the_first_of_two_short_measures_that_make_one_is_an_upbeat_when_only_the_last_is_measured_from_its_barline()
 {
    assert_eq!(metric_level_among(&measures(&[1.0, 3.0, 1.0, 4.0]), 1, 0.0, ShortMeasures::LastOnly), 2);
}
