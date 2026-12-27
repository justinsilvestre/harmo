use harmo::engine::bass::Bass;
use harmo::engine::model::{ChordSegment, Function, KeySegment, Reading};
use harmo::engine::test_layers::{key_segment, slice_of};
use harmo::memory::key::Confirmation;
use harmo::offers::told::past::Past;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::Slice;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};

const C: [(&str, i32); 4] = [("C", 48), ("E", 64), ("G", 67), ("C", 72)];
const C_OVER_G: [(&str, i32); 4] = [("G", 43), ("E", 64), ("G", 67), ("C", 72)];
const D: [(&str, i32); 4] = [("D", 50), ("F#", 66), ("A", 69), ("D", 74)];
const F: [(&str, i32); 4] = [("F", 41), ("A", 60), ("C", 65), ("F", 77)];
const G: [(&str, i32); 4] = [("G", 43), ("B", 62), ("G", 67), ("D", 74)];

/// A major triad on `root` over `bass`, heard in C major for one slice.
fn chord(root: &str, bass: &str, start: u32) -> KeySegment {
    let tpc = |name| tpc_from_name(name).unwrap();
    let function = Function::diatonic(Key::new(tpc("C"), Mode::Major));
    let segment = key_segment(Reading { chord: Chord::new(tpc(root), Quality::Major), function });
    let bass = Bass { note: Some((40, tpc(bass))), ..Bass::default() };
    KeySegment { heard: ChordSegment { start, duration: 1.0, bass, ..segment.heard }, ..segment }
}

/// The slices of the notes given, from the third bar on, a fermata ending on the last but one where asked.
fn music(notes: &[&[(&str, i32)]], ends_phrase: bool) -> Vec<Slice> {
    let mut slices: Vec<Slice> =
        notes.iter().enumerate().map(|(i, notes)| slice_of(i as f64, notes)).collect();
    let last = slices.len() - 1;
    for (at, slice) in slices.iter_mut().enumerate() {
        slice.measure = at + 2;
        slice.metric_level = 4;
        slice.phrase = usize::from(ends_phrase && at == last);
    }
    slices
}

/// What is remembered once the chords have closed, each heard over one slice, before one more slice.
fn past(chords: &[KeySegment], slices: &[Slice]) -> Past {
    let opening = Past::opening(&chords[0], 1, slices);
    let after = |past: Past, (i, chord): (usize, &KeySegment)| past.after(chord, i + 1, slices);
    chords.iter().enumerate().skip(1).fold(opening, after)
}

#[test]
fn a_phrase_that_ends_on_the_tonic_confirms_the_key() {
    let slices = music(&[&F, &C, &F], true);
    let past = past(&[chord("F", "F", 0), chord("C", "C", 1)], &slices);
    assert_eq!(past.confirmation, Some(Confirmation::PhraseEnding(1)));
}

#[test]
fn a_phrase_that_ends_on_another_chord_does_not_confirm_the_key() {
    let slices = music(&[&C, &D, &C], true);
    let past = past(&[chord("C", "C", 0), chord("D", "D", 1)], &slices);
    assert_eq!(past.confirmation, None);
}

#[test]
fn a_cadential_six_four_that_the_notes_state_confirms_the_key() {
    let slices = music(&[&C_OVER_G, &G, &C], false);
    let past = past(&[chord("C", "G", 0), chord("G", "G", 1)], &slices);
    assert_eq!(past.confirmation, Some(Confirmation::CadentialSixFour(1)));
}

#[test]
fn a_cadential_six_four_that_only_the_history_names_is_not_told() {
    let slices = music(&[&F, &G, &C], false);
    let past = past(&[chord("C", "G", 0), chord("G", "G", 1)], &slices);
    assert_eq!(past.cadence, None);
}

#[test]
fn an_authentic_cadence_whose_bass_does_not_go_from_dominant_to_tonic_is_not_told() {
    let slices = music(&[&F, &C, &F], false);
    let past = past(&[chord("G", "G", 0), chord("C", "C", 1)], &slices);
    assert_eq!(past.cadence, None);
}
