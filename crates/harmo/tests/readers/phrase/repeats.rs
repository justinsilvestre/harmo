use harmo::readers::phrase::Evidence;
use harmo::readers::phrase::candidates::Candidate;
use harmo::readers::phrase::division::Phrasing;
use harmo::readers::phrase::repeats::*;
use harmo::readers::phrase::score::WEIGHTS;

/// Candidates on every quarter note of `count` quarter notes, each beginning a bar.
fn quarters(count: usize) -> Vec<Candidate> {
    let candidate = |index: usize| Candidate {
        slice: index,
        time: index as f64,
        gap: None,
        cadence: None,
        fermata_end: None,
        before_barline: 4.0,
    };
    (0..count).map(candidate).collect()
}

/// A first ending from quarter note 16 to 20, which a later ending from 20 to 24 replaces.
fn first_ending() -> Vec<FirstEnding> {
    vec![FirstEnding { candidates: 16..20, start: 16.0, later: 20.0 }]
}

/// The endings of the top division of 33 quarter notes, with a cadence where the first ending begins, weaker
/// evidence where the later ending begins, and the end of the piece.
fn top_endings(first_endings: &[FirstEnding]) -> Vec<usize> {
    let candidates = quarters(33);
    let mut endings = vec![0.0; 33];
    endings[16] = 3.0;
    endings[20] = 1.0;
    endings[32] = 5.0;
    let end = 33.0;
    let (evidence, weights) = (Evidence::ALL, &WEIGHTS);
    let phrasing = Phrasing {
        candidates: &candidates,
        endings: &endings,
        evidence,
        weights,
        end,
        first_endings,
        last: Some(32),
    };
    phrasing.top_endings(&phrasing.divide())
}

#[test]
fn a_phrase_ending_in_a_later_ending_is_measured_without_the_first_ending() {
    assert_eq!(heard_length(&first_ending(), 0.0, 20.0), 16.0);
}

#[test]
fn a_first_ending_counts_in_a_phrase_length_until_its_later_ending_begins() {
    assert_eq!(heard_length(&first_ending(), 0.0, 19.0), 19.0);
}

#[test]
fn a_phrase_after_the_music_before_a_first_ending_begins_in_the_later_ending() {
    assert_eq!(heard_start(&first_ending(), Some(15), 21.0), 20);
}

#[test]
fn an_ending_in_a_first_ending_is_replaced_once_the_later_ending_begins() {
    assert!(is_replaced(&first_ending(), 16, 20.0));
}

#[test]
fn an_ending_in_a_first_ending_stands_before_the_later_ending_begins() {
    assert!(!is_replaced(&first_ending(), 16, 19.0));
}

#[test]
fn the_phrase_before_a_later_ending_is_the_last_heard_before_the_first_ending() {
    let candidates = quarters(24);
    assert_eq!(heard_previous(&first_ending(), &candidates, &[8, 16, 20]), vec![None, Some(0), Some(0)]);
}

#[test]
fn both_endings_end_the_phrase_that_the_repeat_closes() {
    assert_eq!(top_endings(&first_ending()), vec![16, 20, 32]);
}

#[test]
fn read_as_written_a_second_ending_after_its_first_makes_too_short_a_phrase() {
    assert_eq!(top_endings(&[]), vec![16, 32]);
}
