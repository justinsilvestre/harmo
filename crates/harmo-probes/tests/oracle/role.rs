use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Degree, Key};
use harmo_probes::oracle::role::*;

fn key(name: &str) -> Key {
    Key::parse(name, "major").unwrap()
}

fn role_in_c(root: &str, quality: Quality, fifth_in_bass: bool) -> Role {
    chord_role(key("C"), None, Chord::new(tpc_from_name(root).unwrap(), quality), fifth_in_bass).role
}

#[test]
fn submediant_is_tonic() {
    assert_eq!(role_in_c("A", Quality::Minor, false), Role::Tonic);
}

#[test]
fn supertonic_seventh_is_pre_dominant() {
    assert_eq!(role_in_c("D", Quality::MinorSeventh, false), Role::PreDominant);
}

#[test]
fn leading_tone_seventh_is_dominant() {
    assert_eq!(role_in_c("B", Quality::HalfDiminishedSeventh, false), Role::Dominant);
}

#[test]
fn tonic_six_four_is_dominant() {
    assert_eq!(role_in_c("C", Quality::Major, true), Role::Dominant);
}

#[test]
fn applied_dominant_of_dominant_is_pre_dominant() {
    let chord = Chord::new(tpc_from_name("D").unwrap(), Quality::DominantSeventh);
    assert_eq!(chord_role(key("C"), Some(key("G")), chord, false).role, Role::PreDominant);
}

#[test]
fn applied_dominant_of_subdominant_names_its_target() {
    let chord = Chord::new(tpc_from_name("C").unwrap(), Quality::DominantSeventh);
    let role = chord_role(key("C"), Some(key("F")), chord, false);
    assert_eq!(role.target, Some(Degree { number: 4, alteration: 0 }));
}
