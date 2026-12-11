use harmo::engine::model::{Function, KeyHypothesisId, Reading};
use harmo::engine::path::SegmentReading;
use harmo::engine::test_layers::slice_of;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::Slice;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_probes::memory_facts::*;

fn key(name: &str) -> Key {
    let mode = if name.chars().next().unwrap().is_uppercase() { "major" } else { "minor" };
    Key::parse(&name.to_uppercase(), mode).unwrap()
}

/// A one-slice segment numbered `index`, reading the chord on `root` in `key`, applied to `tonicized`.
fn segment(
    index: usize,
    id: u32,
    (key_name, tonicized): (&str, Option<&str>),
    (root, quality): (&str, Quality),
) -> SegmentReading {
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    let (key, tonicized) = (key(key_name), tonicized.map(key));
    let mut function = Function::diatonic(key);
    function.tonicized = tonicized;
    SegmentReading {
        slices: (index, index + 1),
        start: index as f64,
        end: index as f64 + 1.0,
        reading: Reading { chord, function },
        label: Label::new(key, tonicized, chord, chord.root),
        hypothesis: KeyHypothesisId::new(id),
    }
}

fn slices(count: usize) -> Vec<Slice> {
    (0..count).map(|index| slice_of(index as f64, &[("C", 60)])).collect()
}

/// I and V7/IV in C, heard in common, then I in F (above) or ii in C (below).
fn applied_then_goal() -> Vec<Vec<SegmentReading>> {
    let shared = vec![
        segment(0, 0, ("C", None), ("C", Quality::Major)),
        segment(1, 1, ("C", Some("F")), ("C", Quality::DominantSeventh)),
    ];
    let above = [shared.clone(), vec![segment(2, 2, ("F", None), ("F", Quality::Major))]].concat();
    let below = [shared, vec![segment(2, 3, ("C", None), ("D", Quality::Minor))]].concat();
    vec![above, below]
}

#[test]
fn an_applied_chord_heard_in_common_favours_the_reading_that_is_its_goal() {
    let paths = applied_then_goal();
    let facts = pair_facts(&slices(3), [&paths[0], &paths[1]], 2);
    assert_eq!(facts.get("goal.shared"), Some(&Side::Above));
}

#[test]
fn the_key_held_in_common_favours_the_reading_in_that_key() {
    let paths = applied_then_goal();
    let facts = pair_facts(&slices(3), [&paths[0], &paths[1]], 2);
    assert_eq!(facts.get("key.held"), Some(&Side::Below));
}

#[test]
fn a_dominant_then_its_root_position_tonic_is_a_cadence() {
    let dominant = segment(0, 0, ("C", None), ("G", Quality::DominantSeventh)).label;
    let tonic = segment(1, 1, ("C", None), ("C", Quality::Major)).label;
    assert!(is_cadence(&dominant, &tonic));
}

#[test]
fn an_applied_dominant_waits_for_the_tonic_it_applies_to() {
    let applied = segment(0, 0, ("C", Some("G")), ("D", Quality::Major)).label;
    assert_eq!(goal_of(&applied), tpc_from_name("G"));
}

#[test]
fn a_phrase_closed_on_a_tonic_favours_that_tonic_at_the_start_of_the_next() {
    let mut heard = slices(4);
    heard[3].phrase = 1;
    let shared = vec![
        segment(0, 0, ("C", None), ("C", Quality::Major)),
        segment(1, 1, ("C", None), ("G", Quality::Major)),
        segment(2, 2, ("C", None), ("C", Quality::Major)),
    ];
    let above = [shared.clone(), vec![segment(3, 3, ("C", None), ("F", Quality::MajorSeventh))]].concat();
    let below = [shared, vec![segment(3, 4, ("C", None), ("C", Quality::Major))]].concat();
    let facts = pair_facts(&heard, [&above, &below], 3);
    assert_eq!(facts.get("phrase.tonic"), Some(&Side::Below));
}

#[test]
fn readings_that_have_not_parted_have_no_facts() {
    let paths = applied_then_goal();
    let facts = pair_facts(&slices(3), [&paths[0], &paths[0]], 2);
    assert!(facts.is_empty());
}
