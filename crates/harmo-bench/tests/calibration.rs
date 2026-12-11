use harmo::offers::layer::ChordName;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::calibration::*;
use harmo_bench::offer::layer::LayerReading;

fn label(key: &str, root: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
    Label::new(Key::parse(key, "major").unwrap(), None, chord, chord.root)
}

/// The reading ranked first, G in C, then G in G at a gap of 0.7 and F in C at a gap of 5.
fn held() -> GappedReadings {
    let whole = |key, root| LayerReading::Whole(label(key, root));
    let key = |key| LayerReading::Key(label(key, "C").key);
    let chord = |root| LayerReading::Chord(ChordName::of(&label("C", root)));
    [
        vec![(whole("C", "G"), 0.0), (whole("G", "G"), 0.7), (whole("C", "F"), 5.0)],
        vec![(key("C"), 0.0), (key("G"), 0.7)],
        vec![(chord("G"), 0.0), (chord("F"), 5.0)],
    ]
}

/// One frame on which the main analyst reads G in G.
fn calibrated() -> Calibration {
    let mut calibration = Calibration::default();
    calibration.add_frame(&held(), &[label("G", "G")]);
    calibration
}

#[test]
fn a_gap_of_zero_has_a_band_of_its_own() {
    assert_eq!(band_of(0.0), Some(0));
}

#[test]
fn a_band_includes_its_upper_end() {
    assert_eq!(band_of(0.5), Some(2));
}

#[test]
fn a_small_gap_falls_in_the_first_band_after_zero() {
    assert_eq!(band_of(0.01), Some(1));
}

#[test]
fn a_gap_beyond_the_reach_has_no_band() {
    assert_eq!(band_of(8.5), None);
}

#[test]
fn readings_are_counted_in_the_band_of_their_gap() {
    assert_eq!(calibrated().lists[0].readings, [1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0]);
}

#[test]
fn a_whole_reading_matches_on_the_roman_numeral() {
    assert_eq!(calibrated().lists[0].matching, [0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn a_chord_matches_whatever_its_key() {
    assert_eq!(calibrated().lists[2].matching[0], 1);
}

#[test]
fn merging_adds_frames_and_counts() {
    let mut merged = calibrated();
    merged.merge(&calibrated());
    assert_eq!((merged.frames, merged.lists[1].matching[3]), (2, 2));
}

#[test]
fn a_reading_matches_when_any_analyst_gives_it() {
    let mut calibration = Calibration::default();
    calibration.add_frame(&held(), &[label("C", "F"), label("G", "G")]);
    assert_eq!(calibration.lists[0].matching[3], 1);
}
