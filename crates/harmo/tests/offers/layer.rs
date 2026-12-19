use harmo::offers::layer::*;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::Quality;

#[test]
fn a_value_without_a_shortfall_is_never_offered() {
    let held = [(f32::NEG_INFINITY, 1), (2.0, 2)];
    assert_eq!(by_shortfall(held.into_iter(), 2.0, 100.0, 4), vec![(2, 0.0)]);
}

#[test]
fn shortfall_counts_the_best_holder() {
    let held = [(1.0, 1), (3.0, 1)];
    assert_eq!(by_shortfall(held.into_iter(), 3.0, 4.0, 4), vec![(1, 0.0)]);
}

#[test]
fn chord_name_writes_root_quality_and_inversion() {
    let chord =
        ChordName { root: tpc_from_name("Bb").unwrap(), quality: Quality::DominantSeventh, inversion: 1 };
    assert_eq!(chord.name(), "Bb Mm7 65");
}
