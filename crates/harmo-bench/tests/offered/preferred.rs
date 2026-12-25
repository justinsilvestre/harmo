use harmo_bench::offered::lists::{OfferedLists, parse_reading};
use harmo_bench::offered::preferred::PreferredCounts;

const TONIC: &str = "C: I|- C M 0";
const DOMINANT: &str = "C: V|- G M 0";
const IN_G: &str = "G: I|- G M 0";

/// Two frames that offer I and V in C and I in G, of which `preferred` has a letter for each that is preferred.
fn lists(run: &str, preferred: &str) -> OfferedLists {
    OfferedLists {
        readings: [TONIC, DOMINANT, IN_G].map(String::from).to_vec(),
        runs: vec![run.into()],
        preferred: Some(vec![preferred.into()]),
        ..Default::default()
    }
}

fn counts(lists: &OfferedLists, thin: &[bool], experts: Option<(&str, &str)>) -> PreferredCounts {
    let experts = experts.map(|(a, b)| (parse_reading(a).unwrap(), parse_reading(b).unwrap()));
    let pairs = experts.iter().map(|(a, b)| (0, (a, b)));
    PreferredCounts::of_lists(lists, thin, pairs).unwrap()
}

#[test]
fn a_doubtful_reading_that_is_only_possible_counts_among_those_offered_alone() {
    let counts = counts(&lists("0+2 0rrr,1uru,2uuu", "f--"), &[], None);
    assert_eq!((counts.offered.doubtful, counts.preferred.doubtful), (4, 0));
    assert_eq!((counts.offered.readings, counts.preferred.readings), (6, 2));
}

#[test]
fn an_acceptable_reading_counts_where_the_notes_state_a_chord() {
    let counts = counts(&lists("0+2 0rrr,1uru,2uuu", "-f-"), &[true, false], None);
    assert_eq!((counts.stated, counts.offered.acceptable, counts.preferred.acceptable), (1, 1, 0));
}

#[test]
fn both_experts_readings_count_where_both_are_preferred() {
    let experts = Some((DOMINANT, IN_G));
    let both = counts(&lists("0+2 1rrr,2rrr", "fk"), &[], experts);
    assert_eq!((both.differing, both.preferred.both_readings, both.preferred.both_keys), (1, 1, 1));
    let one = counts(&lists("0+2 1rrr,2rrr", "f-"), &[], experts);
    assert_eq!((one.offered.both_readings, one.preferred.both_readings, one.preferred.both_keys), (1, 0, 0));
}

#[test]
fn an_unsettled_reading_is_preferred_where_one_of_its_options_is() {
    let lists = OfferedLists { options: vec!["0,0".into()], ..lists("0+2 0rrr,1uuu", "-f") };
    let counts = counts(&lists, &[], None);
    assert_eq!((counts.preferred.readings, counts.preferred.doubtful), (2, 0));
}
