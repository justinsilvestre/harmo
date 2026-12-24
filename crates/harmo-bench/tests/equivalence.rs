mod bass;
mod pivot;
mod tonicization;

use detail::JudgedReading;
use harmo::pitch::pitch_class;
use harmo::pitch::{Tpc, tpc_from_name};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::equivalence::bass::SILENT;
use harmo_bench::equivalence::*;

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

fn in_key(key: &str, tonicized: Option<&str>, (root, quality): (&str, Quality), bass: &str) -> Label {
    let key_named = |name: &str| Key::parse(name, "major").unwrap();
    Label::new(key_named(key), tonicized.map(key_named), Chord::new(tpc(root), quality), tpc(bass))
}

/// A label in C major.
fn label(chord: (&str, Quality), bass: &str) -> Label {
    in_key("C", None, chord, bass)
}

const I: (&str, Quality) = ("C", Quality::Major);
const IV: (&str, Quality) = ("F", Quality::Major);
const V: (&str, Quality) = ("G", Quality::Major);
const V7: (&str, Quality) = ("G", Quality::DominantSeventh);
const VIIO: (&str, Quality) = ("B", Quality::Diminished);

/// An expert analysis with the given labels, each lasting the given number of frames,
/// over a texture whose lowest note is `lowest` and which sounds `sounding` throughout.
struct Fixture {
    labels: Vec<Option<Label>>,
    sounds: FrameSounds,
    /// Whether the inversion equivalence asks that the bass named be the lowest note at the moment.
    inversion_heard: bool,
}

impl Fixture {
    fn new(spans: &[(Label, usize)], lowest: &str, sounding: &[&str]) -> Fixture {
        let labels = frames_of(spans);
        let mask = sounding.iter().fold(0, |mask, name| mask | 1 << pitch_class(tpc(name)));
        let lowest = pitch_class(tpc(lowest));
        let sounds = FrameSounds {
            sounding: vec![mask; labels.len()],
            lowest: vec![Some(lowest); labels.len()],
            lowest_midi: vec![octaves(mask, lowest); labels.len()],
            rising: vec![0; labels.len()],
        };
        Fixture { labels, sounds, inversion_heard: false }
    }

    /// Judges the labels as the practical verdicts do: an inversion's bass must be the lowest note.
    fn asking_the_inversion_heard(self) -> Fixture {
        Fixture { inversion_heard: true, ..self }
    }

    /// Makes the given note, a MIDI pitch, the lowest of its pitch class at the given frames.
    fn pitch_at(mut self, frames: std::ops::Range<usize>, midi: u8) -> Fixture {
        for frame in &mut self.sounds.lowest_midi[frames] {
            frame[(midi % 12) as usize] = midi;
        }
        self
    }

    /// Makes the given pitch class the lowest sounding at the given frames.
    fn lowest_at(mut self, frames: std::ops::Range<usize>, lowest: &str) -> Fixture {
        self.sounds.lowest[frames].fill(Some(pitch_class(tpc(lowest))));
        self
    }

    /// Makes the given pitch classes sound alone at the given frames.
    fn sounding_at(mut self, frames: std::ops::Range<usize>, sounding: &[&str]) -> Fixture {
        let mask = sounding.iter().fold(0, |mask, name| mask | 1 << pitch_class(tpc(name)));
        self.sounds.sounding[frames].fill(mask);
        self
    }

    /// Returns how the label matches at the frame, with a timing reach of `reach` frames.
    fn credit(&self, label: Label, frame: usize, reach: usize) -> Option<Credit> {
        let equivalents = ExpertEquivalents::new(&self.labels, &self.sounds);
        self.view(&equivalents, reach).credit(&label, frame)
    }

    /// Returns how a reading made of the given labels, each lasting the given number of frames,
    /// matches at the frame, with no timing reach.
    fn credit_in(&self, spans: &[(Label, usize)], frame: usize) -> Option<Credit> {
        let equivalents = ExpertEquivalents::new(&self.labels, &self.sounds);
        let labels = frames_of(spans);
        self.view(&equivalents, 0).credit_in(&JudgedReading::new(&labels), frame)
    }

