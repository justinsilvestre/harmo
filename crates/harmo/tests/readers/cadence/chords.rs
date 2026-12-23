use harmo::engine::bass::Bass;
use harmo::engine::model::KeySegment;
use harmo::engine::model::{ChordSegment, Function};
use harmo::pitch::Tpc;
use harmo::pitch::tpc_from_name;
use harmo::readers::cadence::chords::*;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::key::Mode;

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

fn c_major() -> Key {
    Key::new(tpc("C"), Mode::Major)
}

/// The C major tonic triad in root position, opening on the first slice and lasting two quarter notes.
fn tonic() -> KeySegment {
    let bass = Bass { note: Some((36, tpc("C"))), ..Bass::default() };
    let chord = Chord::new(tpc("C"), Quality::Major);
    let heard = ChordSegment {
        chord,
        start: 0,
        duration: 2.0,
        members_heard: 0,
        bass,
        held_bass: None,
        listening: Default::default(),
    };
    KeySegment { heard, function: Function::diatonic(c_major()) }
}

fn note(name: &str, midi: i32, melody: bool) -> SliceNote {
    SliceNote { tpc: tpc(name), midi, attacked: true, part: 0, voice: 1, melody, onset_level: 4 }
}

/// Two half-beat slices: the accompaniment alone as the tonic arrives, then the accompaniment under the
/// melody's first note.
fn slices(accompaniment: &[(&str, i32)], melody: (&str, i32)) -> Vec<Slice> {
    let chord = || accompaniment.iter().map(|&(name, midi)| note(name, midi, false)).collect::<Vec<_>>();
    let slice = |start: f64, notes: Vec<SliceNote>| Slice {
        start,
        duration: 0.5,
        notes,
        measure: 0,
        metric_level: 4,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    let with_melody = [chord(), vec![note(melody.0, melody.1, true)]].concat();
    vec![slice(0.0, chord()), slice(0.5, with_melody)]
}

#[test]
fn a_melody_that_rests_at_the_arrival_closes_on_the_note_it_enters_on() {
    let slices = slices(&[("C", 60), ("E", 64)], ("C", 72));
    assert!(is_perfect(&slices, &tonic(), c_major()));
}

#[test]
fn a_melody_that_enters_on_the_fifth_under_a_higher_tonic_closes_imperfectly() {
    let slices = slices(&[("E", 64), ("C", 72)], ("G", 67));
    assert!(!is_perfect(&slices, &tonic(), c_major()));
}

#[test]
fn where_the_melody_sounds_at_the_arrival_the_highest_note_decides() {
    let mut slices = slices(&[("C", 72)], ("E", 64));
    slices[0].notes.push(note("E", 64, true));
    assert!(is_perfect(&slices, &tonic(), c_major()));
}

#[test]
fn where_the_melody_does_not_enter_the_highest_note_decides() {
    let mut slices = slices(&[("C", 60), ("E", 64)], ("C", 72));
    slices[1].notes.retain(|note| !note.melody);
    assert!(!is_perfect(&slices, &tonic(), c_major()));
}

/// The C major chord with its notes struck one at a time, each held.
fn broken(names: &[(&str, i32)]) -> Vec<Slice> {
    let slice = |count: usize| {
        let mut slice = slices(&[], ("C", 72))[0].clone();
        slice.start = 0.25 * count as f64;
        slice.notes = names[..=count].iter().map(|&(name, midi)| note(name, midi, false)).collect();
        slice.notes[..count].iter_mut().for_each(|held| held.attacked = false);
        slice
    };
    (0..names.len()).map(slice).collect()
}

#[test]
fn a_chord_broken_upward_from_its_bass_closes_on_its_top_note() {
    let slices = broken(&[("C", 48), ("E", 52), ("G", 55), ("C", 60), ("E", 64)]);
    assert!(!is_perfect(&slices, &tonic(), c_major()));
}

#[test]
fn a_chord_broken_upward_to_the_tonic_closes_perfectly() {
    let slices = broken(&[("C", 48), ("E", 52), ("G", 55), ("C", 60)]);
    assert!(is_perfect(&slices, &tonic(), c_major()));
}
