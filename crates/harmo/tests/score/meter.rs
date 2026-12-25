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
fn six_four_has_two_beats_of_a_dotted_half() {
    assert_eq!(beat_length(&measure(6, 4, 6.0)), 3.0);
}

#[test]
fn the_second_quarter_of_six_four_divides_a_beat() {
    assert_eq!(metric_level(&measure(6, 4, 6.0), 1.0), 1);
}

#[test]
fn six_four_has_the_levels_of_six_eight() {
    let levels = |beat_type, unit| {
        let m = measure(6, beat_type, 6.0 * unit);
        (0..12).map(|half| metric_level(&m, 0.5 * unit * f64::from(half))).collect::<Vec<_>>()
    };
    assert_eq!(levels(4, 1.0), levels(8, 0.5));
}

#[test]
fn nine_four_has_three_beats() {
    assert_eq!(metric_level(&measure(9, 4, 9.0), 3.0), 2);
}

#[test]
fn the_middle_of_twelve_four_is_stronger_than_its_second_beat() {
    let m = measure(12, 4, 12.0);
    assert!(metric_level(&m, 6.0) > metric_level(&m, 3.0));
}

#[test]
fn three_two_is_simple() {
    assert_eq!(beat_length(&measure(3, 2, 6.0)), 2.0);
}

#[test]
fn pickup_positions_are_measured_from_the_barline() {
    assert_eq!(metric_level(&measure(3, 4, 1.0), 0.0), 2);
}

#[test]
fn offbeat_eighth_is_a_subdivision() {
    assert_eq!(metric_level(&measure(3, 4, 3.0), 0.5), 1);
}

#[test]
fn a_short_last_measure_is_measured_from_its_end_as_an_upbeat() {
    assert_eq!(metric_level(&measure(4, 4, 3.0), 0.0), 2);
}
