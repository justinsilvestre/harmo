use harmo::engine::bass::Bass;
use harmo::engine::model::{Category, ChordSegment, Function, KeySegment, Reading};
use harmo::engine::test_layers::key_segment;
use harmo::memory::key::KeyMemory;
use harmo::memory::key::play::KeyPlay;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::Slice;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};

fn key(tonic: &str) -> Key {
    Key::new(tpc_from_name(tonic).unwrap(), Mode::Major)
}

/// A root-position chord on `root`, heard with `function` from slice `start` for one quarter note.
fn segment(root: &str, quality: Quality, function: Function, start: u32) -> KeySegment {
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    let segment = key_segment(Reading { chord, function });
    let bass = Bass { note: Some((40, chord.root)), ..Bass::default() };
    KeySegment { heard: ChordSegment { start, duration: 1.0, bass, ..segment.heard }, ..segment }
}

fn diatonic(tonic: &str) -> Function {
    Function::diatonic(key(tonic))
}

fn applied(tonic: &str, target: &str) -> Function {
    Function { key: key(tonic), tonicized: Some(key(target)), category: Category::Applied }
}

/// Slices on beats of metric level 2, so that no arrival confirms a key.
fn slices(count: usize) -> Vec<Slice> {
    let slice = |i: usize| Slice {
        start: i as f64,
        duration: 1.0,
        notes: vec![],
        measure: i,
        metric_level: 2,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
    };
    (0..count).map(slice).collect()
}

/// Returns the keys in play once the last of the segments is heard, each opening where the one before closes.
fn play_through(segments: &[KeySegment]) -> KeyPlay {
    let slices = slices(segments.len());
    let mut memory = KeyMemory::opening(&segments[0]);
    for (i, segment) in segments.iter().enumerate() {
        if i > 0 {
            memory = memory.entering(segment.function.key, segment.heard.start);
        }
        memory = memory.after(segment, &slices);
    }
    memory.play
}

/// C, then D7 as V7/V in C, then G as V in C: G heard as a tonicization.
fn tonicized() -> Vec<KeySegment> {
    vec![
        segment("C", Quality::Major, diatonic("C"), 0),
        segment("D", Quality::DominantSeventh, applied("C", "G"), 1),
        segment("G", Quality::Major, diatonic("C"), 2),
    ]
}

/// C, then D7 as V7 in G, then G as I in G: G heard as a modulation.
fn modulated() -> Vec<KeySegment> {
    vec![
        segment("C", Quality::Major, diatonic("C"), 0),
        segment("D", Quality::DominantSeventh, diatonic("G"), 1),
        segment("G", Quality::Major, diatonic("G"), 2),
    ]
}

#[test]
fn a_tonicization_and_a_modulation_hold_the_same_keys() {
    assert_eq!(play_through(&tonicized()), play_through(&modulated()));
}

#[test]
fn a_tonicization_holds_its_goal_in_play() {
    assert_eq!(play_through(&tonicized()).in_play, Some(key("G")));
}

#[test]
fn a_chord_of_the_key_before_that_the_key_in_play_lacks_ends_its_span() {
    let mut segments = tonicized();
    segments.push(segment("F", Quality::Major, diatonic("C"), 3));
    assert_eq!(play_through(&segments).in_play, None);
}

#[test]
fn a_chord_both_keys_share_leaves_the_key_in_play() {
    let mut segments = tonicized();
    segments.push(segment("C", Quality::Major, diatonic("C"), 3));
    assert_eq!(play_through(&segments).in_play, Some(key("G")));
}
