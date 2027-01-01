//! Tests of `harmo::readers::key_beneath`, on chords written out as they follow one another.

use harmo::pitch::tpc_from_name;
use harmo::readers::key_beneath::{ShownBy, Visit, visits};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;

/// A chord by its key, root, quality and bass.
type Written = (&'static str, &'static str, Quality, &'static str);

const TONIC: Written = ("D", "D", Quality::Major, "D");
const DOMINANT: Written = ("D", "A", Quality::DominantSeventh, "A");
const SUBDOMINANT: Written = ("D", "G", Quality::Major, "G");
const FIFTH_OF_III: Written = ("f#", "C#", Quality::Major, "C#");
const THIRD: Written = ("f#", "F#", Quality::Minor, "F#");
const FIFTH_OF_II: Written = ("e", "B", Quality::DominantSeventh, "D#");
const SECOND: Written = ("e", "E", Quality::Minor, "E");

fn key(name: &str) -> Key {
    let mode = if name.starts_with(char::is_lowercase) { "minor" } else { "major" };
    Key::parse(&(name[..1].to_uppercase() + &name[1..]), mode).unwrap()
}

fn line(chords: &[Written]) -> Vec<Label> {
    let tpc = |name: &str| tpc_from_name(name).unwrap();
    let label = |&(named, root, quality, bass): &Written| {
        Label::new(key(named), None, Chord::new(tpc(root), quality), tpc(bass))
    };
    chords.iter().map(label).collect()
}

/// Returns the keys visited, each with its home key.
fn found(chords: &[Written]) -> Vec<(String, String)> {
    visits(&line(chords)).iter().map(|visit| (visit.key.name(), visit.home.name())).collect()
}

fn within(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|&(visited, home)| (visited.to_string(), home.to_string())).collect()
}

fn first_visit(chords: &[Written]) -> Visit {
    visits(&line(chords)).remove(0)
}

/// Home, the third degree with its dominant, and home again.
const VISIT: [Written; 5] = [TONIC, SUBDOMINANT, FIFTH_OF_III, THIRD, DOMINANT];

#[test]
fn a_degree_with_its_own_dominant_is_visited_within_the_key_that_comes_back() {
    assert_eq!(found(&VISIT), within(&[("f#", "D")]));
}

#[test]
fn two_degrees_in_a_row_are_both_visited_within_the_key_that_comes_back() {
    let chords = [TONIC, FIFTH_OF_III, THIRD, FIFTH_OF_II, SECOND, DOMINANT];
    assert_eq!(found(&chords), within(&[("f#", "D"), ("e", "D")]));
}

#[test]
fn nothing_is_said_before_the_home_key_comes_back() {
    assert_eq!(found(&VISIT[..4]), []);
}

#[test]
fn a_visit_is_known_by_the_chord_at_which_the_home_key_comes_back() {
    assert_eq!(first_visit(&VISIT).known_by, Some(4));
}

#[test]
fn a_stretch_without_a_dominant_of_its_own_visits_nothing() {
    assert_eq!(found(&[TONIC, SUBDOMINANT, THIRD, DOMINANT]), []);
}

#[test]
fn a_dominant_that_is_a_chord_of_home_and_does_not_reach_its_goal_visits_nothing() {
    assert_eq!(found(&[TONIC, ("G", "D", Quality::Major, "D"), DOMINANT]), []);
}

#[test]
fn a_key_that_is_no_degree_of_home_is_not_heard_within_it() {
    let far = [("Ab", "Eb", Quality::DominantSeventh, "Eb"), ("Ab", "Ab", Quality::Major, "Ab")];
    assert_eq!(found(&[TONIC, SUBDOMINANT, far[0], far[1], DOMINANT]), []);
}

/// The dominant key closes and goes on to a chord on another root, so that it takes the place of home.
#[test]
fn a_key_that_closes_and_goes_on_is_a_change_of_key_and_no_visit() {
    let dominant_key = [
        ("A", "E", Quality::DominantSeventh, "E"),
        ("A", "A", Quality::Major, "A"),
        ("A", "F#", Quality::Minor, "F#"),
    ];
    assert_eq!(found(&[TONIC, dominant_key[0], dominant_key[1], dominant_key[2], TONIC]), []);
}

/// The formula iv–V–i of E minor, before C major settles.
const OPENING: [Written; 6] = [
    ("e", "A", Quality::Minor, "A"),
    ("e", "B", Quality::DominantSeventh, "B"),
    ("e", "E", Quality::Minor, "E"),
    ("C", "G", Quality::DominantSeventh, "G"),
    ("C", "C", Quality::Major, "C"),
    ("C", "F", Quality::Major, "F"),
];

#[test]
fn an_opening_away_from_the_tonic_is_heard_within_the_first_key_that_settles() {
    assert_eq!(first_visit(&OPENING).shown_by, ShownBy::Settling);
}

#[test]
fn an_opening_on_the_tonic_of_its_key_is_no_visit() {
    assert_eq!(found(&OPENING[2..]), []);
}

fn from_home(at: usize) -> String {
    first_visit(&VISIT).from_home(&line(&VISIT)[at])
}

#[test]
fn the_tonic_of_the_key_visited_is_a_degree_of_home() {
    assert_eq!(from_home(3), "iii");
}

#[test]
fn any_other_chord_of_the_key_visited_is_named_by_way_of_that_degree() {
    assert_eq!(from_home(2), "V/iii");
}

