use harmo::pitch::Tpc;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::Chord;
use harmo::theory::chord::Quality;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::labelfit::rekey::*;

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

fn key(name: &str, mode: &str) -> Key {
    Key::parse(name, mode).unwrap()
}

fn label(key: Key, tonicized: Option<Key>, root: &str, quality: Quality) -> Label {
    Label::new(key, tonicized, Chord::new(tpc(root), quality), tpc(root))
}

#[test]
fn transposition_moves_every_root_alike() {
    let submediant = label(key("C", "minor"), None, "A-", Quality::Major);
    assert_eq!(root_motion(&submediant, key("G", "minor")), 1);
}

#[test]
fn submediant_of_minor_read_in_major_is_raised() {
    let submediant = label(key("A", "minor"), None, "F", Quality::Major);
    assert_eq!(root_motion(&submediant, key("A", "major")), tpc("F#") - tpc("F"));
}

#[test]
fn leading_tone_chord_of_major_read_in_minor_keeps_the_leading_tone() {
    let leading = label(key("C", "major"), None, "B", Quality::DiminishedSeventh);
    assert_eq!(root_motion(&leading, key("C", "minor")), 0);
}

#[test]
fn subtonic_of_minor_read_in_major_is_the_leading_tone() {
    let subtonic = label(key("C", "minor"), None, "B-", Quality::Major);
    assert_eq!(root_motion(&subtonic, key("C", "major")), tpc("B") - tpc("B-"));
}

#[test]
fn applied_chord_follows_the_degree_it_tonicizes() {
    let applied = label(key("C", "minor"), Some(key("E-", "major")), "B-", Quality::Major);
    assert_eq!(root_motion(&applied, key("C", "major")), tpc("E") - tpc("E-"));
}
