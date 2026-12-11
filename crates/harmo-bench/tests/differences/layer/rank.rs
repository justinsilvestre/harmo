use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::layer::rank::*;
use harmo_bench::offer::layer::OfferLayer;

fn label(key: &str, root: &str) -> Label {
    let root = tpc_from_name(root).unwrap();
    Label::new(Key::parse(key, "major").unwrap(), None, Chord::new(root, Quality::Major), root)
}

/// Three hypotheses in C major ahead of one in G major.
fn held() -> Vec<(f32, Label)> {
    vec![(0.0, label("C", "C")), (-1.0, label("C", "G")), (-2.0, label("C", "F")), (-3.0, label("G", "D"))]
}

#[test]
fn a_key_is_ranked_among_distinct_keys() {
    assert_eq!(rank_among(&held(), OfferLayer::Key, &label("G", "G")).map(|r| r.rank), Some(2));
}

#[test]
fn a_reading_is_ranked_by_the_best_hypothesis_holding_it() {
    let rank = rank_among(&held(), OfferLayer::Key, &label("G", "G"));
    assert_eq!(rank.map(|r| r.shortfall), Some(3.0));
}

#[test]
fn a_whole_reading_is_ranked_among_distinct_whole_readings() {
    assert_eq!(rank_among(&held(), OfferLayer::Joint, &label("C", "F")).map(|r| r.rank), Some(3));
}

#[test]
fn a_root_is_ranked_among_distinct_roots() {
    let rank = rank_by(&held(), |a, b| a.root == b.root, &label("G", "F"));
    assert_eq!(rank.map(|r| r.rank), Some(3));
}

#[test]
fn a_reading_no_hypothesis_holds_has_no_rank() {
    assert_eq!(rank_among(&held(), OfferLayer::Chord, &label("C", "E")), None);
}
