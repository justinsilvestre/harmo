//! Tests of `harmo::readers::beneath`, on chords written out as they follow one another in C major or C minor.

use harmo::pitch::tpc_from_name;
use harmo::readers::beneath::{ChordHeard, How, decorations};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;

/// A chord by its root, quality and bass, the quarter notes it lasts and the metrical level it begins on.
type Written = (&'static str, Quality, &'static str, f64, u8);

const TONIC: Written = ("C", Quality::Major, "C", 2.0, 4);
const DOMINANT: Written = ("G", Quality::Major, "G", 2.0, 4);

fn labelled((root, quality, bass, ..): Written, applied_to: Option<&str>) -> Label {
    let tpc = |name: &str| tpc_from_name(name).unwrap();
    let goal = applied_to.map(|tonic| Key::parse(tonic, "major").unwrap());
    Label::new(Key::parse("C", "major").unwrap(), goal, Chord::new(tpc(root), quality), tpc(bass))
}

fn line(chords: &[Written]) -> Vec<ChordHeard> {
    let mut start = 0.0;
    let mut heard = |&chord: &Written| {
        let (label, end) = (labelled(chord, None), start + chord.3);
        let heard = ChordHeard { label, start, end, level: chord.4, is_ending: false };
        start = end;
        heard
    };
    chords.iter().map(&mut heard).collect()
}

/// Returns each decorating chord with the chord beneath it, by their places, and how it decorates.
fn found(chords: &[ChordHeard]) -> Vec<(usize, usize, How)> {
    decorations(chords).iter().map(|found| (found.chord, found.main, found.how)).collect()
}

#[test]
fn a_chord_whose_bass_steps_from_the_tonic_to_its_sixth_chord_passes_within_the_tonic() {
    let passing = ("B", Quality::Diminished, "D", 1.0, 2);
    let chords = line(&[TONIC, passing, ("C", Quality::Major, "E", 1.0, 3)]);
    assert_eq!(found(&chords), [(1, 0, How::Passing)]);
}

#[test]
fn a_six_four_over_the_held_root_of_the_tonic_decorates_the_tonic() {
    let chords = line(&[TONIC, ("F", Quality::Major, "C", 1.0, 2), TONIC]);
    assert_eq!(found(&chords), [(1, 0, How::OverHeldBass)]);
}

#[test]
fn a_dominant_in_root_position_between_two_tonics_has_work_of_its_own() {
    assert_eq!(found(&line(&[TONIC, ("G", Quality::Major, "G", 1.0, 2), TONIC])), []);
}

#[test]
fn an_inverted_dominant_between_two_tonics_decorates_them_even_on_a_stronger_beat() {
    let dominant = ("G", Quality::DominantSeventh, "B", 4.0, 4);
    let chords = line(&[("C", Quality::Major, "C", 2.0, 3), dominant, TONIC]);
    assert_eq!(found(&chords), [(1, 0, How::Neighbor)]);
}

#[test]
fn a_chord_longer_and_stronger_than_the_one_before_it_has_work_of_its_own() {
    let supertonic = ("D", Quality::Minor, "D", 4.0, 4);
    assert_eq!(found(&line(&[("C", Quality::Major, "C", 1.0, 2), supertonic, TONIC])), []);
}

#[test]
fn a_tonic_on_a_weaker_beat_between_two_dominants_decorates_the_dominant() {
    let chords = line(&[DOMINANT, ("C", Quality::Major, "C", 2.0, 3), DOMINANT]);
    assert_eq!(found(&chords), [(1, 0, How::IncompleteNeighbor)]);
}

#[test]
fn a_tonic_that_resolves_an_inverted_dominant_seventh_has_work_of_its_own() {
    let dominant = ("G", Quality::DominantSeventh, "B", 2.0, 4);
    assert_eq!(found(&line(&[dominant, ("C", Quality::Major, "C", 2.0, 3), DOMINANT])), []);
}

#[test]
fn a_tonic_that_resolves_a_dominant_seventh_in_root_position_has_work_of_its_own() {
    let seventh = ("G", Quality::DominantSeventh, "G", 2.0, 4);
    assert_eq!(found(&line(&[seventh, ("C", Quality::Major, "C", 2.0, 3), DOMINANT])), []);
}

#[test]
fn a_six_four_over_a_dominant_already_reached_decorates_it_over_the_held_bass() {
    let seventh = ("G", Quality::DominantSeventh, "G", 2.0, 4);
    let chords = line(&[seventh, ("C", Quality::Major, "G", 1.0, 2), seventh]);
    assert_eq!(found(&chords), [(1, 0, How::OverHeldBass)]);
}

