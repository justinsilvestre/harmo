mod beam;

use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::missed_chord::*;

fn chord(root: &str) -> Option<Label> {
    let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
    Some(Label::new(Key::parse("C", "major").unwrap(), None, chord, chord.root))
}

/// Frames of one chord per root name, each lasting `frames` frames.
fn frames(roots: &[(&str, usize)]) -> Vec<Option<Label>> {
    roots.iter().flat_map(|&(root, count)| std::iter::repeat_n(chord(root), count)).collect()
}

/// The analyst hears C, a quarter note of F, then C again.
fn analyst() -> Vec<Option<Label>> {
    frames(&[("C", 16), ("F", 8), ("C", 16)])
}

#[test]
fn a_chord_the_top_reading_holds_through_is_missed() {
    let missed = find_missed_chords(&analyst(), &frames(&[("C", 40)]), |_| true);
    assert_eq!(missed.iter().map(|m| (m.onset, m.end)).collect::<Vec<_>>(), vec![(16, 24)]);
}

#[test]
fn a_missed_chord_covers_the_frames_with_the_wrong_root() {
    let missed = find_missed_chords(&analyst(), &frames(&[("C", 40)]), |_| true);
    assert_eq!(missed[0].frames, (16..24).collect::<Vec<_>>());
}

#[test]
fn a_root_change_a_sixteenth_late_hears_the_chord() {
    let top = frames(&[("C", 18), ("F", 6), ("C", 16)]);
    assert!(find_missed_chords(&analyst(), &top, |_| true).is_empty());
}

#[test]
fn a_root_change_an_eighth_late_misses_the_chord() {
    let top = frames(&[("C", 20), ("F", 4), ("C", 16)]);
    assert_eq!(find_missed_chords(&analyst(), &top, |_| true)[0].frames, (16..20).collect::<Vec<_>>());
}

#[test]
fn a_change_to_another_wrong_root_is_not_a_missed_chord() {
    let top = frames(&[("C", 16), ("G", 8), ("C", 16)]);
    assert!(find_missed_chords(&analyst(), &top, |_| true).is_empty());
}

#[test]
fn frames_where_the_analysts_disagree_are_left_out() {
    let missed = find_missed_chords(&analyst(), &frames(&[("C", 40)]), |f| f >= 20);
    assert_eq!(missed[0].frames, (20..24).collect::<Vec<_>>());
}

#[test]
fn a_chord_whose_length_is_a_quarter_note_lasts_one_quarter() {
    let missed = find_missed_chords(&analyst(), &frames(&[("C", 40)]), |_| true);
    assert_eq!(missed[0].length(), 1.0);
}
