//! A bass struck again after a rest prolongs only a chord it sounded under before the rest
//! (`listener_pedal_rest_sounded`, with `listener_bass_after_rest` 2; docs/design/listener-state.md, decision 9),
//! checked on the real score: a chord begun on a lone melody note while the bass's line rested is not kept over the
//! bass struck again at its old pitch as over a pedal; a chord the bass sounded under before the rest still is, and
//! at 2 only where the bass is its root. A
//! target of its own, since the settings are seen by every search its process runs
//! (`search::listener::alternative`); its tests hold a lock while they search. It reads the corpus in `data/` and
//! passes without it.

use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::label::Label;
use harmo_bench::manifest::Manifest;
use std::path::Path;
use std::sync::Mutex;

const K_283_1: &str = "piano-sonatas-mozart-wolfgang-amadeus-k283-1";
const K_333_3: &str = "piano-sonatas-mozart-wolfgang-amadeus-k333-3";
const K_613: &str = "variations-and-grounds-mozart-wolfgang-amadeus-k613";
const K_279_1: &str = "piano-sonatas-mozart-wolfgang-amadeus-k279-1";
const OP_59_2_4: &str = "quartets-beethoven-ludwig-van-op059-no2-4";

/// Line-of-fifths spellings of the roots checked.
const B_FLAT: i32 = -2;
const E_FLAT: i32 = -3;
const C: i32 = 0;
const D: i32 = 2;
const E: i32 = 4;
const C_SHARP: i32 = 7;

/// Held while a test searches, since each search sets the process-wide alternatives as it starts.
static SEARCHING: Mutex<()> = Mutex::new(());

/// K. 283/i, m. 108: the left hand rests on beat 2 under the melody's lone C♯5 and strikes B3–D4–G4 again on its
/// second half. The C♯ diminished chord begun on the C♯5 is not kept over the B3, which never sounded under it.
#[test]
fn the_diminished_chord_begun_in_the_rest_is_not_kept_over_the_b_of_k_283_i_m108() {
    let chord = Chord::new(C_SHARP, Quality::Diminished);
    assert_eq!(held(K_283_1, "110", ("108", 2.75), chord, 1.0), Some(false));
    assert_eq!(held(K_283_1, "110", ("108", 2.75), chord, 0.0), Some(true));
}

/// K. 613, m. 268: m. 267 is a lone scale, and C3–E3–G3–B♭3 is struck again at the bar line. The B♭ major chord
/// begun in the scale is not kept over the C3 as over a pedal.
#[test]
fn the_chord_begun_in_the_lone_scale_is_not_kept_over_the_c_of_k_613_m268() {
    let chord = Chord::new(B_FLAT, Quality::Major);
    assert_eq!(held(K_613, "270", ("268", 2.5), chord, 1.0), Some(false));
    assert_eq!(held(K_613, "270", ("268", 2.5), chord, 0.0), Some(true));
}

/// K. 333/iii, m. 206: the left hand rests through beats 2 and 3 under the melody's B♭5–A5–G5 and strikes D3–B♭3
/// again on beat 4. The E♭ chord begun on the lone G5 is not kept over the D3.
#[test]
fn the_e_flat_chord_begun_in_the_rest_is_not_kept_over_the_d_of_k_333_iii_m206() {
    let chord = Chord::new(E_FLAT, Quality::Major);
    assert_eq!(held(K_333_3, "208", ("206", 4.0 + 1.0 / 3.0), chord, 1.0), Some(false));
    assert_eq!(held(K_333_3, "208", ("206", 4.0 + 1.0 / 3.0), chord, 0.0), Some(true));
}

/// K. 279/i, m. 19: the dominant seventh on D, over D3 on beat 3, is still kept over D3–F♯3 struck again on the
/// second half of beat 4 after the left hand's rest, under the B4 that states B minor: the bass sounded under it,
/// and is its root.
#[test]
fn the_dominant_the_bass_sounded_under_is_kept_over_it_after_the_rest_of_k_279_i_m19() {
    let chord = Chord::new(D, Quality::DominantSeventh);
    assert_eq!(held(K_279_1, "21", ("19", 4.5), chord, 1.0), Some(true));
    assert_eq!(held(K_279_1, "21", ("19", 4.5), chord, 2.0), Some(true));
}

/// Op. 59 no. 2/iv, m. 9: E minor over E3 on the downbeat, the cello passing down to D3 on beat 3, resting on beat
/// 4 and striking D3 again on its second half under G–B–D–F. D3 sounded under E minor but is no root of it, so at 2
/// it is no pedal of E minor, which is let go; at 1 it is kept.
#[test]
fn e_minor_is_not_kept_over_the_passing_d_struck_again_of_op_59_no_2_iv_m9() {
    let chord = Chord::new(E, Quality::Minor);
    assert_eq!(held(OP_59_2_4, "11", ("9", 4.5), chord, 2.0), Some(false));
    assert_eq!(held(OP_59_2_4, "11", ("9", 4.5), chord, 1.0), Some(true));
}

/// Op. 59 no. 2/iv, m. 286: C major over the cello's C3, struck again after a rest on the second half of beat 4
/// under F–A, is still kept at 2: C3 is its root, a pedal of its own chord.
#[test]
fn c_major_is_kept_over_its_own_pedal_after_the_rest_of_op_59_no_2_iv_m286() {
    let chord = Chord::new(C, Quality::Major);
    assert_eq!(held(OP_59_2_4, "288", ("286", 4.5), chord, 2.0), Some(true));
}

/// Whether a reading of `chord` is offered once settled at the slice that begins at `(bar, beat)` of the piece,
/// heard up to the bar `until`, with `listener_bass_after_rest` at 2 and `listener_pedal_rest_sounded` on or off;
/// `None` without the corpus.
fn held(id: &str, until: &str, (bar, beat): (&str, f64), chord: Chord, sounded: f64) -> Option<bool> {
    let _searching = SEARCHING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let config = listener_config(sounded);
    let rules = RuleSet::new(harmo::rules::default_rules(), &Weights::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<Label> = offered_at(&analysis, &slices, at, &config.settled());
    Some(offered.iter().any(|label| label.chord() == chord))
}

/// The settings of `--listener-state 1 --offer-by-states 1 --listener-bass-after-rest 2`, with
/// `--listener-pedal-rest-sounded` at `sounded`.
fn listener_config(sounded: f64) -> OfferConfig {
    let mut config = OfferConfig::default();
    set_setting(&mut config, "listener_state", 1.0);
    set_setting(&mut config, "listener_bass_after_rest", 2.0);
    set_setting(&mut config, "listener_pedal_rest_sounded", sounded);
    OfferConfig { offer_by_states: true, ..config }
}

/// The slice that begins at `start`, within a thousandth of a quarter note, as triplets fall between floats.
fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there")
}
