use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::equivalence::detail::JudgedReading;
use harmo_bench::equivalence::{Credit, Equivalences, ExpertEquivalents, ExpertView, FrameSounds, Judging};

/// A root-position major or minor triad in a major key.
fn chord_in(key: &str, root: &str, quality: Quality) -> Label {
    let root = tpc_from_name(root).unwrap();
    Label::new(Key::parse(key, "major").unwrap(), None, Chord::new(root, quality), root)
}

fn frames_of(spans: &[(Label, usize)]) -> Vec<Option<Label>> {
    spans.iter().flat_map(|&(label, frames)| std::iter::repeat_n(Some(label), frames)).collect()
}

/// Returns how the reading matches the expert at the frame, with every equivalence but the applied one.
fn credit(
    expert: &[(Label, usize)],
    reading: &[(Label, usize)],
    frame: usize,
    pivot_frames: usize,
) -> Option<Credit> {
    let labels = frames_of(expert);
    let sounds = FrameSounds {
        sounding: vec![0; labels.len()],
        lowest: vec![None; labels.len()],
        lowest_midi: vec![[u8::MAX; 12]; labels.len()],
        rising: vec![0; labels.len()],
    };
    let equivalents = ExpertEquivalents::new(&labels, &sounds);
    let equivalences = Equivalences::ALL.without(Credit::Applied);
    let judging = Judging { reach: 0, detail_frames: 0, pivot_frames, equivalences, inversion_heard: false };
    let view = ExpertView { labels: &labels, equivalents: &equivalents, sounds: &sounds, judging };
    let reading_labels = frames_of(reading);
    view.credit_in(&JudgedReading::new(&reading_labels), frame)
}

fn c_major_in(key: &str) -> Label {
    chord_in(key, "C", Quality::Major)
}

fn d_major_in(key: &str) -> Label {
    chord_in(key, "D", Quality::Major)
}

fn g_major_in(key: &str) -> Label {
    chord_in(key, "G", Quality::Major)
}

/// The expert changes from C to G at the C major chord (I = IV), then V–I in G.
fn expert_at_the_pivot() -> Vec<(Label, usize)> {
    vec![(g_major_in("C"), 4), (c_major_in("G"), 4), (d_major_in("G"), 4), (g_major_in("G"), 4)]
}

#[test]
fn a_common_chord_written_in_the_old_key_counts_as_pivot() {
    let reading = [(g_major_in("C"), 4), (c_major_in("C"), 4), (d_major_in("G"), 4), (g_major_in("G"), 4)];
    assert_eq!(credit(&expert_at_the_pivot(), &reading, 5, 64), Some(Credit::Pivot));
}

#[test]
fn a_change_of_key_written_too_far_away_does_not_count() {
    let reading = [(g_major_in("C"), 4), (c_major_in("C"), 4), (d_major_in("G"), 4), (g_major_in("G"), 4)];
    assert_eq!(credit(&expert_at_the_pivot(), &reading, 5, 2), None);
}

#[test]
fn a_change_to_another_key_does_not_count() {
    let reading = [(g_major_in("C"), 4), (c_major_in("F"), 4), (d_major_in("G"), 4), (g_major_in("G"), 4)];
    assert_eq!(credit(&expert_at_the_pivot(), &reading, 5, 64), None);
}

#[test]
fn a_chord_of_only_the_new_key_between_the_changes_rules_out_the_run() {
    let reading = [(g_major_in("C"), 4), (c_major_in("C"), 4), (d_major_in("C"), 4), (g_major_in("G"), 4)];
    assert_eq!(credit(&expert_at_the_pivot(), &reading, 5, 64), None);
}

#[test]
fn a_chord_of_only_the_new_key_written_in_the_old_does_not_count() {
    let reading = [(g_major_in("C"), 4), (c_major_in("C"), 4), (d_major_in("C"), 4), (g_major_in("G"), 4)];
    assert_eq!(credit(&expert_at_the_pivot(), &reading, 9, 64), None);
}

#[test]
fn the_expert_writing_the_change_late_counts_too() {
    let expert = [(g_major_in("C"), 4), (c_major_in("C"), 4), (d_major_in("G"), 4), (g_major_in("G"), 4)];
    assert_eq!(credit(&expert, &expert_at_the_pivot(), 5, 64), Some(Credit::Pivot));
}

#[test]
fn a_reading_that_returns_to_the_old_key_shares_no_change() {
    let reading = [(g_major_in("C"), 4), (c_major_in("C"), 4), (d_major_in("G"), 4), (g_major_in("C"), 4)];
    let expert = [(g_major_in("C"), 4), (c_major_in("G"), 4), (g_major_in("G"), 8)];
    assert_eq!(credit(&expert, &reading, 13, 64), None);
}
