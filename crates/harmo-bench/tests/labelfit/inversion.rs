use harmo::pitch::tpc_from_name;
use harmo::score::model::{Measure, Note, Score};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::groundtruth::PlacedHarmony;
use harmo_bench::labelfit::inversion::*;
use harmo_bench::labelfit::piece::PieceFit;

/// One bar of C-E-G per entry, over the given bass in the bottom part, labeled I in the given inversion.
fn piece(bars: &[(&str, u8)]) -> PieceFit {
    let tpc = |name: &str| tpc_from_name(name).unwrap();
    let note = |bar: usize, name: &str, midi: i32, part: u16| Note {
        onset: 4.0 * bar as f64,
        duration: 4.0,
        tpc: tpc(name),
        midi,
        part,
        voice: 1,
        tied_from_previous: false,
        has_fermata: false,
    };
    let notes = bars.iter().enumerate().flat_map(|(bar, (bass, _))| {
        [note(bar, "C", 72, 0), note(bar, "E", 76, 0), note(bar, "G", 79, 0), note(bar, bass, 48, 1)]
    });
    let measure = |bar: usize| Measure {
        number: (bar + 1).to_string(),
        start: 4.0 * bar as f64,
        duration: 4.0,
        beats: 4,
        beat_type: 4,
    };
    let measures = (0..bars.len()).map(measure).collect();
    let score = Score { notes: notes.collect(), measures, ..Score::default() };
    let key = Key::parse("C", "major").unwrap();
    let chord = Chord::new(tpc("C"), Quality::Major);
    let harmony = |(bar, (_, inversion)): (usize, &(&str, u8))| PlacedHarmony {
        time: 4.0 * bar as f64,
        label: Some(Label::new(key, None, chord, chord.members().nth(*inversion as usize).unwrap())),
        is_excluded: false,
        is_beyond_bar: false,
        measure: bar as i64 + 1,
        measure_suffix: String::new(),
        pitches: chord.members().collect(),
        cadence: None,
        is_phrase_end: false,
        is_dcml_phrase_end: false,
    };
    let harmonies: Vec<PlacedHarmony> = bars.iter().enumerate().map(harmony).collect();
    PieceFit::new(("piece".into(), "main".into(), vec![]), &score, &harmonies)
}

#[test]
fn a_first_inversion_over_the_root_is_listed() {
    let runs = find_inversion_runs(&piece(&[("E", 1), ("C", 1), ("E", 1)]));
    assert_eq!(runs.iter().map(|r| r.first_measure.as_str()).collect::<Vec<_>>(), ["2"]);
}

#[test]
fn a_bass_held_through_another_label_is_a_pedal() {
    assert!(find_inversion_runs(&piece(&[("C", 0), ("C", 1)])).is_empty());
}
