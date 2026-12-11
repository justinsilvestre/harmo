use harmo_bench::surface::fit::*;

const C: u8 = 0;
const E: u8 = 4;
const G: u8 = 7;
const A: u8 = 9;

fn weights(sounding: &[(u8, f64)]) -> PcWeights {
    let mut weights = [0.0; 12];
    for &(pc, duration) in sounding {
        weights[pc as usize] += duration;
    }
    weights
}

fn major(root: u8) -> PcSet {
    transpose(&[0, 4, 7], root)
}

#[test]
fn a_span_without_notes_is_silent() {
    assert_eq!(classify(C, major(C), &[0.0; 12]), SurfaceClass::Silent);
}

#[test]
fn a_spelled_triad_is_clear() {
    assert_eq!(classify(C, major(C), &weights(&[(C, 1.0), (E, 1.0), (G, 1.0)])), SurfaceClass::Clear);
}

#[test]
fn a_tie_with_another_root_is_hard() {
    // C and E alone fit C major and A minor equally: two tones sound in each, one is missing.
    let class = classify(C, major(C), &weights(&[(C, 1.0), (E, 1.0)]));
    assert_eq!(class, SurfaceClass::Hard(HardShape::Thin));
}

#[test]
fn thin_comes_before_foreign() {
    let class = classify(C, major(C), &weights(&[(C, 1.0), (E, 1.0), (2, 1.0), (5, 1.0)]));
    assert_eq!(class, SurfaceClass::Hard(HardShape::Thin));
}

#[test]
fn foreign_tones_over_a_quarter_make_a_full_chord_foreign() {
    let sounding = [(C, 1.0), (E, 1.0), (G, 1.0), (A, 2.0)];
    assert_eq!(classify(C, major(C), &weights(&sounding)), SurfaceClass::Hard(HardShape::Foreign));
}

#[test]
fn a_better_chord_a_third_away_is_third() {
    // A minor seventh fits better than C major, and A lies three semitones below C.
    let sounding = [(C, 1.0), (E, 1.0), (G, 1.0), (A, 0.9)];
    assert_eq!(classify(C, major(C), &weights(&sounding)), SurfaceClass::Hard(HardShape::Third));
}

#[test]
fn a_better_chord_a_fifth_away_is_other() {
    // G major fits better than the expert's C major seventh when G and B dominate and E is missing.
    let chord = transpose(&[0, 4, 7, 11], C);
    let sounding = [(C, 0.2), (G, 2.0), (11, 2.0), (2, 0.2)];
    assert_eq!(best_rival(C, &weights(&sounding)).0, G);
    assert_eq!(classify(C, chord, &weights(&sounding)), SurfaceClass::Hard(HardShape::Other));
}
