use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::practical::Category;
use harmo_bench::practical::Kind;
use harmo_bench::practical::tally::OfferedVerdict;
use harmo_bench::shared_reading::*;

fn label(key: &str, root: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
    Label::new(Key::parse(key, "major").unwrap(), None, chord, chord.root)
}

const DEFENSIBLE_KEY_RIGHT: OfferedVerdict =
    OfferedVerdict { kind: Kind::ChordBass, key: Category::Right, chord: Category::Defensible };

fn shared(verdicts: &[OfferedVerdict], labels: (&str, &str)) -> SharedReading {
    let mut shared = SharedReading::default();
    shared.add_frame(verdicts, (&label(labels.0, "G"), &label(labels.1, "G")));
    shared
}

#[test]
fn a_defensible_reading_does_not_keep_the_shared_reading() {
    assert_eq!(shared(&[DEFENSIBLE_KEY_RIGHT], ("C", "C")).kept[0], 0);
}

#[test]
fn each_layer_is_kept_on_its_own() {
    assert_eq!(shared(&[DEFENSIBLE_KEY_RIGHT], ("C", "C")).kept, [0, 1, 0]);
}

#[test]
fn experts_who_differ_in_key_still_share_the_chord() {
    assert_eq!(shared(&[], ("C", "G")).agreed, [0, 0, 1]);
}
