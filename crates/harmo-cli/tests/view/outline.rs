use harmo::score::model::Note;
use harmo::score::model::{Measure, Offset, Score};
use harmo_cli::view::outline::*;

fn measure(number: &str, start: Offset, duration: Offset) -> Measure {
    Measure { number: number.into(), start, duration, beats: 3, beat_type: 4 }
}

fn first_beats(measures: Vec<Measure>) -> Vec<f64> {
    let score = Score { measures, ..Score::default() };
    outline(&score, String::new(), vec![]).measures.iter().map(|m| m.first_beat).collect()
}

fn note(onset: Offset, duration: Offset, midi: i32) -> Note {
    Note { onset, duration, tpc: 0, midi, part: 0, voice: 1, tied_from_previous: false, has_fermata: false }
}

#[test]
fn notes_are_in_order_of_onset_and_then_of_pitch() {
    let notes = vec![note(1.0, 1.0, 60), note(0.0, 2.0, 67), note(0.0, 0.5, 48)];
    let score = Score { notes, ..Score::default() };
    let outlined = outline(&score, String::new(), vec![]).notes;
    assert_eq!(outlined, [(0.0, 0.5, 48), (0.0, 2.0, 67), (1.0, 1.0, 60)]);
}

#[test]
fn an_opening_pickup_starts_on_the_beat_it_sounds() {
    assert_eq!(first_beats(vec![measure("0", 0.0, 1.0), measure("1", 1.0, 3.0)]), [3.0, 1.0]);
}

#[test]
fn a_bar_cut_short_by_a_repeat_starts_on_its_first_beat_and_the_pickup_after_it_completes_it() {
    let measures = vec![measure("7", 0.0, 3.0), measure("8", 3.0, 2.0), measure("9", 5.0, 1.0)];
    assert_eq!(first_beats(measures), [1.0, 1.0, 3.0]);
}

#[test]
fn the_title_joins_composer_work_and_movement_once_each() {
    let xml = "<score-partwise><work><work-title>Chorale 1:</work-title></work>\
        <movement-title>Chorale 1:</movement-title><identification>\
        <creator type=\"composer\">J. S. Bach</creator></identification></score-partwise>";
    assert_eq!(title_of(xml).as_deref(), Some("J. S. Bach, Chorale 1"));
}
