use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::alternative_kinds::*;
use harmo_bench::offered::counts::OfferedCounts;
use harmo_bench::practical::counts::not_acceptable;
use harmo_bench::practical::tally::OfferedVerdict;
use harmo_bench::practical::{Category, Kind};

fn label(key: &str, mode: &str, root: &str) -> Label {
    let root = tpc_from_name(root).unwrap();
    Label::new(Key::parse(key, mode).unwrap(), None, Chord::new(root, Quality::Major), root)
}

const ACCEPTABLE: OfferedVerdict =
    OfferedVerdict { kind: Kind::ChordBass, key: Category::Right, chord: Category::Defensible };
const UNEXPLAINED: OfferedVerdict =
    OfferedVerdict { kind: Kind::UnexplainedChord, key: Category::Right, chord: Category::Unexplained };

fn tally(frames: &[(&[Label], &[OfferedVerdict])]) -> AlternativeTally {
    let mut tally = AlternativeTally::default();
    frames.iter().for_each(|frame| tally.add_frame(*frame));
    tally
}

#[test]
fn an_alternative_in_the_relative_key_with_the_same_chord_is_a_key_difference() {
    let offered = [label("C", "major", "C"), label("A", "minor", "C")];
    let tally = tally(&[(&offered, &[ACCEPTABLE, UNEXPLAINED])]);
    assert_eq!(tally.kinds["key: relative"].unexplained(), 1);
}

#[test]
fn a_misordered_moment_counts_by_how_the_unexplained_reading_differs_from_the_acceptable_one() {
    let offered = [label("C", "major", "G"), label("C", "major", "C"), label("G", "major", "D")];
    let tally = tally(&[(&offered, &[UNEXPLAINED, UNEXPLAINED, ACCEPTABLE])]);
    assert_eq!(tally.kinds["key and chord: a fifth apart"].misordered, 1);
}

#[test]
fn the_kinds_add_up_to_the_bench_counts() {
    let (c, g, a) = (label("C", "major", "C"), label("C", "major", "G"), label("A", "minor", "C"));
    let frames: [(&[Label], &[OfferedVerdict]); 3] = [
        (&[c, g, a], &[UNEXPLAINED, ACCEPTABLE, UNEXPLAINED]),
        (&[g, c], &[ACCEPTABLE, UNEXPLAINED]),
        (&[], &[]),
    ];
    let mut bench = OfferedCounts::default();
    frames.iter().for_each(|(_, verdicts)| bench.add_frame(verdicts, false));
    let total = tally(&frames).total();
    let ours = (total.whole, total.chord_unexplained, total.misordered);
    assert_eq!(ours, (bench.alternatives.whole, not_acceptable(&bench.alternatives.chord), bench.misordered));
}
