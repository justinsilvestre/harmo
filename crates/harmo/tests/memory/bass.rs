use harmo::memory::bass::*;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;

/// A slice of one quarter note at `start` sounding the notes given as (MIDI number, spelling).
fn slice(start: f64, notes: &[(i32, &str)]) -> Slice {
    let note = |&(midi, name): &(i32, &str)| SliceNote {
        tpc: tpc_from_name(name).unwrap(),
        midi,
        attacked: true,
        onset_level: 0,
        part: 0,
        voice: 1,
        melody: false,
    };
    Slice {
        start,
        duration: 1.0,
        notes: notes.iter().map(note).collect(),
        measure: 0,
        metric_level: 0,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    }
}

fn remembered(slices: &[Slice]) -> Vec<Option<i32>> {
    let params: Vec<f64> = BASS_HELD.params.iter().map(|p| p.default).collect();
    BassMemory::of_every_slice(slices, &params).iter().map(|m| m.remembered.map(|b| b.midi)).collect()
}

#[test]
fn a_low_note_is_remembered_under_a_left_hand_that_moves_up() {
    let slices = [slice(0.0, &[(31, "G")]), slice(1.0, &[(60, "C"), (64, "E")])];
    assert_eq!(remembered(&slices), [None, Some(31)]);
}

#[test]
fn a_lowest_note_within_the_leap_continues_the_bass_line() {
    let slices = [slice(0.0, &[(31, "G")]), slice(1.0, &[(36, "C"), (64, "E")])];
    assert_eq!(remembered(&slices), [None, None]);
}

#[test]
fn the_bass_is_remembered_through_a_short_silence() {
    let slices = [slice(0.0, &[(31, "G")]), slice(1.0, &[]), slice(2.0, &[(72, "C")])];
    assert_eq!(remembered(&slices), [None, Some(31), Some(31)]);
}

#[test]
fn the_bass_is_forgotten_after_the_span() {
    let slices = [slice(0.0, &[(31, "G")]), slice(1.0, &[(72, "C")]), slice(4.0, &[(72, "C")])];
    assert_eq!(remembered(&slices), [None, Some(31), None]);
}
