use harmo::readers::cadence::CadenceKind;
use harmo_bench::cadence::labels::CadenceLabel;
use harmo_bench::cadence::matching::*;

fn label(time: f64) -> CadenceLabel {
    CadenceLabel { time, kind: Some(CadenceKind::Pac), key: None }
}

#[test]
fn a_detection_within_the_tolerance_matches() {
    assert_eq!(match_pairs(&[label(4.0)], &[4.5]), vec![(0, 0)]);
}

#[test]
fn a_detection_beyond_the_tolerance_does_not_match() {
    assert!(match_pairs(&[label(4.0)], &[5.5]).is_empty());
}

#[test]
fn each_label_matches_one_detection_the_closest_first() {
    assert_eq!(match_pairs(&[label(4.0)], &[3.5, 4.25]), vec![(0, 1)]);
}

#[test]
fn unmatched_detections_exclude_those_at_phrase_ends() {
    let counts = CadenceCounts {
        detections: [2, 0, 1, 0, 0, 0],
        phrase_ends_found: [1, 0, 0, 0, 0, 0],
        ..CadenceCounts::default()
    };
    assert_eq!(counts.unmatched_detections(), 2);
}
