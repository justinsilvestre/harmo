use harmo::pitch::tpc_from_name;
use harmo::rules::key::in_play::triad_mode_in;
use harmo::theory::key::{Key, Mode};

fn key(name: &str, mode: Mode) -> Key {
    Key::new(tpc_from_name(name).unwrap(), mode)
}

#[test]
fn a_major_key_builds_a_major_triad_on_its_fourth_degree() {
    let tonic = tpc_from_name("Eb").unwrap();
    assert_eq!(triad_mode_in(key("Bb", Mode::Major), tonic), Some(Mode::Major));
}

#[test]
fn a_minor_key_builds_a_minor_triad_on_its_fifth_degree_from_its_natural_scale() {
    let tonic = tpc_from_name("B").unwrap();
    assert_eq!(triad_mode_in(key("E", Mode::Minor), tonic), Some(Mode::Minor));
}

#[test]
fn a_key_builds_no_triad_off_its_scale() {
    let tonic = tpc_from_name("E").unwrap();
    assert_eq!(triad_mode_in(key("Bb", Mode::Major), tonic), None);
}
