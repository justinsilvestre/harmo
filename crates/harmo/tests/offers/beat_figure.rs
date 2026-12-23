use harmo::offers::beat_figure::*;
use harmo::pitch::Tpc;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::label::Label;

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

fn note(name: &str, midi: i32) -> SliceNote {
    SliceNote { tpc: tpc(name), midi, attacked: true, onset_level: 2, part: 0, voice: 1, melody: false }
}

/// One slice per quarter note of a bar of 4/4, each sounding the given notes.
fn slices(beats: &[Vec<SliceNote>]) -> Vec<Slice> {
    let slice = |(index, notes): (usize, &Vec<SliceNote>)| Slice {
        start: index as f64,
        duration: 1.0,
        notes: notes.clone(),
        measure: 0,
        metric_level: 2,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    beats.iter().enumerate().map(slice).collect()
}

/// Returns the figure heard in each beat of the bar inside a harmony of C major.
fn figures(beats: &[Vec<SliceNote>], root: &str, quality: Quality, bass: &str) -> Vec<String> {
    let key = Key::parse("C", "major").unwrap();
    let label = Label::new(key, None, Chord::new(tpc(root), quality), tpc(bass));
    let slices = slices(beats);
    (0..4).map(|beat| figure_between(&slices, label, (beat as f64, beat as f64 + 1.0)).figure()).collect()
}

#[test]
fn bass_moving_to_the_third_on_a_beat_gives_a_first_inversion_from_there() {
    let root = vec![note("C", 48), note("E", 64), note("G", 67)];
    let third = vec![note("E", 52), note("G", 67), note("C", 72)];
    let beats = [root.clone(), root, third.clone(), third];
    assert_eq!(figures(&beats, "C", Quality::Major, "C"), ["I", "I", "I6", "I6"]);
}

#[test]
fn a_seventh_is_heard_only_in_the_beats_where_it_sounds() {
    let triad = vec![note("G", 43), note("B", 59), note("D", 62)];
    let seventh = vec![note("G", 43), note("B", 59), note("F", 65)];
    let beats = [triad.clone(), seventh, triad.clone(), triad];
    assert_eq!(figures(&beats, "G", Quality::Major, "G"), ["V", "V7", "V", "V"]);
}

#[test]
fn a_beat_without_a_chord_tone_keeps_the_labels_bass() {
    let third = vec![note("E", 52), note("G", 67), note("C", 72)];
    let foreign = vec![note("D", 50), note("F", 65)];
    let beats = [third, foreign.clone(), foreign.clone(), foreign];
    assert_eq!(figures(&beats, "C", Quality::Major, "E"), ["I6", "I6", "I6", "I6"]);
}
