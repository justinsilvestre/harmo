use harmo::engine::bass::Bass;
use harmo::engine::model::{Category, ChordSegment, Function, KeySegment, Reading};
use harmo::engine::test_layers::key_segment;
use harmo::memory::key::KeyMemory;
use harmo::memory::key::play::KeyPlay;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::{Slice, SliceNote};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};

fn major(tonic: &str) -> Key {
    Key::new(tpc_from_name(tonic).unwrap(), Mode::Major)
}

fn minor(tonic: &str) -> Key {
    Key::new(tpc_from_name(tonic).unwrap(), Mode::Minor)
}

/// A chord in root position, its members all heard, read with `function`.
struct Step {
    root: &'static str,
    quality: Quality,
    function: Function,
}

fn step(root: &'static str, quality: Quality, function: Function) -> Step {
    Step { root, quality, function }
}

fn diatonic(key: Key) -> Function {
    Function::diatonic(key)
}

fn applied(key: Key, target: Key) -> Function {
    Function { key, tonicized: Some(target), category: Category::Applied }
}

fn chord_of(step: &Step) -> Chord {
    Chord::new(tpc_from_name(step.root).unwrap(), step.quality)
}

/// The segment of step `i`, heard from slice `i` for one quarter note.
fn segment(step: &Step, i: usize) -> KeySegment {
    let chord = chord_of(step);
    let segment = key_segment(Reading { chord, function: step.function });
    let bass = Bass { note: Some((40, chord.root)), ..Bass::default() };
    let heard = ChordSegment { start: i as u32, duration: 1.0, bass, members_heard: 0b1111, ..segment.heard };
    KeySegment { heard, ..segment }
}

/// A slice sounding the chord's members, on a beat of the metric level given.
fn slice(step: &Step, i: usize, metric_level: u8) -> Slice {
    let note =
        |tpc| SliceNote { tpc, midi: 60, attacked: true, onset_level: 2, part: 0, voice: 1, melody: false };
    Slice {
        start: i as f64,
        duration: 1.0,
        notes: chord_of(step).members().map(note).collect(),
        measure: i,
        metric_level,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
    }
}

/// Returns the keys in play once the last step is heard, each opening where the one before closes, the last on a
/// beat of `last_level` and the others on weak beats, after a history that has settled on `held`.
fn play_through(held: Key, steps: &[Step], last_level: u8) -> KeyPlay {
    let level = |i: usize| if i + 1 == steps.len() { last_level } else { 1 };
    let slices: Vec<Slice> = steps.iter().enumerate().map(|(i, s)| slice(s, i, level(i))).collect();
    let mut memory = KeyMemory::opening(&segment(&steps[0], 0));
    memory.play = KeyPlay { opening: false, ..KeyPlay::opening(held) };
    for (i, step) in steps.iter().enumerate() {
        let segment = segment(step, i);
        if i > 0 {
            memory = memory.entering(segment.function.key, segment.heard.start);
        }
        memory = memory.after(&segment, &slices);
    }
    memory.play
}

/// Returns the keys in play once the last step is heard, as `play_through` does, step i lasting `lengths[i]`
/// quarter notes on a beat of `levels[i]`.
fn play_timed(held: Key, steps: &[Step], lengths: &[f64], levels: &[u8]) -> KeyPlay {
    let starts: Vec<f64> =
        lengths.iter().scan(0.0, |time, length| Some(std::mem::replace(time, *time + length))).collect();
    let timed = |(i, step): (usize, &Step)| Slice {
        start: starts[i],
        duration: lengths[i],
        ..slice(step, i, levels[i])
    };
    let slices: Vec<Slice> = steps.iter().enumerate().map(timed).collect();
    let mut memory = KeyMemory::opening(&segment(&steps[0], 0));
    memory.play = KeyPlay { opening: false, ..KeyPlay::opening(held) };
    for (i, step) in steps.iter().enumerate() {
        let mut segment = segment(step, i);
        segment.heard.duration = lengths[i];
        if i > 0 {
            memory = memory.entering(segment.function.key, segment.heard.start);
        }
        memory = memory.after(&segment, &slices);
    }
    memory.play
}

/// C, then D7 as V7/V in C, then G as V in C: G heard as a tonicization.
fn tonicized() -> Vec<Step> {
    let c = major("C");
    vec![
        step("C", Quality::Major, diatonic(c)),
        step("D", Quality::DominantSeventh, applied(c, major("G"))),
        step("G", Quality::Major, diatonic(c)),
    ]
}

