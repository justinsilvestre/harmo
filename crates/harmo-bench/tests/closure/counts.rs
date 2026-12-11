use harmo_bench::cadence::matching::CadenceCounts;
use harmo_bench::closure::counts::*;

#[test]
fn f1_is_twice_the_matches_over_labels_and_detections() {
    assert!((rates(10.0, 30.0, 10.0)[2] - 50.0).abs() < 1e-9);
}

#[test]
fn any_type_counts_phrase_endings_found() {
    let counts = CadenceCounts {
        detections: [2, 1, 0, 0, 0, 0],
        phrase_ends: 3,
        phrase_ends_found: [1, 1, 0, 0, 0, 0],
        ..CadenceCounts::default()
    };
    assert_eq!(ReadingCadences::of(&counts).any, Matches { labels: 3, detections: 3, matched: 2 });
}
