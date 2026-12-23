use harmo::score::meter::*;
use harmo::score::model::Measure;

fn measure(beats: u32, beat_type: u32, duration: f64) -> Measure {
    Measure { number: "1".into(), start: 0.0, duration, beats, beat_type }
}

/// Returns the level of the first beat of each measure, given the lengths of measures of common time.
fn first_levels(durations: &[f64]) -> Vec<u8> {
    let measures: Vec<Measure> = durations.iter().map(|&duration| measure(4, 4, duration)).collect();
    (0..measures.len()).map(|i| metric_level(&measures[i], first_position(&measures, i))).collect()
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
fn an_opening_pickup_is_measured_from_the_barline_that_ends_it() {
    assert_eq!(first_levels(&[1.0, 4.0]), [2, 4]);
}

#[test]
fn a_short_last_measure_begins_on_its_downbeat() {
    assert_eq!(first_levels(&[1.0, 4.0, 3.0]), [2, 4, 4]);
}

#[test]
fn a_measure_cut_by_a_repeat_goes_on_in_the_short_measure_after_it() {
    assert_eq!(first_levels(&[4.0, 2.0, 2.0, 4.0]), [4, 4, 3, 4]);
}

#[test]
fn a_short_measure_after_a_pickup_does_not_complete_it() {
    assert_eq!(first_levels(&[1.0, 3.0, 1.0, 4.0]), [2, 4, 2, 4]);
}

#[test]
fn offbeat_eighth_is_a_subdivision() {
    assert_eq!(metric_level(&measure(3, 4, 3.0), 0.5), 1);
}