    fn view<'a>(&'a self, equivalents: &'a ExpertEquivalents, reach: usize) -> ExpertView<'a> {
        let judging = Judging {
            reach,
            detail_frames: DETAIL_FRAMES,
            pivot_frames: 0,
            equivalences: Equivalences::ALL,
            inversion_heard: self.inversion_heard,
        };
        ExpertView { labels: &self.labels, equivalents, sounds: &self.sounds, judging }
    }
}

/// The level-of-detail limit in the tests: a quarter note.
const DETAIL_FRAMES: usize = 8;

fn frames_of(spans: &[(Label, usize)]) -> Vec<Option<Label>> {
    spans.iter().flat_map(|&(label, frames)| std::iter::repeat_n(Some(label), frames)).collect()
}

/// Places the lowest pitch class in the octave below middle C and the others above it.
fn octaves(mask: u16, lowest: u8) -> [u8; 12] {
    let place = |pc: u8| match pc {
        _ if pc == lowest => 48 + pc,
        _ if mask & 1 << pc != 0 => 60 + pc,
        _ => SILENT,
    };
    std::array::from_fn(|pc| place(pc as u8))
}

fn dominant_then_seventh() -> Fixture {
    Fixture::new(&[(label(V, "G"), 4), (label(V7, "G"), 4)], "G", &["G", "B", "D", "F"])
}

#[test]
fn an_exact_match_is_credited_as_exact() {
    assert_eq!(dominant_then_seventh().credit(label(V, "G"), 1, 0), Some(Credit::Exact));
}

#[test]
fn the_seventh_chord_counts_over_the_triad_before_it() {
    assert_eq!(dominant_then_seventh().credit(label(V7, "G"), 1, 0), Some(Credit::Seventh));
}

#[test]
fn the_triad_counts_over_the_seventh_chord_after_it() {
    assert_eq!(dominant_then_seventh().credit(label(V, "G"), 6, 0), Some(Credit::Seventh));
}

#[test]
fn only_the_experts_own_labels_count_over_the_pair() {
    assert_eq!(dominant_then_seventh().credit(label(V7, "B"), 1, 0), None);
}

#[test]
fn a_seventh_chord_does_not_count_over_a_triad_on_another_root() {
    let fixture = Fixture::new(&[(label(V, "G"), 4), (label(I, "C"), 4)], "G", &["G", "B", "D"]);
    assert_eq!(fixture.credit(label(V7, "G"), 1, 0), None);
}

fn tonic_then_dominant() -> Fixture {
    Fixture::new(&[(label(I, "C"), 4), (label(V, "G"), 4)], "C", &["C", "E", "G"])
}

#[test]
fn a_label_within_the_reach_of_the_experts_counts_as_timing() {
    assert_eq!(tonic_then_dominant().credit(label(V, "G"), 3, 2), Some(Credit::Timing));
}

#[test]
fn a_label_beyond_the_reach_does_not_count() {
    assert_eq!(tonic_then_dominant().credit(label(V, "G"), 1, 2), None);
}

#[test]
fn the_timing_tolerance_applies_the_other_equivalences_nearby() {
    let applied = in_key("C", Some("G"), ("D", Quality::Major), "D");
    let fixture = Fixture::new(&[(label(I, "C"), 4), (applied, 4)], "D", &["D", "F#", "A"]);
    assert_eq!(fixture.credit(in_key("G", None, ("D", Quality::Major), "D"), 3, 2), Some(Credit::Timing));
}

#[test]
fn an_applied_chord_that_the_music_follows_into_its_key_counts_against_the_same_chord_in_that_key() {
    let applied = in_key("C", Some("G"), ("D", Quality::Major), "D");
    let tonicized = in_key("C", Some("G"), ("G", Quality::Major), "D");
    let fixture = Fixture::new(&[(applied, 4), (tonicized, 4)], "D", &["D", "F#", "A"]);
    let in_g = in_key("G", None, ("D", Quality::Major), "D");
    assert_eq!(fixture.credit(in_g, 1, 0), Some(Credit::Tonicization));
}

#[test]
fn an_applied_chord_followed_by_a_chord_outside_its_key_does_not_count_against_the_same_chord_in_its_key() {
    let applied = in_key("C", Some("G"), ("D", Quality::Major), "D");
    let fixture = Fixture::new(&[(applied, 4), (label(V7, "G"), 4)], "D", &["D", "F#", "A"]);
    assert_eq!(fixture.credit(in_key("G", None, ("D", Quality::Major), "D"), 1, 0), None);
}

