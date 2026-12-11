use harmo::theory::pitch_class_fit::*;

const C: u8 = 0;
const E: u8 = 4;
const G: u8 = 7;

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
fn a_full_triad_fits_by_its_duration() {
    assert_eq!(fit(major(C), &weights(&[(C, 1.0), (E, 1.0), (G, 1.0)])), 3.0);
}

#[test]
fn tones_outside_the_set_count_against_it() {
    assert_eq!(fit(major(C), &weights(&[(C, 1.0), (E, 1.0), (G, 1.0), (2, 1.0)])), 2.0);
}

#[test]
fn a_missing_tone_is_charged_its_share_of_the_total() {
    let fitted = fit(major(C), &weights(&[(C, 1.0), (E, 1.0)]));
    assert!((fitted - (2.0 - 0.3 * 2.0 / 3.0)).abs() < 1e-12);
}

#[test]
fn a_four_note_set_is_charged_a_tenth_of_the_total() {
    let seventh = transpose(&[0, 4, 7, 10], C);
    let fitted = fit(seventh, &weights(&[(C, 1.0), (E, 1.0), (G, 1.0), (10, 1.0)]));
    assert!((fitted - (4.0 - 0.4)).abs() < 1e-12);
}
