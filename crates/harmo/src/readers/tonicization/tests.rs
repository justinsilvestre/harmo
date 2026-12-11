use super::trace::trace_tonicization;
use super::*;
use crate::pitch::tpc_from_name;

const MAJOR: Quality = Quality::Major;
const SEVENTH: Quality = Quality::DominantSeventh;

fn key(name: &str) -> Key {
    let mode = if name.starts_with(char::is_lowercase) { "minor" } else { "major" };
    Key::parse(&name.to_uppercase(), mode).unwrap()
}

/// Builds a chord read in a key, such as `("C", "G", MAJOR)` for V in C. A key in lower case is minor.
fn chord(in_key: &str, root: &str, quality: Quality) -> Label {
    let root = tpc_from_name(root).unwrap();
    Label::new(key(in_key), None, Chord::new(root, quality), root)
}

/// Builds a chord of C applied to a key, over the given bass.
fn applied(to: &str, root: &str, quality: Quality, bass: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    Label::new(key("C"), Some(key(to)), chord, tpc_from_name(bass).unwrap())
}

/// Lists a reading's tonicizations as (first chord, last chord, key around, tonicized key).
fn found(chords: &[Label]) -> Vec<(usize, usize, String, String)> {
    let named = |t: &Tonicization| (t.first, t.last, t.home.name(), t.key.name());
    tonicizations(chords).iter().map(named).collect()
}

fn area(first: usize, last: usize, home: &str, key: &str) -> (usize, usize, String, String) {
    (first, last, home.to_string(), key.to_string())
}

/// C, then G entered and left at once with nothing to confirm it, then C.
fn brief_turn_to_g() -> Vec<Label> {
    vec![chord("C", "C", MAJOR), chord("G", "D", SEVENTH), chord("G", "G", MAJOR), chord("C", "C", MAJOR)]
}

#[test]
fn a_reading_in_one_key_without_applied_chords_tonicizes_nothing() {
    assert_eq!(found(&[chord("C", "C", MAJOR), chord("C", "G", MAJOR), chord("C", "C", MAJOR)]), vec![]);
}

#[test]
fn an_applied_chord_and_the_tonic_it_reaches_in_root_position_form_one_tonicization() {
    let chords = [chord("C", "C", MAJOR), applied("G", "D", SEVENTH, "D"), chord("C", "G", MAJOR)];
    assert_eq!(found(&chords), vec![area(1, 2, "C", "G")]);
}

#[test]
fn a_tonic_reached_from_an_inverted_applied_dominant_stays_outside_the_tonicization() {
    let chords = [chord("C", "C", MAJOR), applied("G", "D", SEVENTH, "F#"), chord("C", "G", MAJOR)];
    assert_eq!(found(&chords), vec![area(1, 1, "C", "G")]);
}

#[test]
fn neighboring_chords_applied_to_one_key_form_one_tonicization() {
    let chords = [applied("G", "F#", Quality::Diminished, "A"), applied("G", "D", SEVENTH, "F#")];
    assert_eq!(found(&chords), vec![area(0, 1, "C", "G")]);
}

#[test]
fn chords_applied_to_different_keys_are_separate_tonicizations() {
    let chords = [applied("d", "A", SEVENTH, "C#"), applied("G", "D", SEVENTH, "F#")];
    assert_eq!(found(&chords), vec![area(0, 0, "C", "d"), area(1, 1, "C", "G")]);
}

#[test]
fn a_key_area_entered_and_left_at_once_for_the_same_key_lies_within_that_key() {
    assert_eq!(found(&brief_turn_to_g()), vec![area(1, 2, "C", "G")]);
}

#[test]
fn a_key_area_that_confirms_its_key_and_goes_on_in_it_is_a_modulation() {
    let mut chords = brief_turn_to_g();
    chords.insert(3, chord("G", "C", MAJOR));
    assert_eq!(found(&chords), vec![]);
}

#[test]
fn a_key_area_left_for_a_third_key_is_a_modulation() {
    let mut chords = brief_turn_to_g();
    chords[3] = chord("a", "A", Quality::Minor);
    assert_eq!(found(&chords), vec![]);
}

#[test]
fn a_change_of_mode_and_back_tonicizes_nothing() {
    let chords = [chord("C", "C", MAJOR), chord("c", "C", Quality::Minor), chord("C", "C", MAJOR)];
    assert_eq!(found(&chords), vec![]);
}

#[test]
fn the_key_between_two_nested_areas_is_not_nested_in_them() {
    let chords: Vec<Label> = ["C", "G", "C", "G", "C"].iter().map(|key| chord(key, "G", MAJOR)).collect();
    assert_eq!(found(&chords), vec![area(1, 1, "C", "G"), area(3, 3, "C", "G")]);
}

#[test]
fn an_applied_chord_that_leads_into_a_brief_area_of_its_key_joins_the_area() {
    let mut chords = brief_turn_to_g();
    chords.insert(1, applied("G", "D", SEVENTH, "F#"));
    assert_eq!(found(&chords), vec![area(1, 3, "C", "G")]);
}

#[test]
fn a_tonicization_is_named_by_the_degree_of_its_tonic_in_the_key_around_it() {
    assert_eq!(tonicizations(&brief_turn_to_g())[0].degree(), "V");
}

#[test]
fn a_minor_key_is_named_by_a_numeral_in_lower_case() {
    let chords = [applied("d", "A", SEVENTH, "A")];
    assert_eq!(tonicizations(&chords)[0].degree(), "ii");
}

#[test]
fn the_trace_of_applied_chords_names_them_and_the_tonic_they_reach() {
    let chords = [applied("G", "D", SEVENTH, "D"), chord("C", "G", MAJOR)];
    let trace = trace_tonicization(&tonicizations(&chords)[0], &chords);
    assert_eq!(
        trace[0].found,
        "V7/V in C is applied to G, the key of V; the V that follows is the tonic triad of G \
         in root position, reached from a root-position dominant of G"
    );
}

#[test]
fn the_trace_of_a_brief_key_area_says_that_its_key_is_not_confirmed() {
    let chords = brief_turn_to_g();
    let trace = trace_tonicization(&tonicizations(&chords)[0], &chords);
    assert!(trace[0].found.starts_with("the reading leaves C for G and is back in C after 2 chords"));
}
