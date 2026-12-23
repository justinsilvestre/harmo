use harmo::engine::ruleset::Overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::pitch::{Tpc, tpc_from_name};
use harmo::rules::default_rules;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::producibility::*;

fn rules() -> RuleSet {
    RuleSet::new(default_rules(), &Overrides::new()).unwrap()
}

fn slice(names: &[&str]) -> Slice {
    let note = |(i, name): (usize, &&str)| SliceNote {
        voice: 1,
        tpc: tpc_from_name(name).unwrap(),
        midi: 60 + i as i32,
        attacked: true,
        onset_level: 0,
        part: 0,
        melody: false,
    };
    let notes = names.iter().enumerate().map(note).collect();
    Slice {
        start: 0.0,
        duration: 1.0,
        notes,
        measure: 0,
        metric_level: 0,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    }
}

fn label(target: Option<&str>, root: &str, quality: Quality) -> Label {
    label_with_mode(target, "major", root, quality)
}

fn label_with_mode(target: Option<&str>, mode: &str, root: &str, quality: Quality) -> Label {
    let key = Key::parse("C", "major").unwrap();
    let tonicized = target.map(|t| Key::parse(t, mode).unwrap());
    let root: Tpc = tpc_from_name(root).unwrap();
    Label::new(key, tonicized, Chord::new(root, quality), root)
}

#[test]
fn dominant_seventh_of_the_dominant_can_be_produced() {
    let gap =
        find_gap(&rules(), &label(Some("G"), "D", Quality::DominantSeventh), &[slice(&["D", "F#", "C"])]);
    assert_eq!(gap, None);
}

#[test]
fn dominant_of_a_minor_target_matches_the_major_target_reading() {
    let label = label_with_mode(Some("F"), "minor", "C", Quality::DominantSeventh);
    assert_eq!(find_gap(&rules(), &label, &[slice(&["C", "E", "Bb"])]), None);
}

#[test]
fn leading_tone_chord_of_a_minor_target_needs_that_target() {
    let label = label_with_mode(Some("F"), "minor", "E", Quality::DiminishedSeventh);
    let gap = find_gap(&rules(), &label, &[slice(&["E", "G", "Bb", "Db"])]);
    assert_eq!(gap, Some(Gap::AppliedTargetMissing));
}

#[test]
fn a_key_area_label_is_not_producible_as_written() {
    let gap = find_gap(&rules(), &label(Some("G"), "G", Quality::Major), &[slice(&["G", "B", "D"])]);
    assert_eq!(gap, Some(Gap::AppliedReadInKey));
}

#[test]
fn a_key_area_label_is_producible_as_the_chord_in_its_key() {
    let label = label(Some("G"), "G", Quality::Major);
    assert_eq!(find_equivalent_gap(&rules(), &label, &[slice(&["G", "B", "D"])]), None);
}

#[test]
fn mixture_written_as_applied_to_the_tonic_has_no_equivalent() {
    let label = label_with_mode(Some("C"), "minor", "A-", Quality::Major);
    let slices = [slice(&["A-", "C", "E-"])];
    assert_eq!(find_equivalent_gap(&rules(), &label, &slices), find_gap(&rules(), &label, &slices));
}

#[test]
fn a_leading_tone_chord_of_a_minor_target_is_producible_applied_to_the_major_target() {
    let label = label_with_mode(Some("F"), "minor", "E", Quality::DiminishedSeventh);
    assert_eq!(find_equivalent_gap(&rules(), &label, &[slice(&["E", "G", "Bb", "Db"])]), None);
}

#[test]
fn unknown_quality_cannot_be_produced() {
    assert_eq!(find_gap(&rules(), &label(None, "C", Quality::Other), &[]), Some(Gap::UnknownQuality));
}

#[test]
fn major_chord_on_raised_four_is_not_in_the_key() {
    let gap = find_gap(&rules(), &label(None, "F#", Quality::Major), &[slice(&["F#", "A#"])]);
    assert_eq!(gap, Some(Gap::ChordNotInKey));
}

#[test]
fn mediant_of_the_dominant_is_a_non_dominant_applied_function() {
    let gap = find_gap(&rules(), &label(Some("G"), "B", Quality::Minor), &[slice(&["B", "D", "F#"])]);
    assert_eq!(gap, Some(Gap::AppliedNonDominant));
}

#[test]
fn chord_missing_from_the_notes_is_not_proposed() {
    let gap = find_gap(&rules(), &label(None, "G", Quality::Major), &[slice(&["C", "E"])]);
    assert_eq!(gap, Some(Gap::NotProposed));
}