#[test]
fn a_chord_applied_to_the_experts_new_key_counts_against_its_chord_there() {
    let in_g = in_key("G", None, ("D", Quality::Major), "D");
    let fixture = Fixture::new(&[(in_g, 4)], "D", &["D", "F#", "A"]);
    let applied = in_key("C", Some("G"), ("D", Quality::Major), "D");
    assert_eq!(fixture.credit(applied, 1, 0), Some(Credit::Tonicization));
}

#[test]
fn a_leading_tone_chord_applied_to_the_other_mode_counts_as_applied() {
    let viio7 = Chord::new(tpc("F#"), Quality::DiminishedSeventh);
    let applied_to = |mode: &str| {
        let key = Key::parse("C", "major").unwrap();
        Label::new(key, Key::parse("G", mode), viio7, tpc("F#"))
    };
    let fixture = Fixture::new(&[(applied_to("minor"), 4)], "F#", &["F#", "A", "C", "E-"]);
    assert_eq!(fixture.credit(applied_to("major"), 1, 0), Some(Credit::Applied));
}

#[test]
fn a_rootless_dominant_seventh_counts_against_the_leading_tone_chord() {
    let fixture = Fixture::new(&[(label(VIIO, "D"), 4)], "D", &["D", "F", "B"]);
    assert_eq!(fixture.credit(label(V7, "D"), 1, 0), Some(Credit::Rootless));
}

#[test]
fn a_dominant_seventh_with_its_root_sounding_does_not_count_as_rootless() {
    let fixture = Fixture::new(&[(label(VIIO, "D"), 4)], "D", &["D", "F", "B", "G"]);
    assert_eq!(fixture.credit(label(V7, "D"), 1, 0), None);
}

/// I, then V7 and I over a held C, which V7 leaves out.
fn tonic_pedal() -> Fixture {
    let spans = [(label(I, "C"), 4), (label(V7, "D"), 4), (label(I, "C"), 4)];
    Fixture::new(&spans, "C", &["C", "D", "F", "G", "B"])
}

#[test]
fn the_pedal_chord_counts_over_the_chords_above_the_pedal() {
    assert_eq!(tonic_pedal().credit(label(I, "C"), 5, 0), Some(Credit::PedalChord));
}

#[test]
fn a_chord_above_the_pedal_counts_in_any_inversion() {
    assert_eq!(tonic_pedal().credit(label(V7, "G"), 5, 0), Some(Credit::Pedal));
}

#[test]
fn a_chord_whose_bass_is_the_pedal_note_needs_its_own_inversion() {
    let spans = [(label(I, "E"), 4), (label(V7, "D"), 4), (label(I, "E"), 4)];
    let fixture = Fixture::new(&spans, "E", &["E", "D", "F", "G", "B"]);
    assert_eq!(fixture.credit(label(I, "C"), 1, 0), None);
}

#[test]
fn a_held_bass_that_every_chord_contains_is_not_a_pedal() {
    let spans = [(label(I, "C"), 4), (label(IV, "C"), 4)];
    let fixture = Fixture::new(&spans, "C", &["C", "F", "A"]);
    assert_eq!(fixture.credit(label(I, "C"), 5, 0), None);
}

#[test]
fn a_held_bass_under_a_single_label_is_not_a_pedal() {
    let fixture = Fixture::new(&[(label(V7, "D"), 8)], "C", &["C", "D", "F", "G", "B"]);
    assert_eq!(fixture.credit(label(V7, "G"), 1, 0), None);
}

/// I6, then I over the same chord as the bass moves down to the root.
fn tonic_relabelled() -> Fixture {
    Fixture::new(&[(label(I, "E"), 4), (label(I, "C"), 4)], "C", &["C", "E", "G"])
}

#[test]
fn the_other_inversion_counts_over_a_relabelled_chord() {
    assert_eq!(tonic_relabelled().credit(label(I, "C"), 1, 0), Some(Credit::Inversion));
}

#[test]
fn the_other_inversion_counts_where_its_bass_is_the_lowest_note_when_that_is_asked() {
    let fixture = tonic_relabelled().lowest_at(4..8, "E").asking_the_inversion_heard();
    assert_eq!(fixture.credit(label(I, "E"), 5, 0), Some(Credit::Inversion));
}

