use harmo_bench::offered::common_reading::{CommonReading, by_collection, third_expert_rate};
use harmo_bench::offered::lists::{OfferedLists, parse_reading};
use harmo_bench::offered::order::Untied;

const TONIC: &str = "C: I|- C M 0";
const DOMINANT: &str = "C: V|- G M 0";
const IN_G: &str = "G: I|- G M 0";

/// One frame where both experts write I in C and harmo offers `run`, whose ranks hold the numbers of readings `ties`.
fn counts(run: &str, ties: &str) -> CommonReading {
    counts_of(&lists(run, ties))
}

fn lists(run: &str, ties: &str) -> OfferedLists {
    OfferedLists {
        readings: [TONIC, DOMINANT, IN_G].map(String::from).to_vec(),
        runs: vec![format!("0+1 {run}")],
        ties: Some(vec![ties.into()]),
        ..Default::default()
    }
}

fn counts_of(lists: &OfferedLists) -> CommonReading {
    CommonReading::of_lists(lists, Untied::Unordered, &[(0, parse_reading(TONIC).ok())]).unwrap()
}

#[test]
fn a_doubtful_reading_ranked_above_the_shared_label_comes_before_it() {
    let counts = counts("2uuu,0rrr", "1,1");
    assert_eq!((counts.offered_exactly, counts.before_doubtful, counts.first), (1, 0.0, 0.0));
}

#[test]
fn an_acceptable_reading_ranked_above_the_shared_label_only_takes_the_first_place() {
    let counts = counts("1drd,0rrr,2uuu", "1,1,1");
    assert_eq!((counts.before_doubtful, counts.first), (1.0, 0.0));
}

#[test]
fn readings_that_share_a_rank_count_by_their_expected_order() {
    let counts = counts("0rrr,1drd,2uuu", "3");
    assert_eq!((counts.before_doubtful, counts.first), (1.0 / 2.0, 1.0 / 3.0));
}

#[test]
fn the_options_of_one_unsettled_reading_count_as_a_label_each() {
    let lists = OfferedLists { options: vec!["0,0".into()], ..lists("0rrr,2uuu", "2") };
    let counts = counts_of(&lists);
    assert_eq!((counts.before_doubtful, counts.first), (1.0 / 2.0, 1.0 / 2.0));
}

#[test]
fn the_shared_label_written_differently_is_offered_but_not_exactly() {
    let counts = counts("1wrw", "1");
    assert_eq!((counts.offered, counts.offered_exactly, counts.first), (1, 0, 0.0));
}

#[test]
fn frames_where_the_experts_differ_count_only_toward_their_agreement() {
    let counts = CommonReading::of_lists(&OfferedLists::default(), Untied::Unordered, &[(0, None)]);
    assert_eq!(counts, Some(CommonReading { frames: 1, ..Default::default() }));
}

#[test]
fn a_third_expert_gives_the_shared_label_at_the_square_root_of_the_agreement() {
    assert!((third_expert_rate(81.0) - 90.0).abs() < 1e-9);
}

#[test]
fn collections_come_before_all_the_pieces_together() {
    let groups = by_collection(&[("piano-sonatas-mozart-x", 1), ("early-choral-y", 2)]);
    let names: Vec<&str> = groups.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["Bach chorales", "Mozart piano sonatas", "Together"]);
}
