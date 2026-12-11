use harmo::pitch::tpc_from_name;
use harmo::readers::modulation::key_changes;
use harmo::readers::modulation::trace::*;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;

fn chord(key: &str, root: &str, quality: Quality) -> Label {
    let key = Key::parse(key, "major").unwrap();
    let root = tpc_from_name(root).unwrap();
    Label::new(key, None, Chord::new(root, quality), root)
}

fn findings(chords: &[Label]) -> Vec<String> {
    let change = key_changes(chords)[0];
    trace_key_change(&change, chords).into_iter().map(|finding| finding.found).collect()
}

#[test]
fn a_pivot_is_traced_to_the_point_of_modulation_and_named_in_both_keys() {
    let chords = [chord("C", "C", Quality::Major), chord("G", "D", Quality::DominantSeventh)];
    assert_eq!(
        findings(&chords),
        vec![
            "V7 in G (DMm7) is the first chord read in G that does not belong to both C and G",
            "the chord before it, CM, belongs to both keys: I in C and IV in G"
        ]
    );
}

#[test]
fn a_pivot_read_as_an_applied_chord_keeps_that_numeral_in_its_own_key() {
    let (c, f) = (Key::parse("C", "major").unwrap(), Key::parse("F", "major").unwrap());
    let root = tpc_from_name("C").unwrap();
    let applied = Label::new(c, Some(f), Chord::new(root, Quality::Major), root);
    let chords = [applied, chord("F", "C", Quality::DominantSeventh)];
    assert_eq!(findings(&chords)[1], "the chord before it, CM, belongs to both keys: V/IV in C and V in F");
}

#[test]
fn a_pivot_read_in_the_new_key_keeps_that_numeral_there() {
    let (c, f) = (Key::parse("C", "major").unwrap(), Key::parse("F", "major").unwrap());
    let root = tpc_from_name("F").unwrap();
    let applied =
        Label::new(f, Some(Key::parse("B-", "major").unwrap()), Chord::new(root, Quality::Major), root);
    let chords = [chord("C", "G", Quality::Major), applied, chord("F", "C", Quality::DominantSeventh)];
    assert_eq!((figure_in(&chords[1], c), figure_in(&chords[1], f)), ("IV".into(), "V/IV".into()));
}

#[test]
fn a_change_without_a_pivot_names_the_chord_that_is_not_common() {
    let chords = [chord("C", "F", Quality::Major), chord("G", "D", Quality::Major)];
    assert_eq!(findings(&chords)[1], "the chord before it, FM (IV in C), does not belong to both keys");
}
