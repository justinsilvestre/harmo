use harmo::engine::bass::Bass;
use harmo::engine::model::KeySegment;
use harmo::engine::model::{ChordSegment, Function};
use harmo::pitch::tpc_from_name;
use harmo::readers::cadence::repeats::*;
use harmo::score::slicing::Slice;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};

/// One slice per bar, each a whole note; slice 3 begins a second ending whose first ending begins at slice 2.
fn slices() -> Vec<Slice> {
    let slice = |index: usize| Slice {
        start: 4.0 * index as f64,
        duration: 4.0,
        notes: vec![],
        measure: index,
        metric_level: 4,
        phrase: 0,
        key_signature: None,
        replaces_ending: (index == 3).then_some(2),
        crossed: vec![],
    };
    (0..5).map(slice).collect()
}

/// A segment of C major on `root` that opens on slice `start` and lasts `bars` bars.
fn segment(start: u32, bars: f64, root: &str) -> KeySegment {
    let root = tpc_from_name(root).unwrap();
    let heard = ChordSegment {
        chord: Chord::new(root, Quality::Major),
        start,
        duration: 4.0 * bars,
        members_heard: 0,
        bass: Bass { note: Some((36, root)), ..Bass::default() },
        held_bass: None,
        listening: Default::default(),
    };
    KeySegment { heard, function: Function::diatonic(Key::new(tpc_from_name("C").unwrap(), Mode::Major)) }
}

/// Returns the first slice and the length in bars of each segment as heard at the second ending.
fn heard(segments: &[KeySegment]) -> Vec<(u32, f64)> {
    let slices = slices();
    let first_endings = first_endings(&slices);
    let heard = heard_segments(segments, &slices, replaced_by(&first_endings, 3));
    heard.iter().map(|s| (s.heard.start, s.heard.duration / 4.0)).collect()
}

#[test]
fn the_first_ending_of_a_second_ending_is_found() {
    assert_eq!(first_endings(&slices()), vec![2..3]);
}

#[test]
fn a_first_ending_is_not_replaced_before_its_second_ending_begins() {
    assert!(replaced_by(&first_endings(&slices()), 2).is_empty());
}

#[test]
fn the_second_ending_follows_the_chord_before_the_first_ending() {
    let segments = [segment(0, 1.0, "C"), segment(1, 1.0, "G"), segment(2, 1.0, "C"), segment(3, 2.0, "C")];
    assert_eq!(heard(&segments), vec![(0, 1.0), (1, 1.0), (3, 2.0)]);
}

#[test]
fn a_chord_held_from_the_first_ending_into_the_second_opens_anew_there() {
    let segments = [segment(0, 1.0, "C"), segment(1, 1.0, "G"), segment(2, 3.0, "C")];
    assert_eq!(heard(&segments), vec![(0, 1.0), (1, 1.0), (3, 2.0)]);
}

#[test]
fn a_chord_held_into_the_first_ending_ends_where_it_begins() {
    let segments = [segment(0, 1.0, "C"), segment(1, 2.0, "G"), segment(3, 2.0, "C")];
    assert_eq!(heard(&segments), vec![(0, 1.0), (1, 1.0), (3, 2.0)]);
}

#[test]
fn the_bars_of_a_first_ending_are_not_counted_before_its_second_ending() {
    let slices = slices();
    let first_endings = first_endings(&slices);
    assert_eq!(bars_between(&slices, replaced_by(&first_endings, 3), 1, 3), 1);
}