#[test]
fn the_other_inversion_does_not_count_where_its_bass_is_not_the_lowest_note_when_that_is_asked() {
    let fixture = tonic_relabelled().asking_the_inversion_heard();
    assert_eq!(fixture.credit(label(I, "E"), 5, 0), None);
}

#[test]
fn the_other_inversion_counts_whatever_the_lowest_note_when_the_bass_need_not_be_heard() {
    assert_eq!(tonic_relabelled().credit(label(I, "E"), 5, 0), Some(Credit::Inversion));
}

#[test]
fn an_inversion_the_expert_does_not_write_does_not_count() {
    assert_eq!(tonic_relabelled().credit(label(I, "G"), 1, 0), None);
}

#[test]
fn an_inversion_does_not_count_against_another_chord() {
    let fixture = Fixture::new(&[(label(I, "E"), 4), (label(V, "G"), 4)], "G", &["G", "B", "D"]);
    assert_eq!(fixture.credit(label(I, "E"), 5, 0), None);
}

/// I, IV64 and I again over a held C.
fn pedal_six_four() -> Fixture {
    let spans = [(label(I, "C"), 4), (label(IV, "C"), 4), (label(I, "C"), 4)];
    Fixture::new(&spans, "C", &["C", "F", "A"])
}

#[test]
fn the_outer_chord_counts_over_a_pedal_six_four() {
    assert_eq!(pedal_six_four().credit(label(I, "C"), 5, 0), Some(Credit::PedalChord));
}

#[test]
fn the_six_four_does_not_count_in_root_position() {
    assert_eq!(pedal_six_four().credit(label(IV, "F"), 5, 0), None);
}

#[test]
fn a_cadential_six_four_between_dominants_is_not_a_pedal() {
    let spans = [(label(V, "G"), 4), (label(I, "G"), 4), (label(V, "G"), 4)];
    let fixture = Fixture::new(&spans, "G", &["G", "C", "E"]);
    assert_eq!(fixture.credit(label(V, "G"), 5, 0), None);
}

/// One V7 over eight frames whose seventh, F, sounds only in the second half.
fn dominant_with_late_seventh() -> Fixture {
    Fixture::new(&[(label(V7, "G"), 8)], "G", &["G", "B", "D", "F"]).sounding_at(0..4, &["G", "B", "D"])
}

#[test]
fn the_triad_counts_over_a_seventh_chord_whose_seventh_sounds_in_part() {
    assert_eq!(dominant_with_late_seventh().credit(label(V, "G"), 1, 0), Some(Credit::Seventh));
}

#[test]
fn the_triad_counts_where_the_partial_seventh_sounds() {
    assert_eq!(dominant_with_late_seventh().credit(label(V, "G"), 6, 0), Some(Credit::Seventh));
}

#[test]
fn the_triad_does_not_count_over_a_seventh_that_sounds_throughout() {
    let fixture = Fixture::new(&[(label(V7, "G"), 8)], "G", &["G", "B", "D", "F"]);
    assert_eq!(fixture.credit(label(V, "G"), 1, 0), None);
}

#[test]
fn the_seventh_chord_counts_over_a_triad_whose_seventh_sounds_in_part() {
    let dominant = || Fixture::new(&[(label(V, "G"), 8)], "G", &["G", "B", "D"]);
    let into_the_next = dominant().sounding_at(6..8, &["G", "B", "D", "F"]);
    assert_eq!(into_the_next.credit(label(V7, "G"), 1, 0), Some(Credit::Seventh));
    let brief = dominant().sounding_at(4..6, &["G", "B", "D", "F"]);
    assert_eq!(brief.credit(label(V7, "G"), 1, 0), None);
}

#[test]
fn the_seventh_chord_does_not_count_over_a_triad_without_its_seventh() {
    let fixture = Fixture::new(&[(label(V, "G"), 8)], "G", &["G", "B", "D"]);
    assert_eq!(fixture.credit(label(V7, "G"), 1, 0), None);
}

#[test]
fn a_partial_seventh_does_not_let_the_bass_change() {
    assert_eq!(dominant_with_late_seventh().credit(label(V, "B"), 1, 0), None);
}

/// I, IV and I again over a held C, with IV written in root position
/// and lasting too long to count as a level of detail.
fn unmarked_pedal_six_four() -> Fixture {
    let spans = [(label(I, "C"), 4), (label(IV, "F"), DETAIL_FRAMES + 4), (label(I, "C"), 4)];
    Fixture::new(&spans, "C", &["C", "F", "A"])
}

