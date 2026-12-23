use harmo::memory::pace::*;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;

/// A slice of the named notes, lowest first, each attacked unless its name ends with `~`.
fn slice(names: &[&str], start: f64, metric_level: u8) -> Slice {
    let note = |(i, name): (usize, &&str)| SliceNote {
        voice: 1,
        tpc: tpc_from_name(name.trim_end_matches('~')).unwrap(),
        midi: 48 + 4 * i as i32,
        attacked: !name.ends_with('~'),
        onset_level: metric_level,
        part: 0,
        melody: false,
    };
    Slice {
        start,
        duration: 1.0,
        notes: names.iter().enumerate().map(note).collect(),
        measure: 0,
        metric_level,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    }
}

#[test]
fn a_chord_struck_anew_over_a_new_bass_is_a_new_harmony() {
    let slices = [slice(&["C", "E", "G"], 0.0, 4), slice(&["F", "A", "C"], 1.0, 2)];
    assert!(is_new_harmony(&slices, 1));
}

#[test]
fn a_bass_moving_under_held_notes_is_no_new_harmony() {
    let slices = [slice(&["C", "E", "G"], 0.0, 4), slice(&["D", "E~", "G~"], 1.0, 2)];
    assert!(!is_new_harmony(&slices, 1));
}

#[test]
fn the_pace_is_the_level_that_three_in_four_changes_reach() {
    let slices: Vec<Slice> = (0..6).map(|i| slice(&["C"], i as f64, 2)).collect();
    let changes: Vec<(f64, u8)> = (0..5).map(|i| (i as f64, if i == 0 { 1 } else { 2 })).collect();
    assert_eq!(pace_levels(&slices, &changes)[5], Some(2));
}
