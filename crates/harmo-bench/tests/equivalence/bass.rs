use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::equivalence::bass::*;

fn tonic(bass: &str) -> Label {
    let chord = Chord::new(tpc_from_name("C").unwrap(), Quality::Major);
    Label::new(Key::parse("C", "major").unwrap(), None, chord, tpc_from_name(bass).unwrap())
}

/// A frame sounding the given MIDI pitches.
fn frame(pitches: &[u8]) -> [u8; 12] {
    let mut lowest = [SILENT; 12];
    for &midi in pitches {
        let pc = (midi % 12) as usize;
        lowest[pc] = lowest[pc].min(midi);
    }
    lowest
}

/// I struck over E3 on the beat, then C2 below it.
fn struck_e_then_low_c() -> Option<TwoBasses> {
    TwoBasses::new(&tonic("C"), &[frame(&[52, 67, 72]), frame(&[36, 52, 67])])
}

#[test]
fn reads_the_struck_and_the_lowest_bass() {
    assert_eq!(struck_e_then_low_c(), Some(TwoBasses { struck: 4, lowest: 0 }));
}

#[test]
fn has_no_two_basses_when_the_struck_bass_is_lowest() {
    assert_eq!(TwoBasses::new(&tonic("C"), &[frame(&[36, 52]), frame(&[40, 55])]), None);
}

#[test]
fn passes_over_nonchord_tones_below_the_chord() {
    let low_d = TwoBasses::new(&tonic("C"), &[frame(&[38, 52, 67]), frame(&[52, 60])]);
    assert_eq!(low_d, None);
}

#[test]
fn credits_the_lowest_bass_against_the_struck_one() {
    assert!(struck_e_then_low_c().unwrap().credits(&tonic("C"), &tonic("E")));
}

#[test]
fn credits_the_struck_bass_against_the_lowest_one() {
    assert!(struck_e_then_low_c().unwrap().credits(&tonic("E"), &tonic("C")));
}

#[test]
fn does_not_credit_a_tonic_six_four() {
    let struck_g_then_low_c = TwoBasses { struck: 7, lowest: 0 };
    assert!(!struck_g_then_low_c.credits(&tonic("C"), &tonic("G")));
}

#[test]
fn does_not_credit_a_bass_that_is_neither() {
    assert!(!struck_e_then_low_c().unwrap().credits(&tonic("G"), &tonic("C")));
}
