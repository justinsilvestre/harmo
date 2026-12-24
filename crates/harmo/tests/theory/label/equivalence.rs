use harmo::pitch::pitch_class;
use harmo::pitch::{Tpc, tpc_from_name};
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo::theory::label::equivalence::*;

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

fn key(name: &str) -> Key {
    let mode = if name.chars().next().unwrap().is_uppercase() { "major" } else { "minor" };
    Key::parse(&name.to_uppercase(), mode).unwrap()
}

/// A label in `key`, tonicizing `tonicized` if given, of the chord on `root` with `bass`.
fn label(key_name: &str, tonicized: Option<&str>, chord: (&str, Quality), bass: &str) -> Label {
    let chord = Chord::new(tpc(chord.0), chord.1);
    Label::new(key(key_name), tonicized.map(key), chord, tpc(bass))
}

fn pitch_classes(names: &[&str]) -> u16 {
    names.iter().fold(0, |mask, name| mask | 1 << pitch_class(tpc(name)))
}

const V: (&str, Quality) = ("G", Quality::Major);
const V7: (&str, Quality) = ("G", Quality::DominantSeventh);
const VIIO: (&str, Quality) = ("B", Quality::Diminished);
const V_OF_IV: (&str, Quality) = ("C", Quality::Major);

#[test]
fn a_triad_and_its_seventh_on_the_same_bass_pair() {
    assert!(is_triad_and_its_seventh(&label("C", None, V, "G"), &label("C", None, V7, "G")));
}

#[test]
fn a_seventh_in_the_bass_does_not_pair_with_the_triad() {
    assert!(!is_triad_and_its_seventh(&label("C", None, V, "G"), &label("C", None, V7, "F")));
}

#[test]
fn a_major_triad_does_not_pair_with_a_minor_seventh_chord() {
    let minor_seventh = ("G", Quality::MinorSeventh);
    assert!(!is_triad_and_its_seventh(&label("C", None, V, "G"), &label("C", None, minor_seventh, "G")));
}

#[test]
fn a_triad_and_its_seventh_in_different_keys_do_not_pair() {
    assert!(!is_triad_and_its_seventh(&label("C", None, V, "G"), &label("G", None, V7, "G")));
}

#[test]
fn an_applied_dominant_matches_the_dominant_of_its_target_key() {
    let d = ("D", Quality::Major);
    assert!(is_applied_in_other_key(&label("C", Some("G"), d, "D"), &label("G", None, d, "D")));
}

#[test]
fn an_applied_leading_tone_chord_matches_its_minor_target_key() {
    let viio7 = ("C#", Quality::DiminishedSeventh);
    assert!(is_applied_in_other_key(&label("C", Some("d"), viio7, "C#"), &label("d", None, viio7, "C#")));
}

#[test]
fn an_applied_chord_does_not_match_the_target_key_of_the_other_mode() {
    let d = ("D", Quality::Major);
    assert!(!is_applied_in_other_key(&label("C", Some("G"), d, "D"), &label("g", None, d, "D")));
}

#[test]
fn a_key_area_label_matches_the_tonic_of_its_key() {
    let i64_of_v = ("G", Quality::Major);
    assert!(is_applied_in_other_key(&label("C", Some("G"), i64_of_v, "D"), &label("G", None, i64_of_v, "D")));
}

#[test]
fn the_same_applied_chord_from_two_keys_does_not_match() {
    let d = ("D", Quality::Major);
    assert!(!is_applied_in_other_key(&label("C", Some("G"), d, "D"), &label("D", Some("G"), d, "D")));
}

#[test]
fn mixture_written_as_applied_to_the_tonic_does_not_match_the_parallel_key() {
    let vi = ("E-", Quality::Major);
    assert!(!is_applied_in_other_key(&label("G", Some("g"), vi, "E-"), &label("g", None, vi, "E-")));
}

#[test]
fn two_plain_labels_in_different_keys_do_not_match() {
    assert!(!is_applied_in_other_key(&label("C", None, V, "G"), &label("G", None, V, "G")));
}

#[test]
fn an_applied_chord_needs_the_same_inversion() {
    let d = ("D", Quality::Major);
    assert!(!is_applied_in_other_key(&label("C", Some("G"), d, "F#"), &label("G", None, d, "D")));
}

#[test]
fn the_tonic_of_a_tonicized_area_matches_the_same_chord_in_the_key() {
    let a_minor = ("A", Quality::Minor);
    assert!(is_tonicized_chord_in_its_key(
        &label("G", Some("a"), a_minor, "A"),
        &label("G", None, a_minor, "A")
    ));
}

#[test]
fn the_tonic_of_a_tonicized_key_written_first_matches_the_same_chord_in_the_key() {
    assert!(is_tonicized_chord_in_its_key(&label("C", None, V, "B"), &label("C", Some("G"), V, "B")));
}

