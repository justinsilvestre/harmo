use harmo::score::thin_texture::*;

fn mask(pitch_classes: &[u8]) -> u16 {
    pitch_classes.iter().fold(0, |mask, pc| mask | 1 << pc)
}

/// Sixteen frames of each set of pitch classes in turn.
fn frames(sets: &[&[u8]]) -> Vec<u16> {
    sets.iter().flat_map(|set| std::iter::repeat_n(mask(set), 16)).collect()
}

#[test]
fn bare_octaves_are_thin() {
    assert!(thin_frames(&frames(&[&[7], &[7]]))[16]);
}

#[test]
fn two_voices_in_tenths_that_hold_no_triad_are_thin() {
    assert!(thin_frames(&frames(&[&[7, 10], &[5, 9]]))[16]);
}

#[test]
fn a_line_that_arpeggiates_a_triad_is_not_thin() {
    let arpeggio: Vec<u16> =
        [0u8, 4, 7, 4].iter().flat_map(|&pc| std::iter::repeat_n(mask(&[pc]), 4)).collect();
    assert!(!thin_frames(&arpeggio)[8]);
}

#[test]
fn three_pitch_classes_struck_together_are_not_thin() {
    assert!(!thin_frames(&frames(&[&[0, 2, 5]]))[8]);
}

#[test]
fn a_dominant_seventh_without_its_fifth_is_stated() {
    assert!(!thin_frames(&frames(&[&[7, 11], &[5, 11]]))[16]);
}

#[test]
fn silence_is_not_thin() {
    assert!(!thin_frames(&[0; 32])[16]);
}
