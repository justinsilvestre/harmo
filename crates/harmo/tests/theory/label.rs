mod equivalence;
mod matching;

use harmo::pitch::Tpc;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::*;

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

#[test]
fn applied_dominant_has_secondary_degree() {
    let c = Key::parse("C", "major").unwrap();
    let g = Key::parse("G", "major").unwrap();
    let label = Label::new(c, Some(g), Chord::new(tpc("D"), Quality::DominantSeventh), tpc("F#"));
    assert_eq!(label.figure(), "V65/V");
}

#[test]
fn minor_leading_tone_chord_is_raised_seven() {
    let c = Key::parse("C", "minor").unwrap();
    let label = Label::new(c, None, Chord::new(tpc("B"), Quality::DiminishedSeventh), tpc("B"));
    assert_eq!(label.figure(), "viio7");
}

#[test]
fn applied_chord_to_minor_target_uses_lower_case() {
    let c = Key::parse("C", "major").unwrap();
    let d = Key::parse("D", "minor").unwrap();
    let label = Label::new(c, Some(d), Chord::new(tpc("A"), Quality::Major), tpc("A"));
    assert_eq!(label.figure(), "V/ii");
}

#[test]
fn applied_chord_to_major_target_in_minor_uses_upper_case() {
    let f_sharp = Key::parse("F#", "minor").unwrap();
    let b = Key::parse("B", "major").unwrap();
    let label = Label::new(f_sharp, Some(b), Chord::new(tpc("A#"), Quality::DiminishedSeventh), tpc("E"));
    assert_eq!(label.figure(), "viio43/IV");
}
