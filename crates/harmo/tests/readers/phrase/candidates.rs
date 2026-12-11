use harmo::readers::cadence::Cadence;
use harmo::readers::cadence::CadenceKind;
use harmo::readers::phrase::LOOK_AHEAD;
use harmo::readers::phrase::candidates::*;
use harmo::readers::phrase::melody::MelodyNote;
use harmo::score::slicing::Slice;
use harmo::theory::key::{Key, Mode};

/// An empty slice of a bar of 4/4.
fn slice(start: f64, duration: f64) -> Slice {
    Slice {
        start,
        duration,
        notes: vec![],
        measure: (start / 4.0) as usize,
        metric_level: 0,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
    }
}

/// Slices on every quarter note of two bars.
fn slices() -> Vec<Slice> {
    (0..8).map(|i| slice(i as f64, 1.0)).collect()
}

/// Four quarter notes, a quarter note and a quarter rest, then a quarter note.
fn melody() -> Vec<MelodyNote> {
    let note = |(onset, duration): (f64, f64)| MelodyNote { onset, duration };
    [(0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (3.0, 1.0), (4.0, 1.0), (6.0, 1.0)].map(note).to_vec()
}

#[test]
fn the_gap_after_a_note_adds_the_rest_to_the_time_between_onsets() {
    let gap = candidates(&slices(), &melody(), &[])[4].gap.unwrap();
    assert_eq!(gap.onset_interval + gap.rest, 2.0 + 1.0);
}

#[test]
fn the_gap_is_heard_no_further_than_the_look_ahead() {
    let long = vec![MelodyNote { onset: 0.0, duration: 1.0 }, MelodyNote { onset: 1.0, duration: 6.0 }];
    let gap = candidates(&slices(), &long, &[])[1].gap.unwrap();
    assert_eq!(gap.onset_interval, LOOK_AHEAD);
}

#[test]
fn the_first_note_has_no_gap() {
    assert!(candidates(&slices(), &melody(), &[])[0].gap.is_none());
}

#[test]
fn a_cadence_where_no_melody_note_begins_is_a_candidate() {
    let cadence = Cadence { slice: 5, kind: CadenceKind::Pac, key: Key::new(0, Mode::Major) };
    assert!(candidates(&slices(), &melody(), &[cadence]).iter().any(|c| c.slice == 5 && c.gap.is_none()));
}

#[test]
fn the_last_candidate_before_a_fermata_ends_has_the_fermata() {
    let mut slices = slices();
    for slice in &mut slices[5..] {
        slice.phrase = 1;
    }
    let marked: Vec<usize> = candidates(&slices, &melody(), &[])
        .iter()
        .filter(|c| c.fermata_end.is_some())
        .map(|c| c.slice)
        .collect();
    assert_eq!(marked, vec![4]);
}

#[test]
fn a_candidate_before_two_fermatas_is_marked_with_the_first_to_end() {
    let mut slices = slices();
    for (index, slice) in slices.iter_mut().enumerate().skip(5) {
        slice.phrase = if index < 7 { 1 } else { 2 };
    }
    let melody: Vec<MelodyNote> = melody().into_iter().filter(|note| note.onset < slices[5].start).collect();
    let candidate = candidates(&slices, &melody, &[]).into_iter().find(|c| c.slice == 4).unwrap();
    assert_eq!(candidate.fermata_end, Some(slices[5].start));
}

#[test]
fn a_candidate_knows_its_distance_to_the_next_barline() {
    assert_eq!(candidates(&slices(), &melody(), &[])[3].before_barline, 1.0);
}