#[test]
fn a_supertonic_that_goes_on_through_another_of_its_forms_to_the_dominant_has_work_of_its_own() {
    let (fourth, held) = (("F", Quality::Major, "F", 2.0, 4), ("D", Quality::Minor, "F", 1.0, 3));
    let chords = line(&[fourth, held, ("D", Quality::MinorSeventh, "D", 1.0, 2), DOMINANT]);
    assert_eq!(found(&chords), []);
}

#[test]
fn a_sixth_chord_that_goes_on_to_its_own_root_stands_by_itself() {
    let chords = line(&[
        ("E", Quality::Minor, "E", 2.0, 4),
        ("C", Quality::Major, "E", 1.0, 3),
        TONIC,
        ("A", Quality::Minor, "A", 2.0, 4),
    ]);
    assert_eq!(found(&chords), []);
}

#[test]
fn a_chord_at_which_a_phrase_ends_has_work_of_its_own() {
    let mut chords = line(&[TONIC, ("F", Quality::Major, "C", 1.0, 2), TONIC]);
    chords[1].is_ending = true;
    assert_eq!(found(&chords), []);
}

#[test]
fn an_applied_chord_that_goes_to_its_goal_has_work_of_its_own() {
    let applied = ("F#", Quality::Diminished, "F#", 1.0, 2);
    let mut chords = line(&[DOMINANT, applied, DOMINANT]);
    chords[1].label = labelled(applied, Some("G"));
    assert_eq!(found(&chords), []);
}

#[test]
fn a_chord_that_an_applied_chord_goes_to_has_work_of_its_own() {
    let applied = ("C", Quality::DominantSeventh, "C", 1.0, 2);
    let mut chords = line(&[applied, ("F", Quality::Major, "C", 1.0, 3), applied]);
    chords[0].label = labelled(applied, Some("F"));
    chords[2].label = chords[0].label;
    assert_eq!(found(&chords), []);
}

#[test]
fn a_dominant_that_moves_from_root_position_to_an_inversion_has_work_of_its_own() {
    let chords = line(&[
        ("C", Quality::Major, "E", 1.0, 4),
        ("G", Quality::Major, "G", 1.0, 2),
        ("G", Quality::Major, "B", 1.0, 3),
        TONIC,
    ]);
    assert_eq!(found(&chords), []);
}

#[test]
fn a_cadential_six_four_decorates_the_dominant_after_it() {
    let chords = line(&[("C", Quality::Major, "G", 1.0, 4), DOMINANT]);
    assert_eq!(found(&chords), [(0, 1, How::CadentialSixFour)]);
}

#[test]
fn a_row_of_sixth_chords_joins_the_tonics_around_it() {
    let sixth = |root, quality, bass| (root, quality, bass, 1.0, 2);
    let row =
        [sixth("F", Quality::Major, "A"), sixth("E", Quality::Minor, "G"), sixth("D", Quality::Minor, "F")];
    let chords = line(&[TONIC, row[0], row[1], row[2], ("C", Quality::Major, "E", 2.0, 4)]);
    assert_eq!(found(&chords).iter().map(|found| found.0).collect::<Vec<_>>(), [1, 2, 3]);
}

#[test]
fn a_sixth_over_the_held_root_of_the_subdominant_is_a_chord_of_its_own_where_it_goes_to_the_dominant() {
    let (fourth, supertonic) = (("F", Quality::Major, "F", 2.0, 4), ("D", Quality::Minor, "F", 1.0, 3));
    assert_eq!(found(&line(&[fourth, supertonic, DOMINANT])), []);
}

#[test]
fn a_sixth_over_the_held_root_of_the_tonic_decorates_it_where_its_root_does_not_fall_a_fifth() {
    let chords = line(&[TONIC, ("A", Quality::Minor, "C", 1.0, 2), ("F", Quality::Major, "F", 2.0, 4)]);
    assert_eq!(found(&chords), [(1, 0, How::OverHeldBass)]);
}

#[test]
fn a_silence_ends_the_chord_beneath() {
    let mut chords = line(&[TONIC, ("F", Quality::Major, "C", 1.0, 2), TONIC]);
    chords[2].start += 1.0;
    assert_eq!(found(&chords), []);
}

#[test]
fn a_chord_is_known_to_decorate_only_once_the_chord_after_it_has_begun() {
    let chords = line(&[TONIC, ("F", Quality::Major, "C", 1.0, 2), TONIC]);
    assert_eq!(decorations(&chords)[0].known_by, 2);
}
