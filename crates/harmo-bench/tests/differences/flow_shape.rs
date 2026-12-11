use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::flow_shape::*;

fn tonic(key: &str, bass: &str) -> Option<Label> {
    let key = Key::parse(key, "major").unwrap();
    let chord = Chord::new(key.tonic, Quality::Major);
    Some(Label::new(key, None, chord, tpc_from_name(bass).unwrap()))
}

fn expert() -> Vec<Option<Label>> {
    vec![tonic("C", "C"), None, tonic("G", "G"), tonic("C", "C")]
}

#[test]
fn the_key_on_both_sides_is_the_excursion_not_taken() {
    let frames = expert();
    let shape = shape_of(&frames[2].unwrap(), frames[0].as_ref(), &NeighbourKeys::new(&frames), 2);
    assert_eq!(shape, BOTH_SIDES);
}

#[test]
fn the_following_key_is_the_next_key_taken_early() {
    let frames = expert();
    let shape = shape_of(&frames[0].unwrap(), frames[2].as_ref(), &NeighbourKeys::new(&frames), 0);
    assert_eq!(shape, NEXT_EARLY);
}

#[test]
fn another_bass_in_the_right_key_is_only_the_inversion() {
    let frames = expert();
    let shape = shape_of(&frames[0].unwrap(), tonic("C", "E").as_ref(), &NeighbourKeys::new(&frames), 0);
    assert_eq!(shape, ONLY_INVERSION);
}