#[test]
fn the_subdominant_of_a_tonicized_key_does_not_match_the_main_tonic() {
    let c_major = ("C", Quality::Major);
    assert!(!is_tonicized_chord_in_its_key(
        &label("C", Some("G"), c_major, "C"),
        &label("C", None, c_major, "C")
    ));
}

#[test]
fn the_supertonic_of_a_tonicized_key_does_not_match_the_submediant() {
    let a_minor = ("A", Quality::Minor);
    assert!(!is_tonicized_chord_in_its_key(
        &label("C", None, a_minor, "C"),
        &label("C", Some("G"), a_minor, "C")
    ));
}

#[test]
fn a_deceptive_resolution_in_a_tonicized_key_does_not_match_the_plain_chord() {
    let e_minor = ("E", Quality::Minor);
    assert!(!is_tonicized_chord_in_its_key(
        &label("C", Some("G"), e_minor, "E"),
        &label("C", None, e_minor, "E")
    ));
}

#[test]
fn an_applied_dominant_does_not_match_a_diatonic_chord_on_its_root() {
    assert!(!is_tonicized_chord_in_its_key(
        &label("C", Some("F"), V_OF_IV, "C"),
        &label("C", None, V_OF_IV, "C")
    ));
}

#[test]
fn a_tonicized_area_chord_in_another_key_does_not_match() {
    let a_minor = ("A", Quality::Minor);
    assert!(!is_tonicized_chord_in_its_key(
        &label("G", Some("a"), a_minor, "A"),
        &label("C", None, a_minor, "A")
    ));
}

#[test]
fn a_tonicized_area_chord_needs_the_same_inversion() {
    let a_minor = ("A", Quality::Minor);
    assert!(!is_tonicized_chord_in_its_key(
        &label("G", Some("a"), a_minor, "C"),
        &label("G", None, a_minor, "A")
    ));
}

#[test]
fn a_six_four_of_a_tonicized_area_does_not_match_the_plain_six_four() {
    assert!(!is_tonicized_chord_in_its_key(&label("C", Some("G"), V, "D"), &label("C", None, V, "D")));
}

#[test]
fn mixture_written_as_applied_to_the_tonic_does_not_match_the_plain_chord() {
    let vi = ("E-", Quality::Major);
    assert!(!is_tonicized_chord_in_its_key(&label("G", Some("g"), vi, "E-"), &label("G", None, vi, "E-")));
}

#[test]
fn a_leading_tone_seventh_matches_the_same_chord_applied_to_the_other_mode() {
    let viio7 = ("F#", Quality::DiminishedSeventh);
    assert!(is_leading_tone_chord_of_either_mode(
        &label("C", Some("G"), viio7, "F#"),
        &label("C", Some("g"), viio7, "F#")
    ));
}

#[test]
fn a_leading_tone_triad_matches_the_same_chord_applied_to_the_other_mode() {
    let viio = ("C#", Quality::Diminished);
    assert!(is_leading_tone_chord_of_either_mode(
        &label("C", Some("d"), viio, "E"),
        &label("C", Some("D"), viio, "E")
    ));
}

#[test]
fn a_half_diminished_seventh_does_not_match_the_same_chord_applied_to_the_minor_mode() {
    let half_diminished = ("F#", Quality::HalfDiminishedSeventh);
    assert!(!is_leading_tone_chord_of_either_mode(
        &label("C", Some("G"), half_diminished, "F#"),
        &label("C", Some("g"), half_diminished, "F#")
    ));
}

#[test]
fn a_leading_tone_chord_needs_the_same_inversion_in_both_modes() {
    let viio7 = ("F#", Quality::DiminishedSeventh);
    assert!(!is_leading_tone_chord_of_either_mode(
        &label("C", Some("G"), viio7, "F#"),
        &label("C", Some("g"), viio7, "A")
    ));
}

#[test]
fn a_dominant_applied_to_either_mode_is_not_a_leading_tone_chord() {
    let d7 = ("D", Quality::DominantSeventh);
    assert!(!is_leading_tone_chord_of_either_mode(
        &label("C", Some("G"), d7, "D"),
        &label("C", Some("g"), d7, "D")
    ));
}

#[test]
fn a_leading_tone_chord_of_either_mode_needs_the_same_key() {
    let viio7 = ("F#", Quality::DiminishedSeventh);
    assert!(!is_leading_tone_chord_of_either_mode(
        &label("C", Some("G"), viio7, "F#"),
        &label("D", Some("g"), viio7, "F#")
    ));
}

#[test]
fn a_rootless_dominant_seventh_matches_the_leading_tone_triad() {
    let sounding = pitch_classes(&["D", "F", "B"]);
    assert!(is_rootless_dominant(&label("C", None, V7, "D"), &label("C", None, VIIO, "D"), sounding));
}

