use harmo::pitch::*;

#[test]
fn enharmonic_spellings_share_a_pitch_class() {
    assert_eq!(pitch_class(tpc_from_name("C#").unwrap()), pitch_class(tpc_from_name("Db").unwrap()));
}

#[test]
fn names_round_trip() {
    let names = ["C", "F#", "Bb", "Ebb", "G##", "Fb"];
    let round_tripped: Vec<String> = names.iter().map(|n| tpc_name(tpc_from_name(n).unwrap())).collect();
    assert_eq!(round_tripped, names);
}

#[test]
fn music21_flat_syntax_is_accepted() {
    assert_eq!(tpc_from_name("B-"), tpc_from_step('B', -1));
}

#[test]
fn letter_index_ignores_accidentals() {
    assert_eq!(letter_index(tpc_from_name("F#").unwrap()), 3);
}

#[test]
fn alteration_counts_flats_as_negative() {
    assert_eq!(alteration(tpc_from_name("Ebb").unwrap()), -2);
}
