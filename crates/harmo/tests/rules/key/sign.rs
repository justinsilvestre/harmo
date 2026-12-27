//! What the search for a sign of a new key reports: the sign with the notes it was found by, or why there is none.

use harmo::engine::model::{Category, Function, Reading};
use harmo::engine::test_layers::slice_of;
use harmo::pitch::{Tpc, tpc_from_name};
use harmo::rules::key::sign::{NoSign, NotesAhead, Sign, SignFound, sign_of_heard};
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

/// What is found of a sign from C major, for a case.
fn found((previous, next, notes): &Case) -> Result<SignFound, NoSign> {
    let slices = [slice_of(0.0, notes)];
    let heard = (&slices[..], 0, &NotesAhead::default());
    sign_of_heard(Some(key("C", "major")), *previous, (next, next.chord.root), heard)
}

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

#[test]
fn a_sign_names_the_notes_it_was_found_by() {
    let signs: Vec<_> = cases().iter().map(|case| found(case).map(|found| found.sign)).collect();
    let expected = [
        Ok(Sign::PointOfModulation),
        Err(NoSign::NoneOf),
        Ok(Sign::CommonChordBeforeAccidental),
        Ok(Sign::TonicAfterDominant),
        Err(NoSign::ForeignSilent(tpc("F#"))),
        Ok(Sign::PointOfModulation),
    ];
    assert_eq!(signs, expected);
    let notes = |place: usize| {
        let found = found(&cases()[place]).unwrap();
        found.notes().map(|note| note.tpc()).collect::<Vec<_>>()
    };
    assert_eq!(notes(0), [tpc("F#")]);
    assert_eq!(notes(2), [tpc("F#")]);
}

/// Each case with only the notes that its sign names gives the same sign, and the one where a note is silent, with that note
/// besides, gives a sign or another reason.
#[test]
fn a_sign_stands_by_its_notes_alone() {
    for (previous, next, notes) in cases() {
        match found(&(previous, next, notes.clone())) {
            Ok(sign) => {
                let is_named = |name: &str| sign.notes().any(|note| note.tpc() == tpc(name));
                let named = notes.into_iter().filter(|(name, _)| is_named(name)).collect();
                assert_eq!(found(&(previous, next, named)).map(|found| found.sign), Ok(sign.sign));
            }
            Err(NoSign::ForeignSilent(member)) => {
                assert_eq!(member, tpc("F#"));
                let with = notes.into_iter().chain([("F#", 66)]).collect();
                assert_ne!(found(&(previous, next, with)), Err(NoSign::ForeignSilent(member)));
            }
            Err(why) => assert_eq!(why, NoSign::NoneOf),
        }
    }
}
