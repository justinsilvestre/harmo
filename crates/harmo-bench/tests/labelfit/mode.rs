use harmo::pitch::tpc_from_name;
use harmo::score::model::{Measure, Score};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::groundtruth::PlacedHarmony;
use harmo_bench::labelfit::mode::*;
use harmo_bench::labelfit::piece::PieceFit;

/// One label per 4/4 bar in G minor, each a triad given by its root and quality, over an empty score.
fn labeled_in_g_minor(chords: &[(&str, Quality)]) -> PieceFit {
    let key = Key::parse("G", "minor").unwrap();
    let harmony = |(bar, (root, quality)): (usize, &(&str, Quality))| {
        let chord = Chord::new(tpc_from_name(root).unwrap(), *quality);
        PlacedHarmony {
            time: 4.0 * bar as f64,
            label: Some(Label::new(key, None, chord, chord.root)),
            is_excluded: false,
            is_beyond_bar: false,
            measure: bar as i64 + 1,
            measure_suffix: String::new(),
            pitches: chord.members().collect(),
            cadence: None,
            is_phrase_end: false,
            is_dcml_phrase_end: false,
        }
    };
    let measure = |bar: usize| Measure {
        number: (bar + 1).to_string(),
        start: 4.0 * bar as f64,
        duration: 4.0,
        beats: 4,
        beat_type: 4,
    };
    let score = Score { measures: (0..chords.len()).map(measure).collect(), ..Score::default() };
    let harmonies: Vec<PlacedHarmony> = chords.iter().enumerate().map(harmony).collect();
    PieceFit::new(("piece".into(), "main".into(), vec![]), &score, &harmonies)
}

const MAJOR_PASSAGE: [(&str, Quality); 5] = [
    ("G", Quality::Major),
    ("C", Quality::Major),
    ("D", Quality::Major),
    ("E", Quality::Minor),
    ("G", Quality::Major),
];

#[test]
fn major_chords_labeled_in_minor_make_a_run() {
    let runs = find_mode_runs(&labeled_in_g_minor(&MAJOR_PASSAGE), 32.0);
    assert_eq!(runs.first().map(|r| r.other_mode_labels), Some(4));
}

#[test]
fn a_chord_of_the_named_mode_breaks_the_run() {
    let mut chords = MAJOR_PASSAGE.to_vec();
    chords[2] = ("C", Quality::Minor);
    assert!(find_mode_runs(&labeled_in_g_minor(&chords), 32.0).is_empty());
}

#[test]
fn borrowed_chords_without_the_other_tonic_are_mixture() {
    let chords = [("C", Quality::Major), ("E", Quality::Minor), ("C", Quality::Major), ("D", Quality::Major)];
    assert!(find_mode_runs(&labeled_in_g_minor(&chords), 32.0).is_empty());
}

#[test]
fn a_major_tonic_alone_is_not_a_run() {
    let chords = [("G", Quality::Major); 4];
    assert!(find_mode_runs(&labeled_in_g_minor(&chords), 32.0).is_empty());
}
