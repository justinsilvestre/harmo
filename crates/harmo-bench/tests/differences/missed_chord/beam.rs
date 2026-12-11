use harmo::engine::test_layers::i_v_i;
use harmo_bench::differences::missed_chord::beam::*;

/// Tells whether segments starting at the given slices of I–V–I, latest first, begin near `onset`.
fn is_near(starts: &[usize], onset: f64) -> bool {
    has_boundary_near(&mut starts.iter().copied(), &i_v_i(), onset)
}

#[test]
fn a_segment_starting_at_the_onset_is_a_boundary_there() {
    assert!(is_near(&[2, 1, 0], 1.0));
}

#[test]
fn a_segment_a_sixteenth_after_the_onset_is_a_boundary_there() {
    assert!(is_near(&[2, 1, 0], 0.75));
}

#[test]
fn a_segment_an_eighth_from_the_onset_is_not_a_boundary_there() {
    assert!(!is_near(&[2, 1, 0], 1.5));
}
