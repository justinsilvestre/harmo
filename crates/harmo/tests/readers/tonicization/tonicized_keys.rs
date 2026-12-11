use harmo::pitch::tpc_from_name;
use harmo::readers::tonicization::tonicized_keys::*;
use harmo::score::frames::LabelRuns;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::label::Label;

const I: (&str, Quality) = ("C", Quality::Major);
const V: (&str, Quality) = ("G", Quality::Major);
const D7: (&str, Quality) = ("D", Quality::DominantSeventh);
const A_MINOR: (&str, Quality) = ("A", Quality::Minor);

/// A label in a major key, tonicizing a major key if given.
fn in_key(key: &str, tonicized: Option<&str>, (root, quality): (&str, Quality), bass: &str) -> Label {
    let key_named = |name: &str| Key::parse(name, "major").unwrap();
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    Label::new(key_named(key), tonicized.map(key_named), chord, tpc_from_name(bass).unwrap())
}

fn in_c(chord: (&str, Quality), bass: &str) -> Label {
    in_key("C", None, chord, bass)
}

fn in_g(chord: (&str, Quality), bass: &str) -> Label {
    in_key("G", None, chord, bass)
}

fn v7_of_v(bass: &str) -> Label {
    in_key("C", Some("G"), D7, bass)
}

fn frames_of(spans: &[(Label, usize)]) -> Vec<Option<Label>> {
    spans.iter().flat_map(|&(label, frames)| std::iter::repeat_n(Some(label), frames)).collect()
}

/// C: I, then a brief area in G that closes V7–I, then whatever follows the cadence, then C: I.
fn brief_area_in_g(after_cadence: &[(Label, usize)]) -> Vec<Option<Label>> {
    let mut spans = vec![(in_c(I, "C"), 4), (in_g(D7, "D"), 4), (in_g(V, "G"), 4)];
    spans.extend_from_slice(after_cadence);
    spans.push((in_c(I, "C"), 4));
    frames_of(&spans)
}

#[test]
fn a_chord_applied_to_a_key_is_written_relative_to_it() {
    let labels = frames_of(&[(v7_of_v("D"), 4), (in_c(V, "G"), 4)]);
    let runs = LabelRuns::new(&labels);
    assert_eq!(tonicized_keys(&labels, &runs)[0], Some(Key::parse("G", "major").unwrap()));
}

#[test]
fn a_tonic_reached_from_a_root_position_applied_dominant_is_written_relative_to_its_key() {
    let labels = frames_of(&[(v7_of_v("D"), 4), (in_c(V, "G"), 4)]);
    let runs = LabelRuns::new(&labels);
    assert_eq!(tonicized_keys(&labels, &runs)[1], Some(Key::parse("G", "major").unwrap()));
}

#[test]
fn a_tonic_reached_from_an_inverted_applied_dominant_is_not_written_relative_to_its_key() {
    let labels = frames_of(&[(v7_of_v("F#"), 4), (in_c(V, "G"), 4)]);
    let runs = LabelRuns::new(&labels);
    assert_eq!(tonicized_keys(&labels, &runs)[1], None);
}

#[test]
fn a_tonic_read_in_another_key_than_the_applied_dominant_is_not_written_relative_to_it() {
    let labels = frames_of(&[(v7_of_v("D"), 4), (in_key("D", None, V, "G"), 4)]);
    let runs = LabelRuns::new(&labels);
    assert_eq!(tonicized_keys(&labels, &runs)[1], None);
}

#[test]
fn chords_of_a_key_after_its_applied_dominant_are_entered() {
    let i_of_v = in_key("C", Some("G"), V, "G");
    let ii_of_v = in_key("C", Some("G"), A_MINOR, "A");
    let labels = frames_of(&[(v7_of_v("D"), 4), (i_of_v, 4), (ii_of_v, 4)]);
    let runs = LabelRuns::new(&labels);
    assert_eq!(entered_areas(&labels, &runs), vec![false, true, true]);
}

#[test]
fn a_chord_of_a_key_before_its_applied_dominant_is_not_entered() {
    let ii_of_v = in_key("C", Some("G"), A_MINOR, "A");
    let labels = frames_of(&[(in_c(V, "G"), 4), (ii_of_v, 4), (v7_of_v("D"), 4)]);
    let runs = LabelRuns::new(&labels);
    assert_eq!(entered_areas(&labels, &runs), vec![false, false, false]);
}

#[test]
fn a_brief_unconfirmed_area_has_the_key_around_it() {
    let labels = brief_area_in_g(&[]);
    assert_eq!(brief_area_homes(&labels)[9], Some(Key::parse("C", "major").unwrap()));
}

#[test]
fn an_area_that_goes_on_after_its_cadence_is_confirmed() {
    let labels = brief_area_in_g(&[(in_g(I, "C"), 4)]);
    assert_eq!(brief_area_homes(&labels)[9], None);
}
