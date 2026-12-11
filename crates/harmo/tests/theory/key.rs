use harmo::pitch::tpc_from_name;
use harmo::theory::key::*;

fn key(name: &str, mode: &str) -> Key {
    Key::parse(name, mode).unwrap()
}

#[test]
fn leading_tone_in_minor_is_raised_seventh() {
    let degree = key("C", "minor").degree_of(tpc_from_name("B").unwrap());
    assert_eq!(degree.label(), "#7");
}

#[test]
fn neapolitan_root_is_flat_two() {
    let degree = key("E-", "major").degree_of(tpc_from_name("F-").unwrap());
    assert_eq!(degree.label(), "b2");
}

#[test]
fn degree_round_trips_to_spelling() {
    let k = key("F#", "minor");
    let tpc = tpc_from_name("E#").unwrap();
    assert_eq!(k.tpc_of(k.degree_of(tpc)), tpc);
}

#[test]
fn minor_key_names_are_lowercase() {
    assert_eq!(key("C#", "minor").name(), "c#");
}
