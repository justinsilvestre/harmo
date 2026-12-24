//! Whether the notes bear out an authentic cadence that a history hears.

use harmo::pitch::tpc_from_name;
use harmo::readers::cadence::CadenceKind::{self, Iac, Pac};
use harmo::readers::cadence::borne_out::borne_out;
use harmo::score::slicing::{Slice, SliceNote};
use harmo::theory::key::{Key, Mode};

/// Quarter-note slices in 4/4 from a downbeat, each given by the notes it strikes, a voice each from the bass up, as name and
/// MIDI number.
fn quarters(slices: &[&[(&str, i32)]]) -> Vec<Slice> {
    let note = |(index, &(name, midi)): (usize, &(&str, i32))| SliceNote {
        tpc: tpc_from_name(name).unwrap(),
        midi,
        attacked: true,
        part: 0,
        // The highest note of each slice is in voice 1, the lowest in voice 4.
        voice: 4 - index as u16,
        melody: false,
        onset_level: 2,
    };
    let level = |index: usize| match index % 4 {
        0 => 4,
        2 => 3,
        _ => 2,
    };
    let slice = |(index, notes): (usize, &&[(&str, i32)])| Slice {
        start: index as f64,
        duration: 1.0,
        notes: notes.iter().enumerate().map(note).collect(),
        measure: index / 4,
        metric_level: level(index),
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    slices.iter().enumerate().map(slice).collect()
}

const I: &[(&str, i32)] = &[("C", 48), ("G", 55), ("E", 64), ("C", 72)];
const I_WITH_THIRD_ON_TOP: &[(&str, i32)] = &[("C", 48), ("G", 55), ("C", 60), ("E", 76)];
const II6: &[(&str, i32)] = &[("F", 53), ("A", 57), ("D", 62), ("F", 77)];
const V: &[(&str, i32)] = &[("G", 43), ("D", 50), ("B", 59), ("D", 74)];
const V6: &[(&str, i32)] = &[("B", 47), ("D", 50), ("G", 55), ("D", 74)];
const MINOR_I: &[(&str, i32)] = &[("C", 48), ("G", 55), ("Eb", 63), ("C", 72)];

/// What the notes say of the cadence heard to arrive in C major at the last chord.
fn decided(slices: &[&[(&str, i32)]], kind: CadenceKind) -> Result<usize, String> {
    let slices = quarters(slices);
    let key = Key::new(0, Mode::Major);
    borne_out(&slices, slices.len() - 1, (kind, key)).map_err(|why| format!("{}: {}", why.rule, why.found))
}

#[test]
fn a_bass_from_the_dominants_root_to_the_tonic_bears_out_a_perfect_cadence() {
    assert_eq!(decided(&[I, II6, V, V, I], Pac), Ok(4));
}

#[test]
fn an_inverted_dominant_names_the_moves_of_the_bass() {
    let why =
        "cadence.bass_fifth_to_first: the bass goes C–F–B–C, not from the root of the dominant to the tonic";
    assert_eq!(decided(&[I, II6, V6, I], Pac), Err(why.into()));
}

#[test]
fn a_melody_on_the_third_makes_no_perfect_cadence() {
    let why = "cadence.melody_settles: the melody settles on E, not on the tonic";
    assert_eq!(decided(&[I, II6, V, V, I_WITH_THIRD_ON_TOP], Pac), Err(why.into()));
}

#[test]
fn a_melody_on_the_third_makes_an_imperfect_cadence() {
    assert_eq!(decided(&[I, II6, V, V, I_WITH_THIRD_ON_TOP], Iac), Ok(4));
}

#[test]
fn an_imperfect_cadence_needs_a_phrase_to_close() {
    let why = "cadence.phrase_begun: the phrase began less than four quarter notes before";
    assert_eq!(decided(&[II6, V, I_WITH_THIRD_ON_TOP], Iac), Err(why.into()));
}

#[test]
fn a_minor_third_over_the_tonic_makes_no_cadence_in_major() {
    let why = "cadence.mode_heard: Eb is heard, not E";
    assert_eq!(decided(&[I, II6, V, V, MINOR_I], Pac), Err(why.into()));
}

#[test]
fn a_perfect_cadence_arrives_where_the_tonics_bass_is_struck() {
    let mut slices = quarters(&[I, II6, V, V, V, I]);
    slices[4].notes[0] = SliceNote { tpc: 0, midi: 48, ..slices[4].notes[0] };
    slices[5].notes[0].attacked = false;
    assert_eq!(borne_out(&slices, 5, (Pac, Key::new(0, Mode::Major))).unwrap(), 4);
}

#[test]
fn an_imperfect_cadence_needs_its_bass_struck_with_its_chord() {
    let mut slices = quarters(&[I, II6, V, V, V, I_WITH_THIRD_ON_TOP]);
    slices[4].notes[0] = SliceNote { tpc: 0, midi: 48, ..slices[4].notes[0] };
    slices[5].notes[0].attacked = false;
    let why = borne_out(&slices, 5, (Iac, Key::new(0, Mode::Major))).unwrap_err();
    assert_eq!(why.found, "the tonic's bass is not struck with its chord");
}

/// G2–B2–D3–G3 under a melody: the upper G belongs to the figure, whose bass is the lower one.
#[test]
fn a_figure_that_rises_from_the_dominants_root_to_its_octave_keeps_its_bass() {
    let top = ("D", 74);
    let figure: [&[(&str, i32)]; 4] = [
        &[("G", 43), ("B", 59), top],
        &[("B", 47), ("B", 59), top],
        &[("D", 50), ("B", 59), top],
        &[("G", 55), ("B", 59), top],
    ];
    let mut slices = quarters(&[I, figure[0], figure[1], figure[2], figure[3], I]);
    slices[2..5].iter_mut().for_each(|slice| slice.metric_level = 1);
    slices.iter_mut().for_each(|slice| slice.notes[0].voice = 4);
    assert_eq!(borne_out(&slices, 5, (Pac, Key::new(0, Mode::Major))).unwrap(), 5);
}

/// The melody carries the bass while the left hand rests, as at the end of a phrase in Beethoven's op. 49/1.
#[test]
fn the_upper_of_two_voices_is_the_melody_though_it_is_the_lowest_elsewhere() {
    let slices = quarters(&[I, II6, V, V, &[("C", 48), ("C", 72)], &[("G", 67), ("E", 76)]]);
    let mut slices = slices;
    slices[4].notes[1].voice = 3;
    slices[5].notes[0].voice = 3;
    assert_eq!(borne_out(&slices, 4, (Pac, Key::new(0, Mode::Major))).unwrap(), 4);
}
