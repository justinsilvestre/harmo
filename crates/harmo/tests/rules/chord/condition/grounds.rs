//! That each rule for chords names the notes it went by.

use super::{Spec, chord, hear_with_grounds, slices};
use harmo::pitch::tpc_from_name;
use harmo::rules::chord::condition::RuledBy;
use harmo::rules::chord::condition::change::Away;
use harmo::rules::chord::condition::stated::Unstated;
use harmo::rules::chord::condition::stray::{StrayBy, stray_note};
use harmo::rules::grounds::HeardNote;
use harmo::score::slicing::Slice;
use harmo::theory::chord::{Chord, Quality};

const C_MAJOR: [Spec; 3] = [("C", 48, 1, true), ("E", 64, 2, true), ("G", 67, 3, true)];
const D_MINOR: [Spec; 3] = [("D", 50, 1, true), ("F", 65, 2, true), ("A", 69, 3, true)];

fn c_major() -> Chord {
    chord("C", Quality::Major)
}

/// Returns what rules a chord out by the last slice, heard from the first.
fn ruled_by(slices: &[Slice], chord: Chord) -> RuledBy {
    hear_with_grounds(slices, chord, 0, slices.len() - 1).expect_err("the notes rule the chord out")
}

/// The slice and MIDI number of each note.
fn places(slices: &[Slice], notes: impl IntoIterator<Item = HeardNote>) -> Vec<(usize, i32)> {
    notes.into_iter().map(|note| (note.slice(), note.note(slices).midi)).collect()
}

fn held(spec: Spec) -> Spec {
    (spec.0, spec.1, spec.2, false)
}

#[test]
fn a_silent_member_is_named() {
    let slices = slices(&[(0.0, &[("G", 43, 1, true), ("B", 59, 2, true), ("D", 62, 3, true)])]);
    let RuledBy::Unstated(unstated) = ruled_by(&slices, chord("G", Quality::DominantSeventh)) else {
        panic!("another rule");
    };
    assert_eq!(unstated.member(), tpc_from_name("F").unwrap());
}

#[test]
fn a_note_that_sounds_a_member_altered_is_named() {
    let slices = slices(&[(0.0, &[("D", 50, 1, true), ("F#", 54, 2, true), ("A", 57, 3, true)])]);
    let RuledBy::Unstated(Unstated::Altered { member, by }) = ruled_by(&slices, chord("D", Quality::Minor))
    else {
        panic!("another rule");
    };
    assert_eq!((member, places(&slices, by.notes())), (tpc_from_name("F").unwrap(), vec![(0, 54)]));
}

#[test]
fn a_note_that_fits_no_kind_is_named_with_the_note_it_is_left_for() {
    let slices = slices(&[
        (0.0, &[C_MAJOR.as_slice(), &[("F", 77, 4, true)]].concat()),
        (1.0, &[held(C_MAJOR[0]), held(C_MAJOR[1]), held(C_MAJOR[2]), ("C", 84, 4, true)]),
    ]);
    let by = hear_with_grounds(&slices, c_major(), 0, 0).unwrap_err();
    assert_eq!(places(&slices, by.notes()), [(0, 77), (1, 84)]);
}

#[test]
fn a_note_that_anticipates_no_chord_is_named_with_those_around_it() {
    let held = || C_MAJOR.map(held);
    let slices = slices(&[
        (0.0, &[C_MAJOR.as_slice(), &[("C", 72, 4, true)]].concat()),
        (0.5, &[held().as_slice(), &[("A", 81, 4, true)]].concat()),
        (1.0, &[held().as_slice(), &[("E", 76, 4, true)]].concat()),
    ]);
    assert_eq!(places(&slices, ruled_by(&slices, c_major()).notes()), [(0, 72), (1, 81), (2, 76)]);
}

#[test]
fn another_chord_over_a_leaping_bass_is_named_with_its_notes_and_the_leap() {
    let a_minor = [("A", 45, 1, true), ("C", 60, 2, true), ("E", 64, 3, true)];
    let slices = slices(&[(0.0, &C_MAJOR), (1.0, &a_minor)]);
    let RuledBy::ChangeByLeap(change) = ruled_by(&slices, c_major()) else { panic!("another rule") };
    assert_eq!(change.other.chord, chord("A", Quality::Minor));
    assert_eq!(places(&slices, change.other.notes.iter()), [(1, 45), (1, 60), (1, 64)]);
    assert_eq!(places(&slices, [change.bass].into_iter().chain(change.before)), [(1, 45), (0, 48)]);
}

#[test]
fn a_bass_that_enters_under_another_chord_is_named_with_the_last_note_before_its_rest() {
    let upper = [held(C_MAJOR[1]), held(C_MAJOR[2])];
    let slices = slices(&[(0.0, &C_MAJOR), (1.0, &upper), (2.0, &D_MINOR)]);
    let RuledBy::ChangeAfterRest(change) = ruled_by(&slices, c_major()) else { panic!("another rule") };
    assert_eq!(places(&slices, [change.bass].into_iter().chain(change.before)), [(2, 50), (0, 48)]);
}

#[test]
fn a_bass_that_moves_before_the_chord_returns_is_named_with_the_note_that_lingers() {
    let after = [("E", 52, 1, true), ("G", 67, 2, true), held(D_MINOR[2])];
    let slices = slices(&[(0.0, &C_MAJOR), (1.0, &D_MINOR), (2.0, &after)]);
    let RuledBy::ChangeNotReturned(change) = ruled_by(&slices, c_major()) else { panic!("another rule") };
    let Away::Lingers(lingers) = change.away else { panic!("{:?}", change.away) };
    assert_eq!(places(&slices, [change.bass, lingers]), [(2, 52), (2, 69)]);
}

#[test]
fn a_note_that_keeps_a_chord_from_being_offered_is_named_with_what_shows_it_stays() {
    let mut slices = slices(&[
        (0.0, &[("G", 43, 1, true), ("B", 59, 2, true), ("D", 62, 3, true)]),
        (2.0, &[("D", 50, 1, true), ("F#", 66, 3, true), ("A", 69, 4, true)]),
        (4.0, &[("G", 43, 1, true)]),
    ]);
    slices[1].metric_level = 2;
    let stray = stray_note(&slices, c_major(), (1, 1), 1).unwrap();
    let StrayBy::ChordNotSuggested(by) = stray.by else { panic!("another rule") };
    assert_eq!(
        places(&slices, [stray.note, by.with].into_iter().chain(by.next)),
        [(1, 50), (1, 66), (2, 43)]
    );
}
