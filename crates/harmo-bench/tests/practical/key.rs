use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::equivalence::ExpertView;
use harmo_bench::equivalence::detail::JudgedReading;
use harmo_bench::equivalence::{Equivalences, ExpertEquivalents, FrameSounds, Judging};
use harmo_bench::practical::key::*;

fn key(name: &str) -> Key {
    let mode = if name.chars().next().unwrap().is_uppercase() { "major" } else { "minor" };
    Key::parse(&name.to_uppercase(), mode).unwrap()
}

/// A root-position major triad on `root`, in `key_name`, applied to `tonicized` if given.
fn chord_in(key_name: &str, tonicized: Option<&str>, root: &str) -> Label {
    let root = tpc_from_name(root).unwrap();
    Label::new(key(key_name), tonicized.map(key), Chord::new(root, Quality::Major), root)
}

/// A root-position minor triad on `root`, in `key_name`.
fn minor_in(key_name: &str, root: &str) -> Label {
    let root = tpc_from_name(root).unwrap();
    Label::new(key(key_name), None, Chord::new(root, Quality::Minor), root)
}

fn frames_of(spans: &[(Label, usize)]) -> Vec<Option<Label>> {
    spans.iter().flat_map(|&(label, frames)| std::iter::repeat_n(Some(label), frames)).collect()
}

/// Returns the verdict on the reading's key at the first frame, with a reach of four frames.
fn verdict(expert: &[(Label, usize)], reading: &[(Label, usize)]) -> KeyVerdict {
    judge(expert, reading, (0, Judged::Whole))
}

/// Returns the verdict on the reading's key at the frame, judged as `judged` says, with a reach of four frames.
fn judge(
    expert: &[(Label, usize)],
    reading: &[(Label, usize)],
    (frame, judged): (usize, Judged),
) -> KeyVerdict {
    let labels = frames_of(expert);
    let sounds = FrameSounds {
        sounding: vec![0; labels.len()],
        lowest: vec![None; labels.len()],
        lowest_midi: vec![[u8::MAX; 12]; labels.len()],
        rising: vec![0; labels.len()],
    };
    let equivalents = ExpertEquivalents::new(&labels, &sounds);
    let judging = Judging {
        reach: 0,
        detail_frames: 0,
        pivot_frames: 4,
        equivalences: Equivalences::ALL,
        inversion_heard: false,
    };
    let view = ExpertView { labels: &labels, equivalents: &equivalents, sounds: &sounds, judging };
    let reading_labels = frames_of(reading);
    key_relation(&view, &JudgedReading::new(&reading_labels), frame, (true, judged))
}

#[test]
fn the_experts_key_is_the_same_whatever_the_chord() {
    let verdict = verdict(&[(chord_in("C", None, "C"), 8)], &[(chord_in("C", None, "F"), 8)]);
    assert_eq!(verdict, KeyVerdict::Same);
}

#[test]
fn a_key_that_the_expert_takes_within_the_reach_over_common_chords_is_a_change_placed_elsewhere() {
    let expert = [(chord_in("C", None, "C"), 3), (chord_in("G", None, "D"), 5)];
    assert_eq!(verdict(&expert, &[(chord_in("G", None, "C"), 8)]), KeyVerdict::Placement);
}

#[test]
fn a_key_that_the_expert_takes_after_a_chord_of_only_one_key_is_unexplained() {
    let expert =
        [(chord_in("C", None, "F"), 1), (chord_in("C", None, "Bb"), 2), (chord_in("G", None, "D"), 5)];
    assert_eq!(verdict(&expert, &[(chord_in("G", None, "C"), 8)]), KeyVerdict::Unexplained);
}

#[test]
fn a_chord_of_only_one_key_is_no_change_placed_elsewhere() {
    let expert = [(chord_in("C", None, "A"), 3), (chord_in("G", None, "D"), 5)];
    assert_eq!(verdict(&expert, &[(chord_in("G", None, "A"), 8)]), KeyVerdict::Unexplained);
}

#[test]
fn a_key_that_the_expert_takes_beyond_the_reach_is_unexplained() {
    let expert = [(chord_in("C", None, "A"), 6), (chord_in("G", None, "D"), 2)];
    assert_eq!(verdict(&expert, &[(chord_in("G", None, "A"), 8)]), KeyVerdict::Unexplained);
}

