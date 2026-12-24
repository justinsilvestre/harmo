use harmo::pitch::pitch_class;
use harmo::pitch::{Tpc, tpc_from_name};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::equivalence::FrameSounds;
use harmo_bench::practical::chord::*;

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

/// A label in C major.
fn label((root, quality): (&str, Quality), bass: &str) -> Label {
    Label::new(Key::parse("C", "major").unwrap(), None, Chord::new(tpc(root), quality), tpc(bass))
}

const I: (&str, Quality) = ("C", Quality::Major);
const II: (&str, Quality) = ("D", Quality::Minor);
const IV: (&str, Quality) = ("F", Quality::Major);
const V: (&str, Quality) = ("G", Quality::Major);
const V7: (&str, Quality) = ("G", Quality::DominantSeventh);
const VIIO: (&str, Quality) = ("B", Quality::Diminished);

/// Four frames over the given lowest note, each sounding the notes listed for it.
fn sounds(lowest: &str, frames: [&[&str]; 4]) -> FrameSounds {
    let mask = |names: &[&str]| names.iter().fold(0, |mask, name| mask | 1 << pitch_class(tpc(name)));
    FrameSounds {
        sounding: frames.iter().map(|names| mask(names)).collect(),
        lowest: vec![Some(pitch_class(tpc(lowest))); 4],
        lowest_midi: vec![[u8::MAX; 12]; 4],
        rising: vec![0; 4],
    }
}

/// Returns the verdict at the first of four frames that both labels span.
fn verdict(expert: &Label, reading: &Label, sounds: &FrameSounds) -> ChordVerdict {
    let place = ChordPlace { sounds, frame: 0, fit_at_frame: true, thin: false };
    chord_verdict(expert, reading, &place, [(0, 4), (0, 4)])
}

const TONIC: &[&str] = &["C", "E", "G"];
const DOMINANT: &[&str] = &["G", "B", "D"];
const DOMINANT_SEVENTH: &[&str] = &["G", "B", "D", "F"];

#[test]
fn the_experts_chord_is_the_same() {
    assert_eq!(verdict(&label(I, "C"), &label(I, "C"), &sounds("C", [TONIC; 4])), ChordVerdict::Same);
}

#[test]
fn another_inversion_is_defensible_over_the_lowest_note_sounding() {
    assert_eq!(verdict(&label(I, "E"), &label(I, "C"), &sounds("C", [TONIC; 4])), ChordVerdict::Bass);
}

#[test]
fn another_inversion_is_unexplained_when_its_bass_is_not_the_lowest_note() {
    assert_eq!(verdict(&label(I, "E"), &label(I, "C"), &sounds("E", [TONIC; 4])), ChordVerdict::Unexplained);
}

/// Returns the verdict at the second of four frames, where the expert's chord lasts the second and the third.
fn verdict_within(expert: &Label, reading: &Label, sounds: &FrameSounds) -> ChordVerdict {
    let place = ChordPlace { sounds, frame: 1, fit_at_frame: true, thin: false };
    chord_verdict(expert, reading, &place, [(0, 4), (1, 3)])
}

#[test]
fn an_added_seventh_is_defensible_when_it_sounds_while_both_name_the_chord() {
    let heard = sounds("G", [DOMINANT, DOMINANT, DOMINANT_SEVENTH, DOMINANT]);
    assert_eq!(verdict_within(&label(V, "G"), &label(V7, "G"), &heard), ChordVerdict::Seventh);
}

#[test]
fn an_added_seventh_that_sounds_only_after_the_experts_chord_is_unexplained() {
    let heard = sounds("G", [DOMINANT, DOMINANT, DOMINANT, DOMINANT_SEVENTH]);
    assert_eq!(verdict_within(&label(V, "G"), &label(V7, "G"), &heard), ChordVerdict::Unexplained);
}

#[test]
fn an_added_seventh_is_defensible_when_it_sounds_in_the_readings_run() {
    let heard = sounds("G", [DOMINANT, DOMINANT, DOMINANT_SEVENTH, DOMINANT_SEVENTH]);
    assert_eq!(verdict(&label(V, "G"), &label(V7, "G"), &heard), ChordVerdict::Seventh);
}

#[test]
fn an_added_seventh_is_unexplained_when_it_never_sounds() {
    assert_eq!(
        verdict(&label(V, "G"), &label(V7, "G"), &sounds("G", [DOMINANT; 4])),
        ChordVerdict::Unexplained
    );
}

