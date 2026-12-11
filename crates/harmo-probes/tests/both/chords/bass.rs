use harmo::pitch::Tpc;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo_probes::both::chords::bass::*;

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

fn note(name: &str, midi: i32) -> SliceNote {
    SliceNote { tpc: tpc(name), midi, attacked: true, onset_level: 2, part: 0, voice: 1, melody: false }
}

/// One slice per eighth note, with beats on the even slices, each sounding the given notes.
fn slices(eighths: &[Vec<SliceNote>]) -> Vec<Slice> {
    let slice = |(index, notes): (usize, &Vec<SliceNote>)| Slice {
        start: index as f64 / 2.0,
        duration: 0.5,
        notes: notes.clone(),
        measure: 0,
        metric_level: if index % 2 == 0 { 2 } else { 1 },
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
    };
    eighths.iter().enumerate().map(slice).collect()
}

/// Returns where the bass stands at each slice, taking the label to cover all of them.
fn places(eighths: &[Vec<SliceNote>], bass: &str) -> Vec<&'static str> {
    let slices = slices(eighths);
    (0..slices.len()).map(|now| bass_place(&slices, tpc(bass), now, (0, slices.len() - 1))).collect()
}

#[test]
fn a_bass_is_placed_by_where_it_was_lowest() {
    let c_low = vec![note("C", 48), note("E", 64), note("G", 67)];
    let e_low = vec![note("E", 52), note("G", 67), note("C", 72)];
    let eighths = [c_low, e_low.clone(), e_low.clone(), e_low];
    let expected = [
        "lowest now",
        "lowest earlier in the beat",
        "lowest elsewhere in the label",
        "lowest elsewhere in the label",
    ];
    assert_eq!(places(&eighths, "C"), expected);
}

#[test]
fn an_enharmonic_spelling_counts_as_the_same_bass() {
    let eighths = [vec![note("A#", 46), note("D", 62)], vec![note("D", 50), note("F", 65)]];
    assert_eq!(places(&eighths, "Bb"), ["lowest now", "lowest earlier in the beat"]);
}

#[test]
fn a_bass_that_sounds_only_above_the_lowest_note_is_never_lowest() {
    let eighths = [vec![note("E", 52), note("C", 72)], vec![note("G", 55), note("C", 72)]];
    assert_eq!(places(&eighths, "C"), ["sounds, never lowest", "sounds, never lowest"]);
}

#[test]
fn a_bass_absent_from_the_label_is_silent() {
    let eighths = [vec![note("E", 52), note("G", 67)], vec![note("G", 55), note("B", 71)]];
    assert_eq!(places(&eighths, "D"), ["silent", "silent"]);
}
