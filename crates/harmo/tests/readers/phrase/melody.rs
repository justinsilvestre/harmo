use harmo::readers::phrase::melody::*;
use harmo::score::model::Note;
use harmo::score::model::Score;

fn note(onset: f64, midi: i32, part: u16, voice: u16) -> Note {
    let tpc = 0;
    let (tied_from_previous, has_fermata) = (false, false);
    Note { onset, duration: 1.0, tpc, midi, part, voice, tied_from_previous, has_fermata }
}

#[test]
fn the_melody_is_the_first_voice_of_the_first_part() {
    let notes = vec![note(0.0, 60, 0, 1), note(1.0, 72, 0, 5), note(2.0, 79, 1, 1), note(3.0, 62, 0, 1)];
    let score = Score { notes, ..Score::default() };
    let onsets: Vec<f64> = melody_of(&score).iter().map(|n| n.onset).collect();
    assert_eq!(onsets, vec![0.0, 3.0]);
}

#[test]
fn a_chord_in_the_melody_counts_once() {
    let score = Score { notes: vec![note(0.0, 60, 0, 1), note(0.0, 64, 0, 1)], ..Score::default() };
    assert_eq!(melody_of(&score).len(), 1);
}