#[test]
fn a_seventh_left_out_is_defensible_where_it_is_silent() {
    assert_eq!(verdict(&label(V7, "G"), &label(V, "G"), &sounds("G", [DOMINANT; 4])), ChordVerdict::Seventh);
}

#[test]
fn a_seventh_left_out_is_unexplained_where_it_sounds() {
    let heard = sounds("G", [DOMINANT_SEVENTH; 4]);
    assert_eq!(verdict(&label(V7, "G"), &label(V, "G"), &heard), ChordVerdict::Unexplained);
}

#[test]
fn the_leading_tone_chord_is_defensible_against_the_dominant_over_the_same_bass() {
    let heard = sounds("D", [&["D", "F", "B"]; 4]);
    assert_eq!(verdict(&label(V7, "D"), &label(VIIO, "D"), &heard), ChordVerdict::Dominant);
}

#[test]
fn another_chord_that_fits_as_well_where_the_notes_state_a_chord_has_no_source() {
    let heard = sounds("F", [&["F", "A", "D"]; 4]);
    assert_eq!(verdict(&label(IV, "F"), &label(II, "F"), &heard), ChordVerdict::Fit);
}

#[test]
fn another_chord_that_fits_a_single_line_as_well_has_no_source() {
    let heard = sounds("F", [&["F"], &["A"], &["D"], &["F"]]);
    let place = ChordPlace { sounds: &heard, frame: 0, fit_at_frame: false, thin: true };
    let verdict = chord_verdict(&label(IV, "F"), &label(II, "F"), &place, [(0, 4), (0, 4)]);
    assert_eq!(verdict, ChordVerdict::Unexplained);
}

const II65: (&str, Quality) = ("D", Quality::MinorSeventh);

#[test]
fn the_subdominant_with_its_added_sixth_sounding_answers_the_seventh_chord_on_the_supertonic() {
    let heard = sounds("F", [&["F", "A", "C", "D"]; 4]);
    assert_eq!(verdict(&label(II65, "F"), &label(IV, "F"), &heard), ChordVerdict::AddedSixth);
}

#[test]
fn the_subdominant_without_its_sixth_does_not_answer_the_seventh_chord_on_the_supertonic() {
    let heard = sounds("F", [&["F", "A", "C"]; 4]);
    assert_eq!(verdict(&label(II65, "F"), &label(IV, "F"), &heard), ChordVerdict::Unexplained);
}

#[test]
fn another_inversion_over_a_lone_note_is_unexplained_where_the_notes_state_a_chord() {
    let heard = sounds("C", [&["C"], TONIC, TONIC, TONIC]);
    assert_eq!(verdict(&label(I, "E"), &label(I, "C"), &heard), ChordVerdict::Unexplained);
}

#[test]
fn another_chord_is_unexplained_when_its_root_is_silent_at_the_moment() {
    let heard = sounds("F", [&["F", "A"]; 4]);
    assert_eq!(verdict(&label(IV, "F"), &label(II, "F"), &heard), ChordVerdict::Unexplained);
}

#[test]
fn another_chord_is_unexplained_when_the_notes_at_the_moment_fit_the_experts_better() {
    let heard = sounds("F", [&["F", "A", "C"], &["F", "A", "D"], &["F", "A", "D"], &["F", "A", "D"]]);
    assert_eq!(verdict(&label(IV, "F"), &label(II, "F"), &heard), ChordVerdict::Unexplained);
}

#[test]
fn another_chord_is_unexplained_when_the_notes_fit_the_experts_better() {
    let heard = sounds("F", [&["F", "A", "C"]; 4]);
    assert_eq!(verdict(&label(IV, "F"), &label(II, "F"), &heard), ChordVerdict::Unexplained);
}

#[test]
fn another_chord_is_unexplained_over_a_bass_that_neither_sounds_nor_is_the_experts() {
    let heard = sounds("F", [&["F", "A"]; 4]);
    assert_eq!(verdict(&label(IV, "F"), &label(II, "D"), &heard), ChordVerdict::Unexplained);
}

/// The dominant's root sounds under both labels, before the moment: the chord is the dominant.
#[test]
fn the_leading_tone_chord_is_unexplained_where_the_dominants_root_sounds() {
    let heard = sounds("B", [&["B", "D", "F"], &["G", "B", "D", "F"], &["B", "D", "F"], &["B", "D", "F"]]);
    assert_eq!(verdict(&label(V7, "B"), &label(VIIO, "B"), &heard), ChordVerdict::Unexplained);
}

