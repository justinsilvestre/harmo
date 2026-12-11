use harmo::pitch::{pitch_class, tpc_from_name};
use harmo::score::frames::LabelRuns;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::equivalence::detail::JudgedReading;
use harmo_bench::equivalence::{Equivalences, ExpertEquivalents, ExpertView, FrameSounds, Judging};
use harmo_bench::practical::Category;
use harmo_bench::practical::ExpertRuns;
use harmo_bench::practical::ReadingRuns;
use harmo_bench::practical::chord::ChordPlace;
use harmo_bench::practical::layers::*;

/// A root-position chord on `root` in the major key on `tonic`.
fn label(tonic: &str, root: &str, quality: Quality) -> Label {
    let root = tpc_from_name(root).unwrap();
    Label::new(Key::parse(tonic, "major").unwrap(), None, Chord::new(root, quality), root)
}

/// Four frames sounding a G major triad over G.
fn sounds() -> FrameSounds {
    let mask =
        ["G", "B", "D"].iter().fold(0, |mask, name| mask | 1 << pitch_class(tpc_from_name(name).unwrap()));
    FrameSounds {
        sounding: vec![mask; 4],
        lowest: vec![Some(pitch_class(tpc_from_name("G").unwrap())); 4],
        lowest_midi: vec![[u8::MAX; 12]; 4],
    }
}

/// Returns the category of the reading's chord at the first of four frames, each label held throughout,
/// where the notes state a chord.
fn category(expert: Label, reading: Label) -> Option<Category> {
    category_in(expert, reading, false)
}

/// Returns the category as `category` does, where the notes state a chord or, if `thin`, none.
fn category_in(expert: Label, reading: Label, thin: bool) -> Option<Category> {
    let sounds = sounds();
    let labels = vec![Some(expert); 4];
    let equivalents = ExpertEquivalents::new(&labels, &sounds);
    let judging = Judging {
        reach: 0,
        detail_frames: 0,
        pivot_frames: 4,
        equivalences: Equivalences::ALL,
        inversion_heard: false,
    };
    let view = ExpertView { labels: &labels, equivalents: &equivalents, sounds: &sounds, judging };
    let expert_runs = LabelRuns::new(&labels);
    let reading_labels = vec![Some(reading); 4];
    let (reading, runs) = (JudgedReading::new(&reading_labels), LabelRuns::new(&reading_labels));
    let place = ChordPlace { sounds: &sounds, frame: 0, fit_at_frame: true, thin };
    chord_category(
        &ExpertRuns { view: &view, runs: &expert_runs },
        &ReadingRuns { reading: &reading, runs: &runs },
        &place,
    )
}

#[test]
fn the_experts_chord_in_another_key_is_right() {
    let expert = label("C", "G", Quality::Major);
    assert_eq!(category(expert, label("G", "G", Quality::Major)), Some(Category::Right));
}

#[test]
fn another_chord_that_fits_the_notes_as_well_where_they_state_a_chord_is_unexplained() {
    let (expert, reading) = (label("C", "A", Quality::Minor), label("C", "G", Quality::Major));
    assert_eq!(category(expert, reading), Some(Category::Unexplained));
}

#[test]
fn another_chord_that_fits_the_notes_as_well_where_they_state_none_is_defensible() {
    let (expert, reading) = (label("C", "A", Quality::Minor), label("C", "G", Quality::Major));
    assert_eq!(category_in(expert, reading, true), Some(Category::Defensible));
}

#[test]
fn a_chord_that_fits_the_notes_worse_is_unexplained() {
    let (expert, reading) = (label("C", "G", Quality::Major), label("C", "A", Quality::Minor));
    assert_eq!(category(expert, reading), Some(Category::Unexplained));
}
