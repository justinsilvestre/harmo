use harmo::score::model::Measure;
use harmo_bench::compare_runs::position::*;

fn measure(number: &str, start: f64) -> Measure {
    Measure { number: number.to_string(), start, duration: 4.0, beats: 4, beat_type: 4 }
}

#[test]
fn a_frame_is_named_by_its_measure_and_beat() {
    assert_eq!(place_of(&[measure("1", 0.0), measure("2", 4.0)], 44).as_deref(), Some("2.2.5"));
}

#[test]
fn a_whole_beat_is_written_without_a_fraction() {
    assert_eq!(number_text(3.0), "3");
}