const VIIO7: (&str, Quality) = ("B", Quality::DiminishedSeventh);

#[test]
fn the_leading_tone_seventh_is_defensible_only_where_its_seventh_sounds() {
    let stated = sounds("B", [&["B", "D", "F", "Ab"]; 4]);
    assert_eq!(verdict(&label(V7, "B"), &label(VIIO7, "B"), &stated), ChordVerdict::Dominant);
    let bare = sounds("B", [&["B", "D", "F"]; 4]);
    assert_eq!(verdict(&label(V7, "B"), &label(VIIO7, "B"), &bare), ChordVerdict::Unexplained);
}

#[test]
fn the_dominant_without_its_root_answers_the_leading_tone_triad_but_not_its_seventh_chord() {
    let heard = sounds("B", [&["B", "D", "F"]; 4]);
    assert_eq!(verdict(&label(VIIO, "B"), &label(V7, "B"), &heard), ChordVerdict::Dominant);
    let with_seventh = sounds("B", [&["B", "D", "F", "Ab"]; 4]);
    assert_eq!(verdict(&label(VIIO7, "B"), &label(V7, "B"), &with_seventh), ChordVerdict::Unexplained);
    let with_root =
        sounds("B", [&["B", "D", "F", "Ab"], DOMINANT_SEVENTH, DOMINANT_SEVENTH, DOMINANT_SEVENTH]);
    assert_eq!(verdict(&label(VIIO7, "B"), &label(V7, "B"), &with_root), ChordVerdict::Dominant);
}

#[test]
fn the_leading_tone_chord_over_another_bass_than_the_inverted_dominants_is_unexplained() {
    let heard = sounds("D", [&["B", "D", "F"]; 4]);
    assert_eq!(verdict(&label(V7, "B"), &label(VIIO, "D"), &heard), ChordVerdict::Unexplained);
}

#[test]
fn an_added_seventh_that_is_brief_and_gone_before_the_chord_ends_is_unexplained() {
    let brief = sounds("G", [DOMINANT, DOMINANT_SEVENTH, DOMINANT, DOMINANT]);
    assert_eq!(verdict(&label(V, "G"), &label(V7, "G"), &brief), ChordVerdict::Unexplained);
    let into_the_next = sounds("G", [DOMINANT, DOMINANT, DOMINANT, DOMINANT_SEVENTH]);
    assert_eq!(verdict(&label(V, "G"), &label(V7, "G"), &into_the_next), ChordVerdict::Seventh);
    let long = sounds("G", [DOMINANT, DOMINANT_SEVENTH, DOMINANT_SEVENTH, DOMINANT]);
    assert_eq!(verdict(&label(V, "G"), &label(V7, "G"), &long), ChordVerdict::Seventh);
}

#[test]
fn an_added_seventh_that_moves_up_by_step_is_unexplained_but_in_the_second_inversion() {
    let rising = || {
        let mut heard = sounds("G", [DOMINANT_SEVENTH; 4]);
        heard.rising = vec![1 << pitch_class(tpc("F")); 4];
        heard
    };
    assert_eq!(verdict(&label(V, "G"), &label(V7, "G"), &rising()), ChordVerdict::Unexplained);
    assert_eq!(verdict(&label(V, "D"), &label(V7, "D"), &rising()), ChordVerdict::Seventh);
}

#[test]
fn the_dominant_triad_without_its_root_does_not_answer_a_leading_tone_triad_that_sounds_whole() {
    let heard = sounds("D", [&["D", "F", "B"]; 4]);
    assert_eq!(verdict(&label(VIIO, "D"), &label(V, "D"), &heard), ChordVerdict::Unexplained);
}

#[test]
fn the_dominant_over_its_own_root_heard_as_the_bass_is_defensible_against_the_leading_tone_chord() {
    let heard = sounds("G", [DOMINANT_SEVENTH; 4]);
    assert_eq!(verdict(&label(VIIO, "B"), &label(V7, "G"), &heard), ChordVerdict::Dominant);
}

#[test]
fn the_dominant_is_unexplained_where_its_root_is_brief_beside_the_leading_tone_chords_seventh() {
    let ninth: &[&str] = &["B", "D", "F", "Ab"];
    let heard = sounds("B", [ninth, ninth, ninth, DOMINANT_SEVENTH]);
    assert_eq!(verdict(&label(VIIO7, "B"), &label(V7, "B"), &heard), ChordVerdict::Unexplained);
}
