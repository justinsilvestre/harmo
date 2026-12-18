//! The bass of a dominant reaching its tonic (`listener_tonic_bass`, docs/design/listener-state.md, "The bass, and a
//! pedal point"), checked on the real score: where the bass leaves a dominant's root for the tonic, the readings
//! offered there, once settled, hear no dominant held over it, and still hear the tonic. A target of its own, since
//! the setting is seen by every search its process runs (`search::listener::alternative`). It reads the corpus in
//! `data/` and passes without it.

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

/// Held by each search of this file: the trial settings are process-wide, and the tests run in threads.
static SEARCHING: Mutex<()> = Mutex::new(());

const K_333_2: &str = "piano-sonatas-mozart-wolfgang-amadeus-k333-2";
const K_279_1: &str = "piano-sonatas-mozart-wolfgang-amadeus-k279-1";
const OP_18_4_4: &str = "quartets-beethoven-ludwig-van-op018-no4-4";

/// Line-of-fifths spellings of the roots checked.
const C: i32 = 0;
const F: i32 = -1;
const G: i32 = 1;
const E_FLAT: i32 = -3;

#[test]
fn no_c_chord_is_heard_over_the_f_bass_of_k_333_ii_m35() {
    let offered = offered_with_setting(K_333_2, "38", ("35", 1.0));
    let dominant = offered.map(|labels| labels.iter().any(|label| is_dominant_on(label, C)));
    assert_eq!(dominant, Some(false));
}

#[test]
fn f_minor_is_still_heard_over_the_f_bass_of_k_333_ii_m35() {
    let offered = offered_with_setting(K_333_2, "38", ("35", 1.0));
    let tonic =
        offered.map(|labels| labels.iter().any(|label| label.chord() == Chord::new(F, Quality::Minor)));
    assert_eq!(tonic, Some(true));
}

#[test]
fn no_g_chord_is_heard_over_the_c_bass_of_k_279_i_m15() {
    let offered = offered_with_setting(K_279_1, "17", ("15", 1.0));
    let dominant = offered.map(|labels| labels.iter().any(|label| is_dominant_on(label, G)));
    assert_eq!(dominant, Some(false));
}

#[test]
fn c_major_is_still_heard_over_the_c_bass_of_k_279_i_m15() {
    let offered = offered_with_setting(K_279_1, "17", ("15", 1.0));
    let tonic =
        offered.map(|labels| labels.iter().any(|label| label.chord() == Chord::new(C, Quality::Major)));
    assert_eq!(tonic, Some(true));
}

#[test]
fn no_e_flat_chord_begins_over_the_a_flat_bass_of_op_18_no_4_iv_m24_with_the_entry_setting() {
    let offered = offered_with(OP_18_4_4, "27", ("24", 1.0), true);
    let dominant = offered.map(|labels| labels.iter().any(|label| is_dominant_on(label, E_FLAT)));
    assert_eq!(dominant, Some(false));
}

/// Reports whether a reading's chord is the major triad or dominant seventh chord on `root`.
fn is_dominant_on(label: &Label, root: i32) -> bool {
    let chord = label.chord();
    chord.root == root && matches!(chord.quality, Quality::Major | Quality::DominantSeventh)
}

/// The readings offered once settled at the slice that begins at `(bar, beat)` of the piece, heard up to the bar
/// `until`, by the listener states with `listener_tonic_bass` on; `None` without the corpus.
fn offered_with_setting(id: &str, until: &str, at: (&str, f64)) -> Option<Vec<Label>> {
    offered_with(id, until, at, false)
}

/// The readings offered as `offered_with_setting` gives them, with `listener_tonic_bass_entry` on as well where
/// `with_entry` is.
fn offered_with(id: &str, until: &str, (bar, beat): (&str, f64), with_entry: bool) -> Option<Vec<Label>> {
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let config = listener_config(with_entry);
    let _searching = SEARCHING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let rules = RuleSet::new(harmo::rules::default_rules(), &Weights::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    Some(offered_at(&analysis, &slices, at, &config.settled()))
}

/// The settings of `--listener-state 1 --offer-by-states 1 --listener-tonic-bass 1`, with
/// `--listener-tonic-bass-entry 1` where `entry` is set.
fn listener_config(entry: bool) -> OfferConfig {
    let mut config = OfferConfig::default();
    set_setting(&mut config, "listener_tonic_bass_entry", if entry { 1.0 } else { 0.0 });
    set_setting(&mut config, "listener_state", 1.0);
    set_setting(&mut config, "listener_tonic_bass", 1.0);
    OfferConfig { offer_by_states: true, ..config }
}

fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-6).expect("a slice begins there")
}
