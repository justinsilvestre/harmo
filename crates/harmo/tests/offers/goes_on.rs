//! Tests of `harmo::offers::order::goes_on`.

use super::passage::{offered, offered_of};
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::{Slice, SliceNote};

/// Whether the reading is offered because its chord goes on at the moment.
fn goes_on(readings: &[(String, &'static str)], name: &str) -> bool {
    readings.iter().any(|(reading, step)| reading == name && *step == "offer.goes_on")
}

/// In m. 3 of cad-7-77b, the thirds C♯–E, B–D and A–C♯ sound on three beats of a bar over E. The E after B–D belongs to V⁷, which comes between two statements of I in A major.
#[test]
fn a_chord_goes_on_through_one_on_a_weaker_beat() {
    let readings = offered("cad-7-77b", 3.75, f64::INFINITY);
    assert!(readings.iter().any(|(name, _)| name == "V7 in A"), "{readings:?}");
    assert!(goes_on(&readings, "I in A"), "{readings:?}");
}

#[test]
fn a_chord_goes_on_through_another_only_once_it_is_heard_again() {
    let readings = offered("cad-7-77b", 3.75, 0.25);
    assert!(!goes_on(&readings, "I in A"), "{readings:?}");
}

/// On beat 3 of m. 28 of asc-10-18a, B♭–D goes to A♭–C and back within V⁷ of E♭ major.
#[test]
fn a_chord_goes_on_from_the_beat() {
    let readings = offered("asc-10-18a", 2.5, f64::INFINITY);
    assert!(goes_on(&readings, "V7 in Eb"), "{readings:?}");
}

/// In m. 2 of asc-15-13, F major sounds on the downbeat over C, and C and B♭ on beat 2, where B♭ goes on to A.
#[test]
fn a_chord_goes_on_from_a_stronger_beat() {
    let readings = offered("asc-15-13", 5.5, f64::INFINITY);
    assert!(goes_on(&readings, "I in F"), "{readings:?}");
}

/// In m. 1 of asc-15-2, the left hand breaks D major into F♯, D and A.
#[test]
fn a_chord_has_begun_where_its_notes_come_in_one_after_another() {
    let readings = offered("asc-15-2", 2.0, f64::INFINITY);
    assert!(goes_on(&readings, "V in G"), "{readings:?}");
}

/// In m. 17 of cad-9-29, D major is held in the upper voices while the bass goes on from D through E to F♯.
#[test]
fn a_chord_goes_on_in_held_notes() {
    let readings = offered("cad-9-29", 11.0, f64::INFINITY);
    assert!(goes_on(&readings, "V in g"), "{readings:?}");
}

/// In m. 17 of cad-9-29, F♯ begins the bar in the bass, and D follows on beat 2 under D major. Harmo also offers the chord over that F♯
/// there, but the bass that sounds names the chord first.
#[test]
fn a_chord_is_heard_over_the_bass_that_sounds_before_the_one_it_had() {
    let readings = offered("cad-9-29", 9.0, f64::INFINITY);
    let at = |name: &str| readings.iter().position(|(reading, _)| reading == name);
    assert!(goes_on(&readings, "V6 in g"), "{readings:?}");
    assert!(at("V in g") < at("V6 in g"), "{readings:?}");
}

/// In m. 129 of t01-11-13, rests come between the notes in octaves.
#[test]
fn a_chord_goes_on_in_a_silence() {
    let readings = offered("t01-11-13", 20.0, f64::INFINITY);
    assert!(goes_on(&readings, "i6 in eb"), "{readings:?}");
}

/// Bars of 2/4 in C major, one slice to a beat, each sounding the notes given by name and MIDI number.
fn in_c_major(beats: &[&[(&str, i32)]]) -> Vec<Slice> {
    let note = |&(name, midi): &(&str, i32)| SliceNote {
        tpc: tpc_from_name(name).unwrap(),
        midi,
        attacked: true,
        onset_level: 2,
        part: 0,
        voice: 1,
        melody: false,
    };
    let slice = |(index, notes): (usize, &&[(&str, i32)])| Slice {
        start: index as f64,
        duration: 1.0,
        notes: notes.iter().map(note).collect(),
        measure: index / 2,
        metric_level: if index % 2 == 0 { 4 } else { 2 },
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    beats.iter().enumerate().map(slice).collect()
}

const C_MAJOR: &[(&str, i32)] = &[("C", 48), ("E", 64), ("G", 67), ("C", 72)];
const G_MAJOR: &[(&str, i32)] = &[("G", 43), ("B", 62), ("D", 65), ("G", 70)];

/// As in mm. 147–149 of the finale of Mozart's K. 280: the dominant, its root alone with the note below it, and after a rest
/// its seventh alone.
#[test]
fn a_line_adds_the_seventh_to_the_dominant_before_it() {
    let below: &[(&str, i32)] = &[("F#", 42)];
    let root: &[(&str, i32)] = &[("G", 43)];
    let seventh: &[(&str, i32)] = &[("F", 77)];
    let slices = in_c_major(&[
        C_MAJOR,
        C_MAJOR,
        G_MAJOR,
        &[],
        below,
        root,
        &[],
        &[],
        seventh,
        seventh,
        C_MAJOR,
        C_MAJOR,
    ]);
    let readings = offered_of(&slices, 8, f64::INFINITY);
    assert!(goes_on(&readings, "V7 in C"), "{readings:?}");
}
