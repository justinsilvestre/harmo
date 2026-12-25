//! Tests of the comparison with AugmentedNet.

use harmo::theory::label::Label;
use harmo_bench::offered::lists::{OfferedLists, parse_reading};
use harmo_bench::report::published::ExactCounts;

fn lists(run: &str, ties: &str) -> OfferedLists {
    let readings = ["C: I|- C M 0", "C: V|- G M 0", "G: I|- G M 0"];
    OfferedLists {
        readings: readings.map(String::from).to_vec(),
        runs: vec![run.into()],
        ties: Some(vec![ties.into()]),
        ..Default::default()
    }
}

fn labels(reading: &str) -> Vec<Option<Label>> {
    vec![None, Some(parse_reading(reading).unwrap()), Some(parse_reading(reading).unwrap())]
}

#[test]
fn the_first_reading_alone_counts_and_the_others_count_as_offered() {
    let counts = ExactCounts::of(&lists("1+2 2uuu,1rrr", ""), &labels("C: V|- G M 0")).unwrap();
    assert_eq!((counts.frames, counts.first, counts.any), (2, [0.0, 0.0, 2.0], [2, 2, 2]));
    assert_eq!((counts.shared, counts.shared_exact), (0, 0));
}

#[test]
fn readings_that_share_the_first_rank_count_for_the_share_that_is_exact() {
    let counts = ExactCounts::of(&lists("1+2 0uuu,1rrr,2uuu", "2,1"), &labels("C: V|- G M 0")).unwrap();
    assert_eq!((counts.first, counts.any), ([1.0, 2.0, 1.0], [2, 2, 2]));
    assert_eq!((counts.shared, counts.shared_exact), (2, 2));
}

#[test]
fn a_moment_where_nothing_is_offered_counts_as_wrong() {
    let counts = ExactCounts::of(&lists("1+2 -", ""), &labels("C: V|- G M 0")).unwrap();
    assert_eq!((counts.frames, counts.first, counts.any), (2, [0.0; 3], [0; 3]));
}