/// V–I of the subdominant's key goes straight to the tonic of home, which is its V.
#[test]
fn a_key_that_closes_and_goes_to_the_tonic_of_home_does_not_take_its_place() {
    let fourth = [
        ("G", "D", Quality::DominantSeventh, "D"),
        ("G", "G", Quality::Major, "G"),
        ("G", "D", Quality::Major, "D"),
    ];
    assert_eq!(found(&[TONIC, fourth[0], fourth[1], fourth[2], DOMINANT]), within(&[("G", "D")]));
}

#[test]
fn a_dominant_that_comes_after_the_stretch_does_not_point_to_its_key() {
    assert_eq!(
        found(&[TONIC, DOMINANT, SECOND, DOMINANT, TONIC, FIFTH_OF_II, DOMINANT]),
        within(&[("e", "D")])
    );
}

/// The first chord is the tonic of B minor, read as vi of D major.
#[test]
fn a_key_on_whose_tonic_the_music_opens_is_not_called_visited() {
    let sixth = ("D", "B", Quality::Minor, "B");
    let fifth_of_sixth = ("b", "F#", Quality::DominantSeventh, "F#");
    assert_eq!(found(&[sixth, DOMINANT, TONIC, SUBDOMINANT, fifth_of_sixth, DOMINANT]), []);
}

/// D major opens, and the key of its dominant settles.
const TO_THE_DOMINANT: [Written; 5] = [
    TONIC,
    SUBDOMINANT,
    ("A", "E", Quality::DominantSeventh, "E"),
    ("A", "A", Quality::Major, "A"),
    ("A", "F#", Quality::Minor, "F#"),
];

fn after_the_dominant(chords: &[Written]) -> Vec<Written> {
    [&TO_THE_DOMINANT, chords].concat()
}

#[test]
fn the_main_key_is_known_again_after_another_key_has_settled() {
    let visit = first_visit(&after_the_dominant(&[DOMINANT, TONIC]));
    assert_eq!(
        (visit.key.name(), visit.home.name(), visit.shown_by),
        ("A".into(), "D".into(), ShownBy::MainKey)
    );
}

#[test]
fn the_main_key_is_not_known_again_before_it_closes() {
    assert_eq!(found(&after_the_dominant(&[TONIC, DOMINANT])), []);
}

#[test]
fn the_chord_that_closes_the_main_key_is_the_one_that_shows_it() {
    assert_eq!(first_visit(&after_the_dominant(&[DOMINANT, TONIC])).known_by, Some(6));
}

#[test]
fn a_key_visited_within_another_is_heard_within_the_main_key_too() {
    let second =
        [("e", "B", Quality::DominantSeventh, "B"), SECOND, ("A", "E", Quality::DominantSeventh, "E")];
    let chords = after_the_dominant(&[&second[..], &[DOMINANT, TONIC]].concat());
    let homes: Vec<String> = visits(&line(&chords))
        .iter()
        .filter(|visit| visit.key == key("e"))
        .map(|visit| visit.home.name())
        .collect();
    assert_eq!(homes, ["A", "D"]);
}

/// The first chord is the tonic of B minor, read as vi of D major, which settles first.
#[test]
fn an_opening_triad_read_in_another_key_is_the_tonic_of_the_main_key_once_that_key_closes() {
    let sixth = ("D", "B", Quality::Minor, "B");
    let close = [("b", "F#", Quality::Major, "F#"), ("b", "B", Quality::Minor, "B")];
    assert_eq!(found(&[sixth, DOMINANT, TONIC, SUBDOMINANT, close[0], close[1]]), within(&[("D", "b")]));
}

/// The first chord is the dominant of D major. A major closes later, but isn't the main key.
#[test]
fn an_opening_dominant_that_goes_to_its_tonic_does_not_open_the_main_key() {
    let triad = ("D", "A", Quality::Major, "A");
    let chords = [&[triad][..], &TO_THE_DOMINANT, &[DOMINANT, TONIC]].concat();
    assert!(visits(&line(&chords)).iter().all(|visit| visit.shown_by != ShownBy::MainKey));
}

#[test]
fn a_chord_applied_to_a_degree_of_the_visited_key_is_named_by_the_degree_of_home() {
    let visit = first_visit(&VISIT);
    let applied = Label::new(
        key("f#"),
        Some(key("b")),
        Chord::new(tpc_from_name("F#").unwrap(), Quality::Major),
        tpc_from_name("F#").unwrap(),
    );
    assert_eq!((applied.figure().as_str(), visit.from_home(&applied).as_str()), ("V/iv", "V/vi"));
}

#[test]
fn the_tonic_triad_of_home_is_named_as_such() {
    let sixth = Label::new(
        key("f#"),
        None,
        Chord::new(tpc_from_name("D").unwrap(), Quality::Major),
        tpc_from_name("D").unwrap(),
    );
    assert_eq!(first_visit(&VISIT).from_home(&sixth), "I");
}

/// How a chord of F♯ minor is written as a reading in D major, where the readings have such a name.
fn read_from_home(root: &str, quality: Quality) -> Option<String> {
    let root = tpc_from_name(root).unwrap();
    let chord = Label::new(key("f#"), None, Chord::new(root, quality), root);
    Some(first_visit(&VISIT).read_from_home(&chord)?.figure())
}

#[test]
fn a_chord_that_prepares_the_dominant_of_the_degree_visited_is_read_by_way_of_it() {
    assert_eq!(read_from_home("G#", Quality::HalfDiminishedSeventh).as_deref(), Some("iiø7/iii"));
    assert_eq!(read_from_home("B", Quality::Minor).as_deref(), Some("iv/iii"));
}

#[test]
fn a_chord_that_the_books_name_by_way_of_no_degree_has_no_reading_from_home() {
    assert_eq!(read_from_home("A", Quality::Major), None);
}