#[test]
fn the_chord_over_the_held_bass_counts_against_its_unmarked_root_position_without_a_source() {
    assert_eq!(unmarked_pedal_six_four().credit(label(IV, "C"), 5, 0), Some(Credit::HeldBass));
}

#[test]
fn another_inversion_does_not_count_over_a_held_bass_that_every_chord_contains() {
    assert_eq!(unmarked_pedal_six_four().credit(label(IV, "A"), 5, 0), None);
}

#[test]
fn the_outer_chord_does_not_count_over_a_held_bass_that_every_chord_contains() {
    assert_eq!(unmarked_pedal_six_four().credit(label(I, "C"), 5, 0), None);
}

/// V, I and V again over a held G, with I written in root position.
fn tonic_over_dominant_pedal() -> Fixture {
    let spans = [(label(V, "G"), 4), (label(I, "C"), 4), (label(V, "G"), 4)];
    Fixture::new(&spans, "G", &["G", "C", "E"])
}

#[test]
fn a_tonic_six_four_counts_against_the_tonic_written_over_a_held_dominant_without_a_source() {
    assert_eq!(tonic_over_dominant_pedal().credit(label(I, "G"), 5, 0), Some(Credit::HeldBass));
}

#[test]
fn the_dominant_does_not_count_against_the_tonic_over_a_held_dominant() {
    assert_eq!(tonic_over_dominant_pedal().credit(label(V, "G"), 5, 0), None);
}

#[test]
fn a_chord_over_a_held_bass_needs_the_held_bass_as_its_bass() {
    let spans = [(label(I, "C"), 4), (label(IV, "F"), 4)];
    let fixture = Fixture::new(&spans, "C", &["C", "F", "A"]);
    assert_eq!(fixture.credit(label(IV, "A"), 5, 0), None);
}

/// I, a passing V64 lasting a sixteenth note, then I6.
fn passing_six_four() -> Fixture {
    let spans = [(label(I, "C"), 8), (label(V, "D"), 2), (label(I, "E"), 8)];
    Fixture::new(&spans, "C", &["C", "E", "G"]).sounding_at(8..10, &["D", "G", "B"])
}

#[test]
fn the_surrounding_chord_counts_over_a_brief_chord_the_expert_labels() {
    assert_eq!(passing_six_four().credit(label(I, "E"), 9, 0), Some(Credit::Detail));
}

#[test]
fn the_surrounding_chord_does_not_count_over_a_brief_chord_whose_bass_leaps() {
    let spans = [(label(I, "C"), 8), (label(V, "G"), 2), (label(I, "C"), 8)];
    let fixture = Fixture::new(&spans, "C", &["C", "E", "G"])
        .sounding_at(8..10, &["G", "B", "D"])
        .lowest_at(8..10, "G");
    assert_eq!(fixture.credit(label(I, "C"), 9, 0), None);
}

#[test]
fn another_chord_does_not_count_over_a_brief_chord_the_expert_labels() {
    assert_eq!(passing_six_four().credit(label(IV, "F"), 9, 0), None);
}

#[test]
fn the_surrounding_chord_does_not_count_over_a_chord_longer_than_the_limit() {
    let spans = [(label(I, "C"), 8), (label(V, "D"), DETAIL_FRAMES + 1), (label(I, "E"), 8)];
    let fixture = Fixture::new(&spans, "C", &["C", "E", "G"]);
    assert_eq!(fixture.credit(label(I, "E"), 9, 0), None);
}

#[test]
fn the_dominant_does_not_count_over_a_tonic_between_dominants() {
    let spans = [(label(V, "G"), 8), (label(I, "G"), 4), (label(V, "G"), 8)];
    let fixture = Fixture::new(&spans, "G", &["G", "B", "D"]);
    assert_eq!(fixture.credit(label(V, "G"), 9, 0), None);
}

/// I throughout, over which a brief V64 sounds.
fn tonic_with_passing_notes() -> Fixture {
    Fixture::new(&[(label(I, "C"), 18)], "C", &["C", "E", "G"]).sounding_at(8..10, &["D", "G", "B"])
}