#[test]
fn a_key_that_the_expert_tonicizes_around_the_moment_is_a_tonicization() {
    let expert = [(chord_in("C", None, "C"), 3), (chord_in("C", Some("G"), "D"), 5)];
    assert_eq!(verdict(&expert, &[(chord_in("G", None, "C"), 8)]), KeyVerdict::Tonicization);
}

#[test]
fn a_key_that_the_expert_tonicizes_only_past_a_chord_of_one_key_is_unexplained() {
    let expert = [(chord_in("C", None, "F"), 3), (chord_in("C", Some("G"), "D"), 5)];
    assert_eq!(verdict(&expert, &[(chord_in("G", None, "F"), 8)]), KeyVerdict::Unexplained);
}

#[test]
fn the_experts_key_tonicized_by_the_reading_within_the_experts_key_before_it_is_a_tonicization() {
    let reading = [(chord_in("C", None, "E"), 6), (chord_in("C", Some("G"), "D"), 4)];
    let expert = [(chord_in("C", None, "E"), 2), (chord_in("G", None, "E"), 8)];
    assert_eq!(judge(&expert, &reading, (4, Judged::Whole)), KeyVerdict::Tonicization);
}

#[test]
fn the_experts_key_tonicized_by_a_reading_in_a_key_that_the_expert_holds_nowhere_near_is_unexplained() {
    let reading = [(chord_in("C", None, "E"), 6), (chord_in("C", Some("G"), "D"), 4)];
    assert_eq!(
        judge(&[(chord_in("G", None, "E"), 10)], &reading, (4, Judged::Whole)),
        KeyVerdict::Unexplained
    );
}

#[test]
fn the_experts_key_tonicized_by_the_reading_where_the_expert_has_left_it_is_unexplained() {
    let reading = [(chord_in("C", None, "E"), 6), (chord_in("C", Some("G"), "D"), 4)];
    let expert = [(chord_in("G", None, "E"), 5), (chord_in("C", None, "E"), 5)];
    assert_eq!(judge(&expert, &reading, (4, Judged::Whole)), KeyVerdict::Unexplained);
}

#[test]
fn the_other_mode_of_the_experts_tonic_is_parallel() {
    let verdict = verdict(&[(chord_in("C", None, "G"), 8)], &[(chord_in("c", None, "G"), 8)]);
    assert_eq!(verdict, KeyVerdict::Parallel);
}

#[test]
fn the_relative_key_with_a_cadence_in_it_nearby_is_relative() {
    let expert =
        [(chord_in("a", None, "C"), 2), (chord_in("a", None, "G"), 2), (chord_in("a", None, "C"), 4)];
    let reading = [(chord_in("C", None, "C"), 8)];
    assert_eq!(verdict(&expert, &reading), KeyVerdict::Relative);
}

#[test]
fn the_relative_key_without_a_cadence_in_it_is_unexplained() {
    let verdict = verdict(&[(chord_in("a", None, "C"), 8)], &[(chord_in("C", None, "C"), 8)]);
    assert_eq!(verdict, KeyVerdict::Unexplained);
}

#[test]
fn the_relative_key_is_unexplained_where_the_experts_key_has_a_cadence_nearby_too() {
    let expert = [
        (chord_in("a", None, "E"), 1),
        (minor_in("a", "A"), 1),
        (chord_in("a", None, "G"), 2),
        (chord_in("a", None, "C"), 4),
    ];
    let reading = [(chord_in("C", None, "C"), 8)];
    assert_eq!(judge(&expert, &reading, (4, Judged::Whole)), KeyVerdict::Unexplained);
}

#[test]
fn a_cadence_in_the_relative_key_beyond_the_reach_does_not_count() {
    let expert =
        [(chord_in("a", None, "C"), 6), (chord_in("a", None, "G"), 2), (chord_in("a", None, "C"), 2)];
    let reading = [(chord_in("C", None, "C"), 10)];
    assert_eq!(verdict(&expert, &reading), KeyVerdict::Unexplained);
}

#[test]
fn the_same_key_spelled_another_way_is_respelled() {
    let root = tpc_from_name("Db").unwrap();
    let flat = Key::parse("Db", "major").unwrap();
    let in_flat = Label::new(flat, None, Chord::new(root, Quality::Major), root);
    assert_eq!(verdict(&[(in_flat, 8)], &[(chord_in("C#", None, "C#"), 8)]), KeyVerdict::Respelled);
}

