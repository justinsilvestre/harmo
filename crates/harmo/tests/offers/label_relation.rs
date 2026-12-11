use harmo::offers::label_relation::*;
use harmo::theory::key::{Key, Mode};

#[test]
fn a_minor_mode_key_three_fifths_up_is_the_relative() {
    assert_eq!(keys_relation(Key::new(0, Mode::Major), Key::new(3, Mode::Minor)), "relative");
}

#[test]
fn the_relative_is_found_from_either_side() {
    assert_eq!(keys_relation(Key::new(3, Mode::Minor), Key::new(0, Mode::Major)), "relative");
}
