//! The tests that `sign_found` reports for the trace of `harmo explain --trace` agree with the sign it returns.

use harmo::engine::model::{Category, Function, Reading};
use harmo::engine::test_layers::slice_of;
use harmo::pitch::tpc_from_name;
use harmo::rules::key::sign::{SignTest, sign_found, sign_of};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;

fn key(tonic: &str, mode: &str) -> Key {
    Key::parse(tonic, mode).unwrap()
}

fn chord(root: &str, quality: Quality) -> Chord {
    Chord::new(tpc_from_name(root).unwrap(), quality)
}

fn diatonic(chord: Chord, key: Key) -> Reading {
    Reading { chord, function: Function::diatonic(key) }
}

/// A reading tried, with the reading before it and the notes of its slice.
type Case = (Option<Reading>, Reading, Vec<(&'static str, i32)>);

/// Readings tried after C major, each with the notes of its slice and the reading before it.
fn cases() -> Vec<Case> {
    let g = key("G", "major");
    let applied = Function { key: key("C", "major"), tonicized: Some(g), category: Category::Applied };
    let d7 = Reading { chord: chord("D", Quality::DominantSeventh), function: applied };
    vec![
        (None, diatonic(chord("F#", Quality::Diminished), g), vec![("F#", 54), ("A", 57), ("C", 60)]),
        (None, diatonic(chord("A", Quality::Minor), g), vec![("A", 57), ("C", 60), ("E", 64)]),
        (None, diatonic(chord("A", Quality::Minor), g), vec![("A", 57), ("C", 60), ("E", 64), ("F#", 66)]),
        (Some(d7), diatonic(chord("G", Quality::Major), g), vec![("G", 55), ("B", 59), ("D", 62)]),
        (None, diatonic(chord("F#", Quality::Diminished), g), vec![("A", 57), ("C", 60)]),
        (None, diatonic(chord("D", Quality::Major), g), vec![("D", 50), ("A", 57), ("F#", 66)]),
    ]
}

/// The sign found and the tests made, for each case.
fn found() -> Vec<(bool, Vec<(SignTest, bool)>)> {
    let held = Some(key("C", "major"));
    let found = |(previous, next, notes): (Option<Reading>, Reading, Vec<(&str, i32)>)| {
        let slices = [slice_of(0.0, &notes)];
        let mut tests = Vec::new();
        let sign = sign_found(held, previous, (&next, next.chord.root), (&slices, 0), &mut tests);
        assert_eq!(sign, sign_of(held, previous, (&next, next.chord.root), (&slices, 0)));
        (sign.is_some(), tests)
    };
    cases().into_iter().map(found).collect()
}

#[test]
fn a_sign_is_found_exactly_where_the_last_test_made_passed() {
    for (found, tests) in found() {
        assert_eq!(found, tests.last().is_some_and(|(_, passed)| *passed));
    }
}

/// Every sign tried before the last was not found. The test that the chord's foreign notes sound is no sign but a
/// condition of every sign, so it passes before them.
#[test]
fn every_sign_tried_before_the_last_was_not_found() {
    for (_, tests) in found() {
        let signs = tests[..tests.len() - 1].iter().filter(|(test, _)| *test != SignTest::ForeignSounds);
        assert!(signs.clone().all(|(_, passed)| !passed));
    }
}
