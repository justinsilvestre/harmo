use harmo_bench::phrase::matching::*;

#[test]
fn each_label_matches_at_most_one_ending() {
    assert_eq!(count_phrases(&[4.0], &[3.5, 4.5]).matched, 1);
}
