mod trace;

use harmo::pitch::tpc_from_name;
use harmo::readers::modulation::*;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;

const MAJOR: Quality = Quality::Major;

/// Builds a root-position chord read in a key, such as `("C", "G", MAJOR)` for V in C.
/// A key in lower case is minor.
fn chord(key: &str, root: &str, quality: Quality) -> Label {
    let mode = if key.starts_with(char::is_lowercase) { "minor" } else { "major" };
    let key = Key::parse(&key.to_uppercase(), mode).unwrap();
    let root = tpc_from_name(root).unwrap();
    Label::new(key, None, Chord::new(root, quality), root)
}

fn passages(chords: &[Label]) -> Vec<Passage> {
    key_changes(chords).iter().map(|change| change.passage).collect()
}

#[test]
fn the_common_chord_before_the_first_chord_of_the_new_key_alone_is_the_pivot() {
    let chords = [chord("C", "G", MAJOR), chord("C", "C", MAJOR), chord("G", "F#", Quality::Diminished)];
    assert_eq!(passages(&chords), vec![Passage::Pivot(1)]);
}

#[test]
fn a_reading_that_enters_the_new_key_on_the_common_chord_has_the_same_pivot() {
    let chords = [chord("C", "G", MAJOR), chord("G", "C", MAJOR), chord("G", "F#", Quality::Diminished)];
    assert_eq!(passages(&chords), vec![Passage::Pivot(1)]);
}

#[test]
fn of_several_common_chords_the_last_before_the_point_of_modulation_is_the_pivot() {
    let chords = [
        chord("C", "C", MAJOR),
        chord("G", "A", Quality::Minor),
        chord("G", "E", Quality::Minor),
        chord("G", "D", Quality::DominantSeventh),
    ];
    assert_eq!(passages(&chords), vec![Passage::Pivot(2)]);
}

#[test]
fn a_change_after_a_chord_of_the_old_key_alone_has_no_common_chord() {
    let chords = [chord("C", "F", MAJOR), chord("G", "D", MAJOR)];
    assert_eq!(passages(&chords), vec![Passage::NoCommonChord]);
}

#[test]
fn a_change_between_keys_on_one_tonic_is_a_change_of_mode() {
    let chords = [chord("C", "C", MAJOR), chord("c", "C", Quality::Minor)];
    assert_eq!(passages(&chords), vec![Passage::ChangeOfMode]);
}

#[test]
fn a_new_key_read_only_in_common_chords_takes_the_chord_before_the_change_as_pivot() {
    let chords = [chord("C", "A", Quality::Minor), chord("G", "G", MAJOR), chord("C", "F", MAJOR)];
    assert_eq!(key_changes(&chords)[0].passage, Passage::Pivot(0));
}

#[test]
fn a_reading_in_one_key_has_no_key_changes() {
    assert_eq!(key_changes(&[chord("C", "C", MAJOR), chord("C", "G", MAJOR)]), vec![]);
}
