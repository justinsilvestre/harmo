use harmo::engine::test_layers::slice_of;
use harmo::pitch::tpc_from_name;
use harmo::rules::key::in_play::raised_sixth_rises;
use harmo::score::slicing::Slice;
use harmo::theory::key::{Key, Mode};

fn e_minor() -> Key {
    Key::new(tpc_from_name("E").unwrap(), Mode::Minor)
}

/// One line, a note to each quarter note.
fn line(notes: &[(&str, i32)]) -> Vec<Slice> {
    notes.iter().enumerate().map(|(i, &note)| slice_of(i as f64, &[note])).collect()
}

#[test]
fn a_raised_sixth_passing_up_to_the_lowered_seventh_is_a_sign() {
    let slices = line(&[("B", 71), ("C#", 73), ("D", 74)]);
    assert!(raised_sixth_rises(e_minor(), &slices, 2));
}

#[test]
fn a_raised_sixth_that_is_a_lower_neighbour_of_the_lowered_seventh_is_no_sign() {
    let slices = line(&[("D", 74), ("C#", 73), ("D", 74)]);
    assert!(!raised_sixth_rises(e_minor(), &slices, 2));
}
