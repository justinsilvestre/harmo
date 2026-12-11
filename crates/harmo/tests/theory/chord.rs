use harmo::pitch::Tpc;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::*;

fn tpcs(names: &[&str]) -> Vec<Tpc> {
    names.iter().map(|n| tpc_from_name(n).unwrap()).collect()
}

#[test]
fn german_sixth_is_recognized_from_music21_rooting() {
    let root = tpc_from_name("F#").unwrap();
    assert_eq!(classify(root, &tpcs(&["A-", "C", "E-", "F#"])), Quality::GermanSixth);
}

#[test]
fn dominant_ninth_is_classified_as_dominant_seventh() {
    let root = tpc_from_name("G").unwrap();
    assert_eq!(classify(root, &tpcs(&["G", "B", "D", "F", "A"])), Quality::DominantSeventh);
}

#[test]
fn seventh_without_fifth_keeps_its_quality() {
    let root = tpc_from_name("G").unwrap();
    assert_eq!(classify(root, &tpcs(&["G", "B", "F"])), Quality::DominantSeventh);
}

#[test]
fn unrecognized_set_is_other() {
    let root = tpc_from_name("C").unwrap();
    assert_eq!(classify(root, &tpcs(&["C", "D", "F#"])), Quality::Other);
}

#[test]
fn first_inversion_is_detected_from_bass() {
    let chord = Chord::new(tpc_from_name("C").unwrap(), Quality::Major);
    assert_eq!(chord.inversion(tpc_from_name("E").unwrap()), 1);
}

#[test]
fn enharmonic_bass_still_gives_inversion() {
    let chord = Chord::new(tpc_from_name("D").unwrap(), Quality::FrenchSixth);
    assert_eq!(chord.inversion(tpc_from_name("G#").unwrap()), 2);
}
