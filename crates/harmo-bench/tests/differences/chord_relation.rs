use harmo::pitch::tpc_from_name;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::differences::chord_relation::*;

fn label(root: &str, quality: Quality, bass: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    Label::new(Key::parse("C", "major").unwrap(), None, chord, tpc_from_name(bass).unwrap())
}

fn triad(root: &str) -> Label {
    label(root, Quality::Major, root)
}

#[test]
fn g_and_b_are_a_third_apart() {
    assert_eq!(root_interval(&triad("G"), &triad("B")), RootInterval::Third);
}

#[test]
fn c_and_f_are_a_fifth_apart() {
    assert_eq!(root_interval(&triad("C"), &triad("F")), RootInterval::Fifth);
}

#[test]
fn b_and_c_are_a_step_apart() {
    assert_eq!(root_interval(&triad("B"), &triad("C")), RootInterval::Step);
}

#[test]
fn c_and_f_sharp_are_another_interval() {
    assert_eq!(root_interval(&triad("C"), &triad("F#")), RootInterval::Other);
}

#[test]
fn dominant_seventh_for_major_triad_is_an_extra_seventh() {
    assert_eq!(quality_change(Quality::Major, Quality::DominantSeventh), QualityChange::ExtraSeventh);
}

#[test]
fn diminished_triad_for_half_diminished_seventh_is_a_missing_seventh() {
    let change = quality_change(Quality::HalfDiminishedSeventh, Quality::Diminished);
    assert_eq!(change, QualityChange::MissingSeventh);
}

#[test]
fn minor_seventh_for_major_triad_is_another_change() {
    assert_eq!(quality_change(Quality::Major, Quality::MinorSeventh), QualityChange::Other);
}

#[test]
fn root_position_figure_drops_the_inversion() {
    assert_eq!(root_position_figure(&label("G", Quality::DominantSeventh, "B")), "V7");
}