#[test]
fn a_sounding_dominant_root_rules_out_the_rootless_reading() {
    let sounding = pitch_classes(&["D", "F", "B", "G"]);
    assert!(!is_rootless_dominant(&label("C", None, V7, "D"), &label("C", None, VIIO, "D"), sounding));
}

#[test]
fn a_rootless_dominant_needs_the_same_bass() {
    let sounding = pitch_classes(&["D", "F", "B"]);
    assert!(!is_rootless_dominant(&label("C", None, V7, "B"), &label("C", None, VIIO, "D"), sounding));
}

#[test]
fn a_root_position_dominant_with_its_root_silent_does_not_match_the_leading_tone_triad() {
    let sounding = pitch_classes(&["D", "F", "B"]);
    assert!(!is_rootless_dominant(&label("C", None, V7, "G"), &label("C", None, VIIO, "D"), sounding));
}

#[test]
fn a_dominant_seventh_does_not_match_a_diminished_seventh() {
    let (v7, viio7) = (V7, ("B", Quality::DiminishedSeventh));
    let sounding = pitch_classes(&["B", "D", "F", "A-"]);
    assert!(!is_rootless_dominant(&label("c", None, v7, "B"), &label("c", None, viio7, "B"), sounding));
}

#[test]
fn a_rootless_dominant_matches_the_leading_tone_triad_in_minor() {
    let sounding = pitch_classes(&["B", "D", "F"]);
    assert!(is_rootless_dominant(&label("c", None, V7, "B"), &label("c", None, VIIO, "B"), sounding));
}

#[test]
fn a_rootless_dominant_needs_the_same_tonicization() {
    let sounding = pitch_classes(&["D", "F", "B"]);
    assert!(!is_rootless_dominant(&label("C", None, V7, "D"), &label("F", Some("C"), VIIO, "D"), sounding));
}

#[test]
fn a_dominant_seventh_and_the_leading_tone_seventh_are_one_dominant() {
    let viio7 = ("B", Quality::DiminishedSeventh);
    assert!(is_dominant_and_leading_tone_chord(&label("c", None, V7, "G"), &label("c", None, viio7, "D")));
}

#[test]
fn a_dominant_triad_and_the_leading_tone_triad_are_one_dominant() {
    assert!(is_dominant_and_leading_tone_chord(&label("C", None, VIIO, "D"), &label("C", None, V, "B")));
}

#[test]
fn a_half_diminished_leading_tone_seventh_is_one_dominant_with_v() {
    let viio7 = ("B", Quality::HalfDiminishedSeventh);
    assert!(is_dominant_and_leading_tone_chord(&label("C", None, V, "G"), &label("C", None, viio7, "B")));
}

#[test]
fn applied_dominant_and_leading_tone_chords_of_one_target_are_one_dominant() {
    let (v_of_v, viio7_of_v) = (("D", Quality::Major), ("F#", Quality::DiminishedSeventh));
    assert!(is_dominant_and_leading_tone_chord(
        &label("C", Some("G"), v_of_v, "D"),
        &label("C", Some("G"), viio7_of_v, "F#")
    ));
}

#[test]
fn chords_applied_to_different_targets_are_not_one_dominant() {
    let viio_of_v = ("F#", Quality::Diminished);
    assert!(!is_dominant_and_leading_tone_chord(
        &label("C", None, V, "G"),
        &label("C", Some("G"), viio_of_v, "F#")
    ));
}

#[test]
fn a_dominant_and_a_leading_tone_chord_in_different_keys_are_not_one_dominant() {
    assert!(!is_dominant_and_leading_tone_chord(&label("C", None, V, "G"), &label("c", None, VIIO, "B")));
}

#[test]
fn a_minor_triad_on_the_fifth_degree_is_not_a_dominant() {
    let v = ("G", Quality::Minor);
    assert!(!is_dominant_and_leading_tone_chord(&label("c", None, v, "G"), &label("c", None, VIIO, "B")));
}

#[test]
fn the_subtonic_triad_is_not_a_leading_tone_chord() {
    let vii = ("B-", Quality::Major);
    assert!(!is_dominant_and_leading_tone_chord(&label("c", None, V, "G"), &label("c", None, vii, "B-")));
}

#[test]
fn labels_that_differ_only_in_inversion_are_the_same_but_inversion() {
    assert!(is_same_but_inversion(&label("C", None, V, "G"), &label("C", None, V, "B")));
}

#[test]
fn labels_on_different_roots_are_not_the_same_but_inversion() {
    assert!(!is_same_but_inversion(&label("C", None, V, "G"), &label("C", None, VIIO, "B")));
}