/// The engine's reading: I, a brief V64, then I6.
fn finer_reading() -> [(Label, usize); 3] {
    [(label(I, "C"), 8), (label(V, "D"), 2), (label(I, "E"), 8)]
}

#[test]
fn a_brief_chord_the_notes_support_counts_inside_the_expert_chord() {
    assert_eq!(tonic_with_passing_notes().credit_in(&finer_reading(), 9), Some(Credit::Detail));
}

#[test]
fn a_brief_chord_the_notes_do_not_support_does_not_count() {
    let fixture = Fixture::new(&[(label(I, "C"), 18)], "C", &["C", "E", "G"]);
    assert_eq!(fixture.credit_in(&finer_reading(), 9), None);
}

#[test]
fn a_passing_note_inside_the_expert_chord_does_not_count_as_a_brief_chord() {
    let fixture = tonic_with_passing_notes().sounding_at(8..10, &["D"]);
    assert_eq!(fixture.credit_in(&finer_reading(), 9), None);
}

#[test]
fn a_brief_chord_counts_only_inside_one_expert_chord() {
    let spans = [(label(I, "C"), 9), (label(IV, "F"), 9)];
    let fixture = Fixture::new(&spans, "C", &["C", "E", "G"]).sounding_at(8..10, &["D", "G", "B"]);
    assert_eq!(fixture.credit_in(&finer_reading(), 8), None);
}

#[test]
fn a_brief_tonic_does_not_count_inside_the_dominant() {
    let fixture =
        Fixture::new(&[(label(V, "G"), 18)], "G", &["G", "B", "D"]).sounding_at(8..10, &["C", "E", "G"]);
    let reading = [(label(V, "G"), 8), (label(I, "G"), 2), (label(V, "G"), 8)];
    assert_eq!(fixture.credit_in(&reading, 9), None);
}

/// I6 struck over E3, with the C below it entering later in the chord.
fn tonic_with_a_late_low_root() -> Fixture {
    Fixture::new(&[(label(I, "E"), 8)], "E", &["C", "E", "G"]).pitch_at(4..8, 36)
}

#[test]
fn the_lowest_bass_counts_against_the_struck_bass() {
    assert_eq!(tonic_with_a_late_low_root().credit(label(I, "C"), 6, 0), Some(Credit::Bass));
}

#[test]
fn the_struck_bass_counts_against_the_lowest_bass() {
    let fixture = Fixture::new(&[(label(I, "C"), 8)], "E", &["C", "E", "G"]).pitch_at(4..8, 36);
    assert_eq!(fixture.credit(label(I, "E"), 2, 0), Some(Credit::Bass));
}

#[test]
fn a_bass_that_is_neither_struck_nor_lowest_does_not_count() {
    assert_eq!(tonic_with_a_late_low_root().credit(label(I, "G"), 6, 0), None);
}

#[test]
fn another_bass_does_not_count_where_the_struck_bass_is_lowest() {
    let fixture = Fixture::new(&[(label(I, "E"), 8)], "E", &["C", "E", "G"]);
    assert_eq!(fixture.credit(label(I, "C"), 6, 0), None);
}

#[test]
fn the_tonic_does_not_count_over_a_chord_before_a_tonic_six_four() {
    let ii6 = in_key("C", None, ("D", Quality::Minor), "F");
    let spans = [(label(I, "C"), 8), (ii6, 4), (label(I, "G"), 8)];
    let fixture = Fixture::new(&spans, "G", &["C", "E", "G"]);
    assert_eq!(fixture.credit(label(I, "C"), 9, 0), None);
}

#[test]
fn the_dominant_does_not_count_against_a_six_four_after_its_chord_in_another_key() {
    let in_g = |chord: (&str, Quality), bass: &str| in_key("G", None, chord, bass);
    let d_major = ("D", Quality::Major);
    let spans = [
        (in_key("D", None, d_major, "D"), 4),
        (in_g(("G", Quality::Major), "D"), 4),
        (in_g(d_major, "D"), 4),
    ];
    let fixture = Fixture::new(&spans, "D", &["D", "G", "B"]);
    assert_eq!(fixture.credit(in_g(d_major, "D"), 5, 0), None);
}

const II: (&str, Quality) = ("D", Quality::Minor);

