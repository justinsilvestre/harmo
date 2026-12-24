use harmo::pitch::tpc_from_name;
use harmo::score::bass_line::BassLine;
use harmo::score::slicing::{Slice, SliceNote};

/// Eighth-note slices, each given by the notes it strikes from the bass up as name, MIDI number and voice.
fn eighths(slices: &[&[(&str, i32, u16)]]) -> Vec<Slice> {
    let note = |&(name, midi, voice): &(&str, i32, u16)| SliceNote {
        tpc: tpc_from_name(name).unwrap(),
        midi,
        attacked: true,
        part: 0,
        voice,
        melody: false,
        onset_level: 1,
    };
    let slice = |(index, notes): (usize, &&[(&str, i32, u16)])| Slice {
        start: index as f64 / 2.0,
        duration: 0.5,
        notes: notes.iter().map(note).collect(),
        measure: index / 8,
        metric_level: if index % 2 == 0 { 2 } else { 1 },
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    slices.iter().enumerate().map(slice).collect()
}

fn midi_before(slices: &[Slice], at: usize) -> Vec<i32> {
    BassLine::around(slices, at).before().iter().map(|note| note.midi).collect()
}

/// An Alberti figure G–D–B–D under a melody, then C.
#[test]
fn a_note_that_returns_above_the_bass_of_a_broken_chord_is_left_out() {
    let top = ("G", 79, 1);
    let slices = eighths(&[
        &[("G", 43, 2), top],
        &[("D", 50, 2), top],
        &[("B", 47, 2), top],
        &[("D", 50, 2), top],
        &[("C", 48, 2), top],
    ]);
    assert!(!midi_before(&slices, 4).contains(&50));
}

#[test]
fn a_melody_note_sounding_alone_is_not_the_bass() {
    let slices = eighths(&[&[("G", 43, 2), ("B", 71, 1)], &[("D", 74, 1)], &[("C", 48, 2), ("C", 72, 1)]]);
    assert_eq!(midi_before(&slices, 2), vec![43]);
}
