//! Tests of the tonicization equivalence: how a tonicization and a short modulation credit each other.

use harmo::pitch::{pitch_class, tpc_from_name};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::equivalence::detail::JudgedReading;
use harmo_bench::equivalence::*;

const I: (&str, Quality) = ("C", Quality::Major);
const IV: (&str, Quality) = ("F", Quality::Major);
const V: (&str, Quality) = ("G", Quality::Major);
const D7: (&str, Quality) = ("D", Quality::DominantSeventh);
const A_MINOR: (&str, Quality) = ("A", Quality::Minor);

/// A label in a major key, tonicizing a major key if given.
fn in_key(key: &str, tonicized: Option<&str>, (root, quality): (&str, Quality), bass: &str) -> Label {
    let key_named = |name: &str| Key::parse(name, "major").unwrap();
    let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
    Label::new(key_named(key), tonicized.map(key_named), chord, tpc_from_name(bass).unwrap())
}

fn in_c(chord: (&str, Quality), bass: &str) -> Label {
    in_key("C", None, chord, bass)
}

fn in_g(chord: (&str, Quality), bass: &str) -> Label {
    in_key("G", None, chord, bass)
}

fn v7_of_v(bass: &str) -> Label {
    in_key("C", Some("G"), D7, bass)
}

fn frames_of(spans: &[(Label, usize)]) -> Vec<Option<Label>> {
    spans.iter().flat_map(|&(label, frames)| std::iter::repeat_n(Some(label), frames)).collect()
}

/// Judges readings against an expert analysis of the given spans,
/// over a texture whose lowest note is the bass of each label.
struct Expert {
    labels: Vec<Option<Label>>,
    sounds: FrameSounds,
}

impl Expert {
    fn new(spans: &[(Label, usize)]) -> Expert {
        let labels = frames_of(spans);
        let lowest: Vec<Option<u8>> = labels.iter().map(|l| l.map(|l| pitch_class(l.bass()))).collect();
        let sounds = FrameSounds {
            sounding: vec![0; labels.len()],
            lowest_midi: vec![[0; 12]; labels.len()],
            lowest,
            rising: vec![0; labels.len()],
        };
        Expert { labels, sounds }
    }

    fn view<'a>(&'a self, equivalents: &'a ExpertEquivalents, equivalences: Equivalences) -> ExpertView<'a> {
        let judging =
            Judging { reach: 0, detail_frames: 8, pivot_frames: 0, equivalences, inversion_heard: false };
        ExpertView { labels: &self.labels, equivalents, sounds: &self.sounds, judging }
    }

    /// Returns how a reading made of the given spans matches at the frame.
    fn credit_in(
        &self,
        spans: &[(Label, usize)],
        frame: usize,
        equivalences: Equivalences,
    ) -> Option<Credit> {
        let equivalents = ExpertEquivalents::new(&self.labels, &self.sounds);
        let labels = frames_of(spans);
        self.view(&equivalents, equivalences).credit_in(&JudgedReading::new(&labels), frame)
    }

    /// Reports whether the key of a reading made of the given spans counts as the expert's at the frame.
    fn is_key_credited(&self, spans: &[(Label, usize)], frame: usize, equivalences: Equivalences) -> bool {
        let equivalents = ExpertEquivalents::new(&self.labels, &self.sounds);
        let labels = frames_of(spans);
        self.view(&equivalents, equivalences).is_key_credited_in(&JudgedReading::new(&labels), frame)
    }
}

/// C: V7/V, then V reached from it, then I.
fn tonicized_dominant() -> Expert {
    Expert::new(&[(v7_of_v("D"), 4), (in_c(V, "G"), 4), (in_c(I, "C"), 4)])
}

/// The same frames read in G: V7, I, IV.
fn modulating_reading() -> Vec<(Label, usize)> {
    vec![(in_g(D7, "D"), 4), (in_g(V, "G"), 4), (in_g(I, "C"), 4)]
}

/// C: I, then a brief area in G that closes V7–I, then whatever follows the cadence, then C: I.
fn brief_area_in_g(after_cadence: &[(Label, usize)]) -> Expert {
    let mut spans = vec![(in_c(I, "C"), 4), (in_g(D7, "D"), 4), (in_g(V, "G"), 4)];
    spans.extend_from_slice(after_cadence);
    spans.push((in_c(I, "C"), 4));
    Expert::new(&spans)
}

/// The same frames read as a tonicization of G inside C: I, V7/V, V, then I.
fn tonicizing_reading() -> Vec<(Label, usize)> {
    vec![(in_c(I, "C"), 4), (v7_of_v("D"), 4), (in_c(V, "G"), 4), (in_c(I, "C"), 4)]
}

#[test]
fn the_tonic_of_a_modulation_counts_against_the_tonicized_chord() {
    let credit = tonicized_dominant().credit_in(&modulating_reading(), 5, Equivalences::ALL);
    assert_eq!(credit, Some(Credit::Tonicization));
}

#[test]
fn a_tonicized_chord_reached_from_an_inverted_dominant_does_not_count() {
    let expert = Expert::new(&[(v7_of_v("F#"), 4), (in_c(V, "G"), 4), (in_c(I, "C"), 4)]);
    assert_eq!(expert.credit_in(&modulating_reading(), 5, Equivalences::ALL), None);
}

#[test]
fn the_chord_after_the_tonicized_chord_does_not_count_in_the_other_key() {
    assert_eq!(tonicized_dominant().credit_in(&modulating_reading(), 9, Equivalences::ALL), None);
}

#[test]
fn the_tonicized_chord_does_not_count_with_the_equivalence_left_out() {
    let equivalences = Equivalences::ALL.without(Credit::Tonicization);
    assert_eq!(tonicized_dominant().credit_in(&modulating_reading(), 5, equivalences), None);
}

#[test]
fn a_tonicization_counts_against_a_brief_unconfirmed_modulation() {
    let credit = brief_area_in_g(&[]).credit_in(&tonicizing_reading(), 9, Equivalences::ALL);
    assert_eq!(credit, Some(Credit::Tonicization));
}

#[test]
fn a_tonicization_does_not_count_against_a_modulation_that_goes_on_after_its_cadence() {
    let expert = brief_area_in_g(&[(in_g(I, "C"), 4)]);
    let mut reading = tonicizing_reading();
    reading.insert(3, (in_c(IV, "F"), 4));
    assert_eq!(expert.credit_in(&reading, 9, Equivalences::ALL), None);
}

#[test]
fn a_tonicization_does_not_count_against_a_modulation_that_moves_on_to_a_third_key() {
    let expert = Expert::new(&[
        (in_c(I, "C"), 4),
        (in_g(D7, "D"), 4),
        (in_g(V, "G"), 4),
        (in_key("D", None, ("D", Quality::Major), "D"), 4),
    ]);
    assert_eq!(expert.credit_in(&tonicizing_reading(), 9, Equivalences::ALL), None);
}

#[test]
fn the_key_of_a_modulation_counts_over_another_chord_of_a_tonicization() {
    let reading = [(in_g(A_MINOR, "A"), 4), (in_g(V, "G"), 4)];
    assert!(tonicized_dominant().is_key_credited(&reading, 1, Equivalences::ALL));
}

#[test]
fn the_key_of_a_modulation_does_not_count_with_the_equivalence_left_out() {
    let reading = [(in_g(A_MINOR, "A"), 4), (in_g(V, "G"), 4)];
    let equivalences = Equivalences::ALL.without(Credit::Tonicization);
    assert!(!tonicized_dominant().is_key_credited(&reading, 1, equivalences));
}