/// ii6, a cadential I64 and V over a held G, then I.
fn cadential_six_four() -> Fixture {
    let spans = [(label(II, "F"), 4), (label(I, "G"), 4), (label(V, "G"), 4), (label(I, "C"), 4)];
    Fixture::new(&spans, "G", &["G", "C", "E"])
}

/// ii6, then V where the engine hears a cadential six-four, then I, over a held G.
fn dominant_over_six_four() -> Fixture {
    let spans = [(label(II, "F"), 4), (label(V, "G"), 8), (label(I, "C"), 4)];
    Fixture::new(&spans, "G", &["G", "C", "E"])
}

/// The engine's reading: ii6, a cadential I64, V, then I.
fn six_four_reading() -> [(Label, usize); 4] {
    [(label(II, "F"), 4), (label(I, "G"), 4), (label(V, "G"), 4), (label(I, "C"), 4)]
}

#[test]
fn the_dominant_counts_against_a_cadential_six_four() {
    assert_eq!(cadential_six_four().credit(label(V, "G"), 5, 0), Some(Credit::SixFour));
}

#[test]
fn the_dominant_seventh_counts_against_a_cadential_six_four() {
    assert_eq!(cadential_six_four().credit(label(V7, "G"), 5, 0), Some(Credit::SixFour));
}

#[test]
fn an_inverted_dominant_does_not_count_against_a_cadential_six_four() {
    assert_eq!(cadential_six_four().credit(label(V, "B"), 5, 0), None);
}

#[test]
fn the_tonic_does_not_count_against_a_cadential_six_four() {
    assert_eq!(cadential_six_four().credit(label(I, "C"), 5, 0), None);
}

#[test]
fn the_dominant_does_not_count_against_a_six_four_without_the_dominant_in_the_bass() {
    let spans = [(label(II, "F"), 4), (label(I, "G"), 4), (label(V, "G"), 4)];
    let fixture = Fixture::new(&spans, "C", &["G", "C", "E"]);
    assert_eq!(fixture.credit(label(V, "G"), 5, 0), None);
}

#[test]
fn the_dominant_does_not_count_against_a_pedal_six_four() {
    let spans = [(label(V, "G"), 4), (label(I, "G"), 4), (label(V, "G"), 4)];
    let fixture = Fixture::new(&spans, "G", &["G", "C", "E"]);
    assert_eq!(fixture.credit(label(V, "G"), 5, 0), None);
}

#[test]
fn the_dominant_does_not_count_against_a_six_four_that_does_not_resolve_to_it() {
    let spans = [(label(IV, "F"), 4), (label(I, "G"), 4), (label(IV, "A"), 4)];
    let fixture = Fixture::new(&spans, "G", &["G", "C", "E"]);
    assert_eq!(fixture.credit(label(V, "G"), 5, 0), None);
}

#[test]
fn a_cadential_six_four_counts_against_the_dominant() {
    assert_eq!(dominant_over_six_four().credit_in(&six_four_reading(), 5), Some(Credit::SixFour));
}

#[test]
fn a_cadential_six_four_does_not_count_where_the_expert_resolves_elsewhere() {
    let spans = [(label(II, "F"), 4), (label(V, "G"), 4), (label(I, "C"), 8)];
    let fixture = Fixture::new(&spans, "G", &["G", "C", "E"]);
    assert_eq!(fixture.credit_in(&six_four_reading(), 5), None);
}

#[test]
fn a_cadential_six_four_does_not_count_where_it_has_resolved() {
    let fixture = dominant_over_six_four().sounding_at(6..8, &["G", "B", "D"]);
    assert_eq!(fixture.credit_in(&six_four_reading(), 5), Some(Credit::SixFour));
    assert_eq!(fixture.credit_in(&six_four_reading(), 7), None);
}

#[test]
fn a_tonic_six_four_does_not_count_against_the_dominant_without_resolving() {
    let reading = [(label(II, "F"), 4), (label(I, "G"), 8), (label(I, "C"), 4)];
    assert_eq!(dominant_over_six_four().credit_in(&reading, 5), None);
}

const VIIO7: (&str, Quality) = ("B", Quality::DiminishedSeventh);

/// V7, then viio7, then I, each over its own bass.
fn dominant_then_leading_tone_seventh() -> Fixture {
    let fixture = Fixture::new(
        &[(label(V7, "G"), 4), (label(VIIO7, "B"), 4), (label(I, "C"), 4)],
        "G",
        &["G", "B", "D", "F"],
    );
    fixture.lowest_at(4..8, "B").lowest_at(8..12, "C")
}

