use super::*;
use harmo::engine::hypothesis::Hypothesis;

fn key(tonic: &str, mode: &str) -> Key {
    Key::parse(tonic, mode).unwrap()
}

fn function(tonic: &str, category: Category) -> Function {
    Function { key: key(tonic, "major"), tonicized: None, category }
}

fn hypothesis(unit: Function, previous: KeyHypothesisId) -> Hypothesis<Function, ChordHypothesisId> {
    let none = ChordHypothesisId::NONE;
    Hypothesis { parent: KeyHypothesisId::NONE, previous, reads: none, unit }
}

/// Slice 0 holds a diatonic chord in C. Slice 1 holds an applied chord in C after it,
/// a borrowed chord in G after nothing, and an applied chord in D after nothing.
fn census() -> SearchCensus {
    let mut store = KeyStore::new();
    store.begin_slice();
    let first = store.push(hypothesis(function("C", Category::Diatonic), KeyHypothesisId::NONE));
    store.begin_slice();
    store.push(hypothesis(function("C", Category::Applied), first));
    store.push(hypothesis(function("G", Category::Mixture), KeyHypothesisId::NONE));
    store.push(hypothesis(function("D", Category::Applied), KeyHypothesisId::NONE));
    let mut census = SearchCensus::default();
    census.add_slice(&store, store.ranking(0).unwrap());
    census.add_slice(&store, Ranking::new(1, 4));
    census
}

#[test]
fn counts_the_hypotheses_held() {
    assert_eq!(census().beam.held, 4);
}

#[test]
fn counts_distinct_keys() {
    assert_eq!(census().beam.keys, 4);
}

#[test]
fn a_reading_not_diatonic_after_another_key_or_none_is_unprepared() {
    assert_eq!(census().beam.unprepared, 2);
}

#[test]
fn counts_the_hypotheses_by_category() {
    assert_eq!(census().beam.by_category, [1, 1, 0, 2]);
}

#[test]
fn a_key_two_fifths_from_the_best_is_remote() {
    assert_eq!(census().beam.remote, 1);
}

#[test]
fn the_relative_minor_is_not_remote() {
    assert!(!is_remote(key("C", "major"), key("A", "minor")));
}

#[test]
fn the_dominant_of_the_relative_minor_is_not_remote() {
    assert!(!is_remote(key("C", "major"), key("E", "minor")));
}

#[test]
fn the_parallel_key_is_not_remote() {
    assert!(!is_remote(key("C", "major"), key("C", "minor")));
}
