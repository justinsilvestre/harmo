use harmo_bench::equivalence::Credit;
use harmo_bench::equivalence::Equivalences;
use harmo_bench::practice_explained::*;

#[test]
fn counts_a_disagreement_for_the_first_practice_equivalence_that_explains_it() {
    let mut counts = PracticeExplained::default();
    counts.add_frame(|set| set.contains(Credit::Bass), Equivalences::ALL);
    assert_eq!(counts.explained, [1, 0, 0, 0, 0, 0]);
}

#[test]
fn leaves_out_frames_the_other_equivalences_already_explain() {
    let mut counts = PracticeExplained::default();
    counts.add_frame(|_| true, Equivalences::ALL);
    assert_eq!(counts.disagreements, 0);
}

#[test]
fn explains_nothing_with_an_equivalence_switched_off() {
    let mut counts = PracticeExplained::default();
    counts.add_frame(|set| set.contains(Credit::Bass), Equivalences::ALL.without(Credit::Bass));
    assert_eq!(counts.explained, [0, 0, 0, 0, 0, 0]);
}