/// C, then D7 as V7 in G, then G as I in G: G heard as a modulation.
fn modulated() -> Vec<Step> {
    vec![
        step("C", Quality::Major, diatonic(major("C"))),
        step("D", Quality::DominantSeventh, diatonic(major("G"))),
        step("G", Quality::Major, diatonic(major("G"))),
    ]
}

fn with(mut steps: Vec<Step>, next: Step) -> Vec<Step> {
    steps.push(next);
    steps
}

#[test]
fn a_tonicization_and_a_modulation_hold_the_same_keys() {
    assert_eq!(play_through(major("C"), &tonicized(), 1), play_through(major("C"), &modulated(), 1));
}

#[test]
fn an_applied_chord_brings_its_goal_into_play() {
    let steps = &tonicized()[..2];
    assert_eq!(play_through(major("C"), steps, 1).in_play(), Some(major("G")));
}

#[test]
fn a_chord_of_the_key_held_that_the_key_in_play_lacks_ends_its_span() {
    let steps = with(tonicized(), step("F", Quality::Major, diatonic(major("C"))));
    assert_eq!(play_through(major("C"), &steps, 1).in_play(), None);
}

/// C, then C7 as V7/IV in C, then F as IV in C: F heard as a tonicization.
fn subdominant_tonicized() -> Vec<Step> {
    let c = major("C");
    vec![
        step("C", Quality::Major, diatonic(c)),
        step("C", Quality::DominantSeventh, applied(c, major("F"))),
        step("F", Quality::Major, diatonic(c)),
    ]
}

#[test]
fn a_chord_after_the_applied_chords_goal_ends_its_local_tonic() {
    let steps = with(subdominant_tonicized(), step("A", Quality::Minor, diatonic(major("C"))));
    assert_eq!(play_through(major("C"), &steps, 1).in_play(), None);
}

#[test]
fn the_dominant_key_stays_in_play_while_its_raised_fourth_is_heard_last() {
    let steps = with(tonicized(), step("C", Quality::Major, diatonic(major("C"))));
    assert_eq!(play_through(major("C"), &steps, 1).in_play(), Some(major("G")));
}

#[test]
fn the_applied_chords_goal_leaves_its_local_tonic_in_play() {
    assert_eq!(play_through(major("C"), &tonicized(), 1).in_play(), Some(major("G")));
}

#[test]
fn a_cadence_in_the_key_in_play_leaves_the_key_held_while_no_group_has_ended() {
    assert_eq!(play_through(major("C"), &modulated(), 3).established, major("C"));
}

#[test]
fn a_cadence_in_the_key_in_play_is_held_open() {
    assert!(play_through(major("C"), &modulated(), 3).cadence_open);
}

/// The modulation to G, its tonic on a downbeat lasting `tonic_length` quarter notes, then D and G a quarter note
/// each.
fn modulated_then_going_on(tonic_length: f64) -> KeyPlay {
    let g = major("G");
    let steps = with(
        with(modulated(), step("D", Quality::Major, diatonic(g))),
        step("G", Quality::Major, diatonic(g)),
    );
    let lengths = [1.0, 1.0, tonic_length, 1.0, 1.0];
    let levels = [1, 1, 3, 1, 3];
    play_timed(major("C"), &steps, &lengths, &levels)
}

#[test]
fn a_cadence_in_the_key_in_play_confirms_it_once_a_new_group_begins() {
    assert_eq!(modulated_then_going_on(3.0).established, major("G"));
}

#[test]
fn a_cadence_whose_arrival_no_gap_follows_confirms_nothing() {
    assert_eq!(modulated_then_going_on(1.0).established, major("C"));
}

#[test]
fn a_cadence_whose_next_group_returns_at_once_to_the_key_held_confirms_nothing() {
    let c = major("C");
    let steps = with(
        with(modulated(), step("G", Quality::DominantSeventh, diatonic(c))),
        step("C", Quality::Major, diatonic(c)),
    );
    let play = play_timed(c, &steps, &[1.0, 1.0, 3.0, 1.0, 1.0], &[1, 1, 3, 1, 3]);
    assert_eq!(play.established, c);
}

#[test]
fn a_return_to_the_key_held_before_a_new_group_begins_ends_the_key_in_play() {
    let steps = with(modulated(), step("F", Quality::Major, diatonic(major("C"))));
    let play = play_timed(major("C"), &steps, &[1.0, 1.0, 1.0, 3.0], &[1, 1, 3, 1]);
    assert_eq!((play.established, play.in_play()), (major("C"), None));
}

/// G, then B7 as V7/vi in G, then E minor: E minor in play within G.
fn relative_minor() -> Vec<Step> {
    let g = major("G");
    vec![
        step("G", Quality::Major, diatonic(g)),
        step("B", Quality::DominantSeventh, applied(g, minor("E"))),
        step("E", Quality::Minor, diatonic(g)),
    ]
}

