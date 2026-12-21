//! A bass struck again after a rest prolongs only a chord it sounded under before the rest, and only where the bass
//! is its root (docs/design/listener-state.md, decision 9), checked on the real score: a chord begun on a lone
//! melody note while the bass's line rested is not kept over the bass struck again at its old pitch as over a
//! pedal; a chord the bass sounded under before the rest still is, where the bass is its root. A pedal struck again
//! after a rest under a new chord is still the bass held, outside the chord over it, and a chord its pitch class makes
//! with the notes over it does not keep the new chord's root and seventh from counting (decision 30).
//! It reads the corpus in `data/` and passes without it.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::offered_at;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::label::Label;
use harmo_bench::manifest::Manifest;
use std::path::Path;

const K_283_1: &str = "piano-sonatas-mozart-wolfgang-amadeus-k283-1";
const K_333_3: &str = "piano-sonatas-mozart-wolfgang-amadeus-k333-3";
const K_613: &str = "variations-and-grounds-mozart-wolfgang-amadeus-k613";
const K_279_1: &str = "piano-sonatas-mozart-wolfgang-amadeus-k279-1";
const OP_59_2_4: &str = "quartets-beethoven-ludwig-van-op059-no2-4";
const WOO_72: &str = "variations-and-grounds-beethoven-ludwig-van-woo-72";
const NOVALIS_6: &str = "openscore-liedercorpus-reichardt-louise-sechs-lieder-von-novalis-op-4-6-er-besucht-den-klostergarten-und-den-kirchoff-uber-den-letztern-findet-sich-folgendes-gedicht";

/// Line-of-fifths spellings of the roots checked.
const B_FLAT: i32 = -2;
const E_FLAT: i32 = -3;
const C: i32 = 0;
const D: i32 = 2;
const E: i32 = 4;
const C_SHARP: i32 = 7;
const B: i32 = 5;
const A: i32 = 3;

/// K. 283/i, m. 108: the left hand rests on beat 2 under the melody's lone C♯5 and strikes B3–D4–G4 again on its
/// second half. The C♯ diminished chord begun on the C♯5 is not kept over the B3, which never sounded under it.
#[test]
fn the_diminished_chord_begun_in_the_rest_is_not_kept_over_the_b_of_k_283_i_m108() {
    let chord = Chord::new(C_SHARP, Quality::Diminished);
    assert_eq!(held(K_283_1, "110", ("108", 2.75), chord), Some(false));
}

/// K. 613, m. 268: m. 267 is a lone scale, and C3–E3–G3–B♭3 is struck again at the bar line. The B♭ major chord
/// begun in the scale is not kept over the C3 as over a pedal.
#[test]
fn the_chord_begun_in_the_lone_scale_is_not_kept_over_the_c_of_k_613_m268() {
    let chord = Chord::new(B_FLAT, Quality::Major);
    assert_eq!(held(K_613, "270", ("268", 2.5), chord), Some(false));
}

/// K. 333/iii, m. 206: the left hand rests through beats 2 and 3 under the melody's B♭5–A5–G5 and strikes D3–B♭3
/// again on beat 4. The E♭ chord begun on the lone G5 is not kept over the D3.
#[test]
fn the_e_flat_chord_begun_in_the_rest_is_not_kept_over_the_d_of_k_333_iii_m206() {
    let chord = Chord::new(E_FLAT, Quality::Major);
    assert_eq!(held(K_333_3, "208", ("206", 4.0 + 1.0 / 3.0), chord), Some(false));
}

/// K. 279/i, m. 19: the dominant seventh on D, over D3 on beat 3, is still kept over D3–F♯3 struck again on the
/// second half of beat 4 after the left hand's rest, under the B4 that states B minor: the bass sounded under it,
/// and is its root.
#[test]
fn the_dominant_the_bass_sounded_under_is_kept_over_it_after_the_rest_of_k_279_i_m19() {
    let chord = Chord::new(D, Quality::DominantSeventh);
    assert_eq!(held(K_279_1, "21", ("19", 4.5), chord), Some(true));
}

/// Op. 59 no. 2/iv, m. 9: E minor over E3 on the downbeat, the cello passing down to D3 on beat 3, resting on beat
/// 4 and striking D3 again on its second half under G–B–D–F. D3 sounded under E minor but is no root of it, so it
/// is no pedal of E minor, which is let go.
#[test]
fn e_minor_is_not_kept_over_the_passing_d_struck_again_of_op_59_no_2_iv_m9() {
    let chord = Chord::new(E, Quality::Minor);
    assert_eq!(held(OP_59_2_4, "11", ("9", 4.5), chord), Some(false));
}

/// Op. 59 no. 2/iv, m. 286: C major over the cello's C3, struck again after a rest on the second half of beat 4
/// under F–A, is still kept: C3 is its root, a pedal of its own chord.
#[test]
fn c_major_is_kept_over_its_own_pedal_after_the_rest_of_op_59_no_2_iv_m286() {
    let chord = Chord::new(C, Quality::Major);
    assert_eq!(held(OP_59_2_4, "288", ("286", 4.5), chord), Some(true));
}

/// WoO 72, m. 195: over C2–C3 struck on each half bar, the right hand rests on beat 2 with the bass, and B–D–F–A♭
/// comes on beat 3 over C2–C3 struck again. The C is the pedal held across the rest, a nonchord tone under the
/// diminished seventh, and the F minor chord C–F–A♭ makes with the pedal does not keep B, the root, from counting:
/// the diminished seventh on B is offered.
#[test]
fn the_diminished_seventh_over_the_pedal_struck_again_is_offered_in_woo_72_m195() {
    let chord = Chord::new(B, Quality::DiminishedSeventh);
    assert_eq!(held(WOO_72, "197", ("195", 3.0), chord), Some(true));
}

/// Reichardt's op. 4 no. 6, m. 9: over the B♭ pedal struck on each beat, the piano strikes E♭3–G♭3–A3 under the
/// voice's G♭4 and A3, the diminished seventh on A without its C. The E♭ minor chord the B♭ makes with E♭ and G♭
/// does not keep A, the root, from counting: the diminished seventh on A is offered.
#[test]
fn the_diminished_seventh_over_the_b_flat_pedal_is_offered_in_reichardt_op_4_6_m9() {
    let chord = Chord::new(A, Quality::DiminishedSeventh);
    assert_eq!(held(NOVALIS_6, "11", ("9", 2.0), chord), Some(true));
}

/// Whether a reading of `chord` is offered once settled at the slice that begins at `(bar, beat)` of the piece,
/// heard up to the bar `until`; `None` without the corpus.
fn held(id: &str, until: &str, (bar, beat): (&str, f64), chord: Chord) -> Option<bool> {
    let manifest = Manifest::load(Path::new("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let config = OfferConfig::default();
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<Label> = offered_at(&analysis, &slices, at, &config.settled());
    Some(offered.iter().any(|label| label.chord() == chord))
}

/// The slice that begins at `start`, within a thousandth of a quarter note, as triplets fall between floats.
fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there")
}
