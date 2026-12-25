mod left_behind;
mod play;

use harmo::engine::bass::Bass;
use harmo::engine::model::KeySegment;
use harmo::engine::model::{ChordSegment, Function, Reading};
use harmo::engine::test_layers::key_segment;
use harmo::memory::key::*;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::{Slice, SliceNote};
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::key::Mode;

fn key(tonic: &str) -> Key {
    Key::new(tpc_from_name(tonic).unwrap(), Mode::Major)
}

/// A root-position major triad on `root`, heard in `tonic` major from slice `start` for two quarter notes.
fn segment(tonic: &str, root: &str, start: u32) -> KeySegment {
    let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
    let segment = key_segment(Reading { chord, function: Function::diatonic(key(tonic)) });
    let bass = Bass { note: Some((40, chord.root)), ..Bass::default() };
    KeySegment { heard: ChordSegment { start, duration: 2.0, bass, ..segment.heard }, ..segment }
}

/// One slice for each metric level, a bar long and two voices thick, from the third bar of a piece on.
/// The notes belong to none of the chords, so the bass of each segment decides its position.
fn slices(metric_levels: &[u8]) -> Vec<Slice> {
    let note = |midi: i32| SliceNote {
        tpc: tpc_from_name("C#").unwrap(),
        midi,
        attacked: true,
        part: 0,
        voice: 1,
        melody: false,
        onset_level: 4,
    };
    let slice = |(i, &metric_level): (usize, &u8)| Slice {
        start: i as f64,
        duration: 1.0,
        notes: vec![note(50), note(62)],
        measure: i + 2,
        metric_level,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    metric_levels.iter().enumerate().map(slice).collect()
}

/// Returns the memory once the last of the segments closes, each opening where the one before closes.
fn through(segments: &[KeySegment], slices: &[Slice]) -> KeyMemory {
    let mut memory = KeyMemory::opening(&segments[0]);
    for (i, segment) in segments.iter().enumerate() {
        if i > 0 {
            memory = memory.entering(segment.function.key, segment.heard.start);
        }
        memory = memory.after(segment, slices);
    }
    memory
}

#[test]
fn an_area_remembers_how_long_it_has_lasted() {
    let segments = [segment("C", "C", 0), segment("C", "F", 1)];
    assert_eq!(through(&segments, &slices(&[4; 2])).held.heard, 4.0);
}

#[test]
fn a_change_of_key_begins_a_new_area() {
    let segments = [segment("C", "C", 0), segment("G", "D", 1)];
    assert_eq!(through(&segments, &slices(&[4; 2])).held.start, 1);
}

#[test]
fn a_new_area_remembers_the_key_before_it() {
    let segments = [segment("C", "C", 0), segment("G", "D", 1)];
    assert_eq!(through(&segments, &slices(&[4; 2])).held.before, Some(key("C")));
}

#[test]
fn an_area_without_its_tonic_chord_remembers_none() {
    let segments = [segment("C", "C", 0), segment("G", "D", 1)];
    assert!(!through(&segments, &slices(&[4; 2])).held.tonic_heard);
}

#[test]
fn a_dominant_stays_open_until_the_next_chord() {
    let segments = [segment("C", "C", 0), segment("C", "G", 1)];
    assert_eq!(through(&segments, &slices(&[4; 2])).open.dominant, Some(1));
}

#[test]
fn a_tonic_after_a_dominant_completes_an_authentic_cadence() {
    let segments = [segment("C", "G", 0), segment("C", "C", 1)];
    let cadence = through(&segments, &slices(&[4, 3])).held.cadence;
    assert_eq!(cadence, Some(Arrival { at: 1, level: 3 }));
}

#[test]
fn a_cadence_on_a_weak_beat_does_not_confirm_the_key() {
    let (segments, slices) = ([segment("C", "G", 0), segment("C", "C", 1)], slices(&[4, 1]));
    let held = through(&segments, &slices).held;
    assert_eq!(held.confirmation(&slices, &slices[1]), None);
}

#[test]
fn a_change_of_key_closes_the_open_dominant() {
    let segments = [segment("C", "G", 0), segment("G", "G", 1)];
    assert_eq!(through(&segments, &slices(&[4; 2])).held.cadence, None);
}

#[test]
fn a_phrase_ending_within_the_area_confirms_it() {
    let mut slices = slices(&[4; 2]);
    slices[1].phrase = 1;
    let held = through(&[segment("C", "D", 0)], &slices).held;
    assert_eq!(held.confirmation(&slices, &slices[1]), Some(Confirmation::PhraseEnding));
}

/// Returns the goal awaited once the last of the segments closes and a segment in `next` major opens.
fn goal_entering(segments: &[KeySegment], next: &str) -> Option<Awaited> {
    let start = segments.len() as u32;
    through(segments, &slices(&[4; 3])).entering(key(next), start).open.goal
}

#[test]
fn a_dominant_awaits_the_tonic_of_its_key() {
    let goal = goal_entering(&[segment("C", "G", 0)], "C");
    assert_eq!(goal.map(|g| g.key), Some(key("C")));
}

#[test]
fn the_goal_outlasts_a_change_of_key() {
    let goal = goal_entering(&[segment("C", "G", 0)], "F");
    assert_eq!(goal.map(|g| g.key), Some(key("C")));
}

#[test]
fn a_run_of_dominants_on_one_root_awaits_from_the_first() {
    let goal = goal_entering(&[segment("C", "G", 0), segment("C", "G", 1)], "C");
    assert_eq!(goal.map(|g| g.at), Some(0));
}

#[test]
fn a_chord_that_is_not_a_dominant_closes_the_goal() {
    let goal = goal_entering(&[segment("C", "G", 0), segment("C", "F", 1)], "C");
    assert_eq!(goal, None);
}

#[test]
fn the_last_cadence_heard_outlasts_a_change_of_key() {
    let segments = [segment("C", "G", 0), segment("C", "C", 1), segment("G", "D", 2)];
    let cadence = through(&segments, &slices(&[4; 3])).cadence.map(|heard| heard.key);
    assert_eq!(cadence, Some(key("C")));
}

#[test]
fn a_later_cadence_replaces_the_last_one_heard() {
    let in_g = [segment("G", "C", 2), segment("G", "D", 3), segment("G", "G", 4)];
    let segments = [&[segment("C", "G", 0), segment("C", "C", 1)], &in_g[..]].concat();
    let cadence = through(&segments, &slices(&[4; 5])).cadence.map(|heard| heard.completion);
    assert_eq!(cadence, Some(Completion::AuthenticCadence(Arrival { at: 4, level: 4 })));
}

/// The segment, with `quality` and `bass` in place of its own.
fn altered(segment: KeySegment, quality: Quality, bass: &str) -> KeySegment {
    let chord = Chord::new(segment.heard.chord.root, quality);
    let bass = Bass { note: Some((40, tpc_from_name(bass).unwrap())), ..Bass::default() };
    KeySegment { heard: ChordSegment { chord, bass, ..segment.heard }, ..segment }
}

#[test]
fn a_six_four_that_resolves_to_a_root_position_dominant_confirms_the_key() {
    let segments = [altered(segment("C", "C", 0), Quality::Major, "G"), segment("C", "G", 1)];
    assert_eq!(through(&segments, &slices(&[4, 2])).held.six_four, Some(1));
}

#[test]
fn a_six_four_that_moves_to_an_inverted_dominant_confirms_nothing() {
    let dominant = altered(segment("C", "G", 1), Quality::Major, "B");
    let segments = [altered(segment("C", "C", 0), Quality::Major, "G"), dominant];
    assert_eq!(through(&segments, &slices(&[4, 2])).held.six_four, None);
}

#[test]
fn a_dominant_between_root_position_tonics_completes_no_cadence() {
    let segments = [segment("C", "C", 0), segment("C", "G", 1), segment("C", "C", 2)];
    assert_eq!(through(&segments, &slices(&[4; 3])).held.cadence, None);
}

#[test]
fn a_diminished_chord_on_the_tonic_completes_no_cadence() {
    let segments = [segment("C", "G", 0), altered(segment("C", "C", 1), Quality::Diminished, "C")];
    assert_eq!(through(&segments, &slices(&[4; 2])).held.cadence, None);
}

#[test]
fn an_arrival_from_the_old_keys_applied_dominant_confirms_the_new_key() {
    let applied = segment("C", "D", 1);
    let function = Function { tonicized: Some(key("G")), ..applied.function };
    let segments = [
        altered(segment("C", "A", 0), Quality::Minor, "A"),
        KeySegment { function, ..applied },
        segment("G", "G", 2),
    ];
    let held = through(&segments, &slices(&[4; 4])).held;
    assert_eq!((held.key, held.cadence.map(|arrival| arrival.at)), (key("G"), Some(2)));
}