#[test]
fn an_applied_chord_brings_in_its_goal_in_the_mode_heard() {
    assert_eq!(play_through(major("G"), &relative_minor(), 1).in_play(), Some(minor("E")));
}

#[test]
fn the_tonic_of_the_key_held_after_its_dominant_ends_the_relative_minor() {
    let g = major("G");
    let steps = with(
        with(relative_minor(), step("D", Quality::Major, diatonic(g))),
        step("G", Quality::Major, diatonic(g)),
    );
    assert_eq!(play_through(g, &steps, 1).in_play(), None);
}

#[test]
fn a_chord_shared_by_both_keys_after_the_goal_ends_the_relative_minor() {
    let steps = with(relative_minor(), step("C", Quality::Major, diatonic(major("G"))));
    assert_eq!(play_through(major("G"), &steps, 1).in_play(), None);
}

#[test]
fn the_relative_major_comes_into_play_at_its_own_dominant_and_tonic() {
    let a = minor("A");
    let steps = vec![
        step("A", Quality::Minor, diatonic(a)),
        step("G", Quality::Major, diatonic(a)),
        step("C", Quality::Major, diatonic(a)),
    ];
    assert_eq!(play_through(a, &steps, 1).in_play(), Some(major("C")));
}

#[test]
fn the_subdominant_after_the_tonic_brings_no_key() {
    let c = major("C");
    let steps = vec![step("C", Quality::Major, diatonic(c)), step("F", Quality::Major, diatonic(c))];
    assert_eq!(play_through(c, &steps, 1).in_play(), None);
}

#[test]
fn a_chord_borrowed_from_the_parallel_minor_brings_no_key() {
    let c = major("C");
    let mixture = Function { key: c, tonicized: None, category: Category::Mixture };
    let steps = vec![step("C", Quality::Major, diatonic(c)), step("F", Quality::Minor, mixture)];
    assert_eq!(play_through(c, &steps, 1).in_play(), None);
}

#[test]
fn the_major_chord_on_the_fourth_degree_of_a_minor_key_brings_in_the_key_on_its_lowered_seventh() {
    let d = minor("D");
    let steps = vec![
        step("D", Quality::Minor, diatonic(d)),
        step("G", Quality::Major, diatonic(d)),
        step("C", Quality::Major, diatonic(d)),
    ];
    assert_eq!(play_through(d, &steps, 1).in_play(), Some(major("C")));
}

/// The local tonic in play after a tonic triad of `held` and then a chord foreign to it.
fn brought_in_by(held: Key, root: &'static str, quality: Quality) -> Option<Key> {
    let tonic = if held.mode == Mode::Major { Quality::Major } else { Quality::Minor };
    let name = if held.mode == Mode::Major { "G" } else { "A" };
    let steps = [step(name, tonic, diatonic(held)), step(root, quality, diatonic(held))];
    play_through(held, &steps, 1).in_play()
}

#[test]
fn a_foreign_dominant_brings_in_the_key_it_leads_to_in_the_mode_closer_to_the_key_held() {
    assert_eq!(brought_in_by(major("G"), "C", Quality::DominantSeventh), Some(major("F")));
    assert_eq!(brought_in_by(minor("A"), "F#", Quality::DominantSeventh), Some(minor("B")));
    assert_eq!(brought_in_by(major("G"), "E", Quality::HalfDiminishedSeventh), Some(major("F")));
}

#[test]
fn a_foreign_major_triad_or_diminished_seventh_brings_in_no_key() {
    assert_eq!(brought_in_by(major("G"), "Bb", Quality::Major), None);
    assert_eq!(brought_in_by(major("G"), "E", Quality::DiminishedSeventh), None);
}

#[test]
fn a_supertonic_borrowed_from_the_parallel_minor_brings_in_no_key() {
    assert_eq!(brought_in_by(major("G"), "A", Quality::HalfDiminishedSeventh), None);
    assert_eq!(brought_in_by(major("G"), "A", Quality::Diminished), None);
}

#[test]
fn the_key_a_foreign_dominant_brings_in_lapses_after_its_resolution() {
    let g = major("G");
    let steps = vec![
        step("G", Quality::Major, diatonic(g)),
        step("C", Quality::DominantSeventh, diatonic(major("F"))),
        step("D", Quality::Minor, diatonic(major("F"))),
    ];
    assert_eq!(play_through(g, &steps, 1).in_play(), Some(major("F")));
    let next = with(steps, step("A", Quality::Minor, diatonic(g)));
    assert_eq!(play_through(g, &next, 1).in_play(), None);
}
