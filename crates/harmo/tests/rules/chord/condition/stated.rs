use super::{chord, hear_through, slices};
use harmo::rules::chord::condition::Ruled;
use harmo::rules::chord::condition::stated::Missing;
use harmo::theory::chord::Quality;

const G_TRIAD: &[super::Spec] = &[("G", 43, 1, true), ("B", 59, 2, true), ("D", 62, 3, true)];

/// Whether G7 still awaits a member after a G triad and then the notes given.
fn seventh_awaited(then: &'static [super::Spec]) -> Result<bool, Ruled> {
    let slices = slices(&[(0.0, G_TRIAD), (4.0, then)]);
    let heard = hear_through(&slices, chord("G", Quality::DominantSeventh), 0, 1);
    heard.map(|listening| listening.awaits_member)
}

#[test]
fn a_seventh_chord_awaits_its_seventh_while_its_root_is_still_heard() {
    assert_eq!(seventh_awaited(&[("G", 43, 1, false), ("B", 59, 2, true)]), Ok(true));
}

#[test]
fn a_seventh_that_joins_the_root_settles_the_chord_however_late() {
    assert_eq!(seventh_awaited(&[("G", 43, 1, false), ("B", 59, 2, false), ("F", 65, 3, true)]), Ok(false));
}

#[test]
fn a_root_left_by_step_before_the_seventh_sounds_rules_the_chord_out() {
    assert_eq!(seventh_awaited(&[("A", 45, 1, true)]), Err(Ruled::Unstated(Missing::Seventh)));
}

#[test]
fn a_seventh_chord_with_neither_root_nor_seventh_is_ruled_out() {
    let slices = slices(&[(0.0, &[("B", 59, 2, true), ("D", 62, 3, true)])]);
    let heard = hear_through(&slices, chord("G", Quality::DominantSeventh), 0, 0);
    assert_eq!(heard, Err(Ruled::Unstated(Missing::Root)));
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

#[test]
fn a_members_letter_sounding_altered_rules_the_chord_out_though_the_member_sounds_soon_after() {
    let slices = slices(&[
        (0.0, &[("D", 50, 1, true), ("F#", 54, 2, true), ("A", 57, 3, true)]),
        (1.0, &[("D", 50, 1, false), ("F", 53, 2, true), ("A", 57, 3, false)]),
    ]);
    let heard = hear_through(&slices, chord("D", Quality::Minor), 0, 0);
    assert_eq!(heard, Err(Ruled::Unstated(Missing::Altered)));
}

#[test]
fn a_chromatic_tone_beside_a_member_sounding_with_it_leaves_the_chord_going_on() {
    let slices = slices(&[
        (0.0, &[("F#", 42, 1, true), ("A#", 58, 2, true), ("C#", 61, 3, true)]),
        (1.0, &[("F#", 42, 1, false), ("A#", 58, 2, false), ("F", 65, 3, true)]),
        (2.0, &[("F#", 42, 1, false), ("A#", 58, 2, false), ("F#", 66, 3, true)]),
    ]);
    assert!(hear_through(&slices, chord("F#", Quality::Major), 0, 1).is_ok());
}

#[test]
fn an_augmented_triad_whose_fifth_has_not_sounded_awaits_it() {
    let slices = slices(&[(0.0, &[("Eb", 51, 1, true), ("G", 55, 2, true)])]);
    let heard = hear_through(&slices, chord("Eb", Quality::Augmented), 0, 0);
    assert!(heard.is_ok_and(|listening| listening.awaits_member));
}

#[test]
fn an_augmented_triad_whose_fifth_sounds_is_held() {
    let slices = slices(&[(0.0, &[("Eb", 51, 1, true), ("G", 55, 2, true), ("B", 59, 3, true)])]);
    assert!(hear_through(&slices, chord("Eb", Quality::Augmented), 0, 0).is_ok());
}

#[test]
fn a_chromatic_passing_tone_on_a_members_letter_leaves_the_chord_going_on() {
    let slices = slices(&[
        (0.0, &[("C", 48, 1, true), ("E", 64, 2, true), ("G", 67, 3, true)]),
        (1.0, &[("C", 48, 1, false), ("E", 64, 2, false), ("G#", 68, 3, true)]),
        (2.0, &[("C", 48, 1, false), ("E", 64, 2, false), ("A", 69, 3, true)]),
    ]);
    assert!(hear_through(&slices, chord("C", Quality::Major), 0, 1).is_ok());
}

#[test]
fn a_chromatic_passing_tone_on_a_members_letter_at_the_chords_first_slice_leaves_it_entering() {
    let slices = slices(&[
        (0.0, &[("C#", 49, 1, true), ("E", 76, 3, true), ("G", 79, 4, true)]),
        (1.0, &[("D", 50, 1, true), ("D#", 75, 3, true), ("F#", 78, 4, true)]),
        (2.0, &[("G", 55, 1, true), ("C#", 73, 3, true), ("Bb", 82, 4, true)]),
    ]);
    assert!(hear_through(&slices, chord("D", Quality::Major), 1, 1).is_ok());
}

#[test]
fn a_chromatic_appoggiatura_on_a_members_letter_sounding_with_the_member_leaves_the_chord_entering() {
    let slices = slices(&[
        (0.0, &[("C", 48, 1, true), ("E", 64, 2, true), ("G", 67, 3, true), ("Eb", 75, 4, true)]),
        (1.0, &[("C", 48, 1, false), ("E", 64, 2, false), ("G", 67, 3, false), ("E", 76, 4, true)]),
    ]);
    assert!(hear_through(&slices, chord("C", Quality::Major), 0, 1).is_ok());
}
