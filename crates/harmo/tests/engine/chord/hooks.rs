use harmo::engine::chord::hooks::*;
use harmo::engine::model::{ChordHypothesisId, Function, Reading};
use harmo::engine::test_layers::{key_segment, path_of};
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::{Key, Mode};

#[test]
fn a_chord_history_gives_the_chord_segments_most_recent_first() {
    let key = Key::new(tpc_from_name("C").unwrap(), Mode::Major);
    let reading = |root: &str| Reading {
        chord: Chord::new(tpc_from_name(root).unwrap(), Quality::Major),
        function: Function::diatonic(key),
    };
    let path = path_of(&["C", "F", "G"].map(|root| key_segment(reading(root))));
    let history = ChordHistory::new(&path, &[], ChordHypothesisId::new(2));
    let starts: Vec<u32> = history.segments().map(|s| s.start).collect();
    assert_eq!(starts, [2, 1, 0]);
}
