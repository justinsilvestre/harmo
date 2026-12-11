use harmo::engine::hypothesis::HypothesisId;
use harmo::engine::layers::ranking::*;

fn ranking() -> Ranking<()> {
    Ranking::new(3, 6)
}

#[test]
fn a_ranking_holds_its_hypotheses() {
    assert_eq!(ranking().len(), 3);
}

#[test]
fn a_ranking_gives_its_hypotheses_by_position() {
    assert_eq!(ranking().get(1), HypothesisId::new(4));
}

#[test]
fn a_ranking_begins_with_its_best_hypothesis() {
    assert_eq!(ranking().first(), Some(HypothesisId::new(3)));
}

#[test]
fn an_empty_ranking_has_no_best_hypothesis() {
    assert_eq!(Ranking::<()>::new(3, 3).first(), None);
}

#[test]
fn a_ranking_finds_the_position_of_a_hypothesis() {
    assert_eq!(ranking().position(HypothesisId::new(5)), Some(2));
}

#[test]
fn a_ranking_does_not_find_a_hypothesis_stored_at_another_slice() {
    assert_eq!(ranking().position(HypothesisId::new(6)), None);
}

#[test]
fn a_ranking_lists_its_hypotheses_best_first() {
    assert_eq!(ranking().iter().map(|h| h.0).collect::<Vec<_>>(), vec![3, 4, 5]);
}