#[test]
fn the_dominant_counts_over_the_leading_tone_chord_after_it_where_its_bass_is_lowest() {
    let fixture = dominant_then_leading_tone_seventh().lowest_at(0..4, "D").lowest_at(4..8, "G");
    assert_eq!(fixture.credit(label(V7, "G"), 5, 0), Some(Credit::Dominant));
}

#[test]
fn the_dominant_over_a_bass_that_is_not_lowest_does_not_count_over_the_leading_tone_chord() {
    assert_eq!(dominant_then_leading_tone_seventh().credit(label(V7, "G"), 5, 0), None);
}

#[test]
fn the_leading_tone_chord_counts_over_the_dominant_before_it_where_the_dominants_root_is_silent() {
    let labels = [(label(V7, "B"), 4), (label(VIIO7, "B"), 4), (label(I, "C"), 4)];
    let with_root = || Fixture::new(&labels, "B", &["G", "B", "D", "F"]);
    let without_root = with_root().sounding_at(1..2, &["B", "D", "F", "Ab"]);
    assert_eq!(without_root.credit(label(VIIO7, "B"), 1, 0), Some(Credit::Dominant));
    assert_eq!(with_root().credit(label(VIIO7, "B"), 1, 0), None);
}

#[test]
fn the_leading_tone_chord_does_not_count_over_the_dominant_whose_root_is_lowest() {
    assert_eq!(dominant_then_leading_tone_seventh().credit(label(VIIO7, "B"), 1, 0), None);
}

#[test]
fn the_dominant_needs_the_experts_own_inversion_over_the_pair() {
    assert_eq!(dominant_then_leading_tone_seventh().credit(label(V7, "B"), 5, 0), None);
}

#[test]
fn the_dominant_does_not_count_over_the_tonic_after_the_pair() {
    assert_eq!(dominant_then_leading_tone_seventh().credit(label(V7, "G"), 9, 0), None);
}

#[test]
fn the_dominant_does_not_count_across_another_chord() {
    let fixture = Fixture::new(
        &[(label(V7, "G"), 4), (label(I, "C"), 4), (label(VIIO7, "B"), 4)],
        "G",
        &["G", "B", "D"],
    )
    .lowest_at(4..8, "C")
    .lowest_at(8..12, "B");
    assert_eq!(fixture.credit(label(V7, "G"), 9, 0), None);
}

#[test]
fn the_dominant_does_not_count_with_its_equivalence_left_out() {
    let fixture = dominant_then_leading_tone_seventh();
    let equivalents = ExpertEquivalents::new(&fixture.labels, &fixture.sounds);
    let equivalences = Equivalences::ALL.without(Credit::Dominant);
    let judging = Judging {
        reach: 0,
        detail_frames: DETAIL_FRAMES,
        pivot_frames: 0,
        equivalences,
        inversion_heard: false,
    };
    let view =
        ExpertView { labels: &fixture.labels, equivalents: &equivalents, sounds: &fixture.sounds, judging };
    assert_eq!(view.credit(&label(V7, "G"), 5), None);
}

/// I over a bass that moves from its root to its third, each the lowest note for half the label.
fn tonic_over_an_arpeggiated_bass() -> Fixture {
    Fixture::new(&[(label(I, "C"), 16)], "C", &["C", "E", "G"]).lowest_at(8..16, "E")
}

#[test]
fn the_third_of_an_arpeggiated_bass_counts_against_the_root() {
    assert_eq!(tonic_over_an_arpeggiated_bass().credit(label(I, "E"), 2, 0), Some(Credit::Arpeggio));
}

#[test]
fn a_third_in_the_bass_for_less_than_an_eighth_note_does_not_count() {
    let fixture = Fixture::new(&[(label(I, "C"), 16)], "C", &["C", "E", "G"]).lowest_at(8..11, "E");
    assert_eq!(fixture.credit(label(I, "E"), 2, 0), None);
}

#[test]
fn the_fifth_of_an_arpeggiated_bass_does_not_count() {
    let fixture = tonic_over_an_arpeggiated_bass().lowest_at(12..16, "G");
    assert_eq!(fixture.credit(label(I, "G"), 2, 0), None);
}
