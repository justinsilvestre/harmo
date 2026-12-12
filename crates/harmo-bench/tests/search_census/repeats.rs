use harmo::engine::bass::Bass;
use harmo::engine::hypothesis::{Hypothesis, HypothesisId};
use harmo::engine::layers::Layers;
use harmo::engine::model::{ChordSegment, Function};
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo_bench::search_census::repeats::{Repeats, count_repeats};

fn segment(start: u32) -> ChordSegment {
    let chord = Chord::new(tpc_from_name("C").unwrap(), Quality::Major);
    ChordSegment {
        chord,
        start,
        duration: 1.0,
        members_heard: 0b111,
        bass: Bass::default(),
        held_bass: None,
        listening: Default::default(),
    }
}

fn in_key(tonic: &str) -> Function {
    Function::diatonic(Key::parse(tonic, "major").unwrap())
}

/// A hypothesis after the hypotheses of the indices given, `NONE` for none.
fn linked<U, R>(parent: u32, previous: u32, reads: R, unit: U) -> Hypothesis<U, R> {
    let (parent, previous) = (HypothesisId::new(parent), HypothesisId::new(previous));
    Hypothesis { parent, previous, reads, unit, score: 0.0, admitted: None }
}

const NONE: u32 = u32::MAX;

/// A C major chord heard in C on slice 0, and on slice 1, in the beam, both carried on and begun again
/// in the key that `again` names.
fn repeats(again: &str) -> Repeats {
    let mut layers = Layers::default();
    layers.chord.begin_slice();
    layers.key.begin_slice();
    let first_chord = layers.chord.push(linked(NONE, NONE, 0, segment(0)));
    let first = layers.key.push(linked(NONE, NONE, first_chord, in_key("C")));
    layers.chord.begin_slice();
    layers.key.begin_slice();
    let carried = layers.chord.push(linked(first_chord.0, NONE, 1, segment(0)));
    let begun = layers.chord.push(linked(first_chord.0, first_chord.0, 1, segment(1)));
    layers.key.push(linked(first.0, NONE, carried, in_key("C")));
    layers.key.push(linked(first.0, first.0, begun, in_key(again)));
    count_repeats(&layers).0
}

#[test]
fn a_chord_begun_again_with_the_same_label_repeats_the_hearing() {
    assert_eq!(repeats("C").same_labels, 1);
}

#[test]
fn a_chord_begun_again_has_segments_of_its_own() {
    assert_eq!(repeats("C").same_segments, 0);
}

#[test]
fn a_chord_begun_again_in_another_key_repeats_nothing() {
    assert_eq!(repeats("G").same_labels, 0);
}
