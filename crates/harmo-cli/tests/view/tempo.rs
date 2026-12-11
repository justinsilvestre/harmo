use harmo::score::model::Measure;
use harmo::score::model::Offset;
use harmo_cli::view::tempo::*;

/// The tempos of a one-part score of four-quarter measures with the given contents.
fn tempos_in(measures_xml: &[&str]) -> Vec<Tempo> {
    let measure = |index: usize| Measure {
        number: (index + 1).to_string(),
        start: 4.0 * index as f64,
        duration: 4.0,
        beats: 4,
        beat_type: 4,
    };
    let measures: Vec<Measure> = (0..measures_xml.len()).map(measure).collect();
    let body: String = measures_xml.iter().map(|xml| format!("<measure>{xml}</measure>")).collect();
    tempos_of(&format!("<score-partwise><part id=\"P1\">{body}</part></score-partwise>"), &measures)
}

fn tempo(start: Offset, quarters_per_minute: f64) -> Tempo {
    Tempo { start, quarters_per_minute }
}

const DOTTED_QUARTER_AT_60: &str = "<direction><direction-type><metronome><beat-unit>quarter</beat-unit>\
    <beat-unit-dot/><per-minute>60</per-minute></metronome></direction-type></direction>";

#[test]
fn a_sounding_tempo_applies_from_the_start_of_its_measure() {
    let tempos = tempos_in(&["", "<direction><sound tempo=\"72\"/></direction>"]);
    assert_eq!(tempos, [tempo(4.0, 72.0)]);
}

#[test]
fn a_metronome_mark_counts_in_quarter_notes() {
    assert_eq!(tempos_in(&[DOTTED_QUARTER_AT_60]), [tempo(0.0, 90.0)]);
}

#[test]
fn a_sounding_tempo_takes_the_place_of_a_metronome_mark_in_its_measure() {
    let both = format!("<sound tempo=\"88\"/>{DOTTED_QUARTER_AT_60}");
    assert_eq!(tempos_in(&[&both]), [tempo(0.0, 88.0)]);
}

#[test]
fn the_last_of_two_tempos_in_a_measure_is_kept() {
    let tempos = tempos_in(&["<sound tempo=\"60\"/><sound tempo=\"100\"/>"]);
    assert_eq!(tempos, [tempo(0.0, 100.0)]);
}

#[test]
fn a_repeat_of_the_tempo_before_is_dropped() {
    let tempos = tempos_in(&["<sound tempo=\"60\"/>", "<sound tempo=\"60\"/>", "<sound tempo=\"80\"/>"]);
    assert_eq!(tempos, [tempo(0.0, 60.0), tempo(8.0, 80.0)]);
}

#[test]
fn a_metronome_mark_without_a_number_gives_no_tempo() {
    let mark = "<metronome><beat-unit>quarter</beat-unit><per-minute>c. 60</per-minute></metronome>";
    assert_eq!(tempos_in(&[mark]), []);
}

#[test]
fn a_score_without_tempo_marks_gives_none() {
    assert_eq!(tempos_in(&["<sound dynamics=\"80\"/>", ""]), []);
}
