use crate::common::{analyze_fixture, fixture_document, list};
use harmo::offers::main_line::{LineChord, MainLine};
use harmo::theory::label::Label;
use serde_json::Value;

/// The main line of a fixture after each slice, and once the whole piece has been heard.
fn lines_of(fixture: &str) -> (Vec<Vec<LineChord>>, Vec<LineChord>) {
    let analyzed = analyze_fixture(fixture);
    let line = MainLine::of(&analyzed.analysis, &analyzed.slices, &analyzed.config);
    ((0..analyzed.slices.len()).map(|at| line.after(at)).collect(), line.whole().to_vec())
}

fn read(line: &[LineChord]) -> Vec<((usize, usize), Label)> {
    line.iter().map(|chord| (chord.span.slices, chord.span.label)).collect()
}

fn figures(line: &[LineChord]) -> Vec<String> {
    line.iter()
        .map(|chord| format!("{}: {}", chord.span.label.key.name(), chord.span.label.figure()))
        .collect()
}

#[test]
fn each_span_has_a_reading_that_shares_the_first_rank_once_settled() {
    for fixture in ["cadence", "modulation", "tonicization", "applied_dominant"] {
        let document = fixture_document(fixture);
        let is_first = |span: &Value| {
            let same = |offer: &&Value| offer["reading"] == span["reading"];
            list(&span["settled"], "joint").iter().find(same).is_some_and(|offer| offer["rank"] == 1)
        };
        assert!(list(&document, "segments").iter().all(is_first), "{fixture}");
    }
}

#[test]
fn a_modulation_is_told_through_its_common_chord() {
    let (_, whole) = lines_of("modulation");
    assert_eq!(figures(&whole)[3..7], ["C: I", "C: vi", "G: V7", "G: I"]);
}

#[test]
fn the_line_after_the_last_slice_is_the_whole_line() {
    let (after, whole) = lines_of("modulation");
    assert_eq!(read(after.last().unwrap()), read(&whole));
}

#[test]
fn the_line_after_each_slice_covers_the_music_heard_without_gaps() {
    let (after, _) = lines_of("tonicization");
    for (at, line) in after.iter().enumerate() {
        let slices: Vec<usize> =
            line.iter().flat_map(|chord| chord.span.slices.0..chord.span.slices.1).collect();
        assert_eq!(slices, (0..=at).collect::<Vec<_>>());
    }
}
