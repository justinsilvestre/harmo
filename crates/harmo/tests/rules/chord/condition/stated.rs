use super::{chord, hear_through, slices};
use harmo::rules::chord::condition::Ruled;
use harmo::rules::chord::condition::stated::Missing;
use harmo::theory::chord::Quality;

#[test]
fn a_seventh_chord_whose_seventh_has_not_sounded_is_ruled_out() {
    let slices = slices(&[(0.0, &[("G", 43, 1, true), ("B", 59, 2, true), ("D", 62, 3, true)])]);
    let heard = hear_through(&slices, chord("G", Quality::DominantSeventh), 0, 0);
    assert_eq!(heard, Err(Ruled::Unstated(Missing::Seventh)));
}

#[test]
fn a_seventh_that_sounds_by_the_look_ahead_is_heard_from_the_chords_start() {
    let slices = slices(&[
        (0.0, &[("G", 43, 1, true), ("B", 59, 2, true), ("D", 62, 3, true)]),
        (1.0, &[("G", 43, 1, false), ("B", 59, 2, false), ("F", 65, 3, true)]),
    ]);
    assert!(hear_through(&slices, chord("G", Quality::DominantSeventh), 0, 0).is_ok());
}

#[test]
fn a_triad_whose_root_has_not_sounded_is_held() {
    let slices = slices(&[(0.0, &[("E", 52, 1, true), ("G", 55, 2, true)])]);
    assert!(hear_through(&slices, chord("C", Quality::Major), 0, 0).is_ok());
}

#[test]
fn a_members_letter_sounding_altered_rules_the_chord_out() {
    let slices = slices(&[(0.0, &[("D", 50, 1, true), ("F#", 54, 2, true), ("A", 57, 3, true)])]);
    let heard = hear_through(&slices, chord("D", Quality::Minor), 0, 0);
    assert_eq!(heard, Err(Ruled::Unstated(Missing::Altered)));
}
