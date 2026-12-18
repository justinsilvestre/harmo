//! A passing or neighbor chord that outlasts the chord before (`listener_change_outlasts`, with
//! `listener_bass_after_rest` 1 and `listener_bass_heard` 1; docs/design/listener-state.md, decision 9), checked on
//! the real score: where the chord the notes state over a bass come by step lasts longer than the chord before was
//! heard, the chord before is not heard going on through it; where it lasts no longer, it still is. A target of its
//! own, since the settings are seen by every search its process runs (`search::listener::alternative`). It reads the
//! corpus in `data/` and passes without it.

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

const OP_31_2_1: &str = "piano-sonatas-beethoven-ludwig-van-op031-no2-1";
const OP_2_3_1: &str = "piano-sonatas-beethoven-ludwig-van-op002-no3-1";
const K_333_3: &str = "piano-sonatas-mozart-wolfgang-amadeus-k333-3";

/// Line-of-fifths spellings of the roots checked.
const D: i32 = 2;
const F_SHARP: i32 = 6;

/// Op. 31 no. 2/i, m. 185: D minor over F2 for two beats, then E♭–G–B♭ over G2, come by step, for six beats
/// before D minor returns: the Neapolitan sixth is no neighbor chord of D minor.
#[test]
fn d_minor_is_not_heard_through_the_neapolitan_of_op_31_no_2_i_m185() {
    let offered = offered_with_settings(OP_31_2_1, "188", ("185", 3.0));
    let held =
        offered.map(|labels| labels.iter().any(|label| label.chord() == Chord::new(D, Quality::Minor)));
    assert_eq!(held, Some(false));
}

/// Op. 2 no. 3/i, m. 129: the diminished seventh on F♯ of m. 128 is not heard through the G major chord that
/// fills the whole bar over the G2 come from F♯2.
#[test]
fn the_diminished_seventh_is_not_heard_through_the_g_chord_of_op_2_no_3_i_m129() {
    let offered = offered_with_settings(OP_2_3_1, "131", ("129", 1.0));
    let held = offered.map(|labels| {
        labels.iter().any(|label| label.chord() == Chord::new(F_SHARP, Quality::DiminishedSeventh))
    });
    assert_eq!(held, Some(false));
}

/// K. 333/iii, m. 63: the German sixth over E♭3, come from D3, lasts a bar, as long as the V7 of G minor before it,
/// which returns at m. 64: V–+6–V, the augmented sixth as a neighbor chord (KPA p. 389), so V7 is still heard.
#[test]
fn the_dominant_is_still_heard_through_the_german_sixth_of_k_333_iii_m63() {
    let offered = offered_with_settings(K_333_3, "65", ("63", 1.0));
    let held = offered
        .map(|labels| labels.iter().any(|label| label.chord() == Chord::new(D, Quality::DominantSeventh)));
    assert_eq!(held, Some(true));
}

/// The readings offered once settled at the slice that begins at `(bar, beat)` of the piece, heard up to the bar
/// `until`, by the listener states with the settings on; `None` without the corpus.
fn offered_with_settings(id: &str, until: &str, (bar, beat): (&str, f64)) -> Option<Vec<Label>> {
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let config = listener_config();
    let rules = RuleSet::new(harmo::rules::default_rules(), &Weights::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    Some(offered_at(&analysis, &slices, at, &config.settled()))
}

/// The settings of `--listener-state 1 --offer-by-states 1 --listener-bass-after-rest 1 --listener-bass-heard 1
/// --listener-change-outlasts 1`.
fn listener_config() -> OfferConfig {
    let mut config = OfferConfig::default();
    set_setting(&mut config, "listener_state", 1.0);
    set_setting(&mut config, "listener_bass_after_rest", 1.0);
    set_setting(&mut config, "listener_bass_heard", 1.0);
    set_setting(&mut config, "listener_change_outlasts", 1.0);
    OfferConfig { offer_by_states: true, ..config }
}

fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-6).expect("a slice begins there")
}