#[test]
fn an_unrelated_key_is_unexplained() {
    let verdict = verdict(&[(chord_in("C", None, "C"), 8)], &[(chord_in("F", None, "C"), 8)]);
    assert_eq!(verdict, KeyVerdict::Unexplained);
}

#[test]
fn a_bare_key_that_the_expert_took_before_the_moment_is_a_change_placed_elsewhere() {
    let expert = [(chord_in("G", None, "D"), 2), (chord_in("C", None, "C"), 6)];
    assert_eq!(judge(&expert, &[(chord_in("G", None, "C"), 8)], (4, Judged::Bare)), KeyVerdict::Placement);
}

#[test]
fn a_bare_key_that_the_expert_takes_only_after_the_moment_is_unexplained() {
    let expert = [(chord_in("C", None, "A"), 3), (chord_in("G", None, "D"), 5)];
    assert_eq!(judge(&expert, &[(chord_in("G", None, "A"), 8)], (0, Judged::Bare)), KeyVerdict::Unexplained);
}

#[test]
fn a_bare_key_that_the_expert_tonicizes_only_after_the_moment_is_unexplained() {
    let expert = [(chord_in("C", None, "E"), 3), (chord_in("C", Some("G"), "D"), 5)];
    assert_eq!(judge(&expert, &[(chord_in("G", None, "E"), 8)], (0, Judged::Bare)), KeyVerdict::Unexplained);
}

#[test]
fn a_key_alone_with_a_reading_that_the_expert_takes_after_the_moment_is_a_change_placed_elsewhere() {
    let expert = [(chord_in("C", None, "C"), 3), (chord_in("G", None, "D"), 5)];
    assert_eq!(judge(&expert, &[(chord_in("G", None, "C"), 8)], (0, Judged::Alone)), KeyVerdict::Placement);
}

#[test]
fn the_parallel_minor_alone_where_the_experts_chord_borrows_from_it_is_parallel() {
    let verdict = judge(&[(minor_in("C", "F"), 8)], &[(minor_in("c", "F"), 8)], (0, Judged::Alone));
    assert_eq!(verdict, KeyVerdict::Parallel);
}

#[test]
fn the_parallel_minor_alone_where_the_experts_chord_borrows_nothing_is_unexplained() {
    let verdict =
        judge(&[(chord_in("C", None, "G"), 8)], &[(chord_in("c", None, "G"), 8)], (0, Judged::Alone));
    assert_eq!(verdict, KeyVerdict::Unexplained);
}

#[test]
fn a_key_that_the_reading_tonicizes_is_unexplained_where_a_cadence_confirms_it() {
    let expert =
        [(chord_in("G", None, "D"), 2), (chord_in("G", None, "G"), 5), (chord_in("C", None, "F"), 3)];
    let reading = [(chord_in("C", Some("G"), "D"), 2), (chord_in("C", None, "E"), 8)];
    assert_eq!(judge(&expert, &reading, (4, Judged::Alone)), KeyVerdict::Unexplained);
    assert_eq!(judge(&expert, &reading, (4, Judged::Whole)), KeyVerdict::Unexplained);
}

#[test]
fn a_tonic_reached_from_an_inverted_dominant_confirms_no_key() {
    let d = tpc_from_name("D").unwrap();
    let inverted = Label::new(key("G"), None, Chord::new(d, Quality::Major), tpc_from_name("F#").unwrap());
    let expert = [(inverted, 2), (chord_in("G", None, "G"), 5), (chord_in("C", None, "F"), 3)];
    let reading = [(chord_in("C", Some("G"), "D"), 2), (chord_in("C", None, "E"), 8)];
    assert_eq!(judge(&expert, &reading, (4, Judged::Alone)), KeyVerdict::Tonicization);
}

#[test]
fn the_parallel_major_of_the_experts_minor_key_is_parallel_in_a_whole_reading() {
    let verdict = verdict(&[(chord_in("c", None, "G"), 8)], &[(chord_in("C", None, "G"), 8)]);
    assert_eq!(verdict, KeyVerdict::Parallel);
}

#[test]
fn the_parallel_major_of_the_experts_minor_key_alone_is_unexplained() {
    let verdict =
        judge(&[(chord_in("c", None, "G"), 8)], &[(chord_in("C", None, "G"), 8)], (0, Judged::Alone));
    assert_eq!(verdict, KeyVerdict::Unexplained);
}
