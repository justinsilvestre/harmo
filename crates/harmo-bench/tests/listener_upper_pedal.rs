//! A note above the bass held from a chord it belonged to is a pedal point of the chords that lack it only once it
//! ends in agreement with a chord (`listener_upper_pedal`; docs/design/listener-state.md, "The bass, and a pedal
//! point"), checked on the real score, with the embellished retardation that a pedal so judged exposed
//! (`listener_embellished_retardation`). A target of its own, since the settings are seen by every search its process
//! runs (`search::listener::alternative`); its tests hold a lock while they search. It reads the corpus in `data/`
//! and passes without it.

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

const OP_20_4_1: &str = "quartets-haydn-franz-joseph-op20-no4-1";
const OP_20_3_3: &str = "quartets-haydn-franz-joseph-op20-no3-3";
const K_455: &str = "variations-and-grounds-mozart-wolfgang-amadeus-k455";

/// Line-of-fifths spellings of the roots checked.
const G: i32 = 1;
const D: i32 = 2;
const A: i32 = 3;
const E: i32 = 4;

/// Held while a test searches, since each search sets the process-wide alternatives as it starts.
static SEARCHING: Mutex<()> = Mutex::new(());

/// Op. 20 no. 4/i, m. 178: A–C♯–E–G struck on beat 3 over A3, the cello passing through B3 on the second triplet
/// eighth while the viola's E5 and the second violin's C♯5 hold. G major over the B is no longer offered there: the
/// E5 leaps to C♯5 a triplet sixteenth later under no chord that holds E. The A dominant seventh still is.
#[test]
fn g_major_over_the_passing_b_is_not_offered_under_the_held_e_of_op_20_no_4_i_m178() {
    let at = ("178", 3.0 + 1.0 / 3.0);
    assert_eq!(offered(OP_20_4_1, "181", at, Chord::new(G, Quality::Major), 1.0), Some(false));
    assert_eq!(offered(OP_20_4_1, "181", at, Chord::new(G, Quality::Major), 0.0), Some(true));
    assert_eq!(offered(OP_20_4_1, "181", at, Chord::new(A, Quality::DominantSeventh), 1.0), Some(true));
}

/// Op. 20 no. 3/iii, m. 3: B3–G4–G5 struck on beat 3 under the first violin's D5, held from the D major chord of
/// beat 2, which leaps to B4 on the last sixteenth. E minor over the B, which no E states, is no longer offered as
/// though the D5 were a pedal; G major in first inversion still is.
#[test]
fn e_minor_over_b_is_not_offered_under_the_held_d_of_op_20_no_3_iii_m3() {
    let at = ("3", 3.0);
    assert_eq!(offered(OP_20_3_3, "5", at, Chord::new(E, Quality::Minor), 1.0), Some(false));
    assert_eq!(offered(OP_20_3_3, "5", at, Chord::new(E, Quality::Minor), 0.0), Some(true));
    assert_eq!(offered(OP_20_3_3, "5", at, Chord::new(G, Quality::Major), 1.0), Some(true));
}

/// K. 455, m. 166: the right hand's C♯6, struck again over D4–E4–G4 on the downbeat, rises to E6 and falls to D6
/// before the D major chord of beat 3: a retardation whose resolution is embellished
/// (`listener_embellished_retardation`). Without it, the C♯ is taken as a pedal its line leaves, and D major is
/// no longer offered on the downbeat; with it, D major is offered again.
#[test]
fn d_major_is_offered_over_the_embellished_retardation_of_k_455_m166() {
    let at = ("166", 1.0);
    let d_major = Chord::new(D, Quality::Major);
    assert_eq!(offered_with(K_455, "168", at, d_major, &[("listener_upper_pedal", 1.0)]), Some(false));
    let both = [("listener_upper_pedal", 1.0), ("listener_embellished_retardation", 1.0)];
    assert_eq!(offered_with(K_455, "168", at, d_major, &both), Some(true));
}

/// Whether a reading of `chord` is offered once settled at the slice that begins at `(bar, beat)` of the piece,
/// heard up to the bar `until`, with `listener_upper_pedal` at `value`; `None` without the corpus.
fn offered(id: &str, until: &str, at: (&str, f64), chord: Chord, value: f64) -> Option<bool> {
    offered_with(id, until, at, chord, &[("listener_upper_pedal", value)])
}

/// Whether a reading of `chord` is offered as `offered` tells, with the listener settings and those given.
fn offered_with(
    id: &str,
    until: &str,
    (bar, beat): (&str, f64),
    chord: Chord,
    settings: &[(&str, f64)],
) -> Option<bool> {
    let _searching = SEARCHING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let config = listener_config(settings);
    let rules = RuleSet::new(harmo::rules::default_rules(), &Weights::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<Label> = offered_at(&analysis, &slices, at, &config.settled());
    Some(offered.iter().any(|label| label.chord() == chord))
}

/// The settings of `--listener-state 1 --offer-by-states 1`, with those given.
fn listener_config(settings: &[(&str, f64)]) -> OfferConfig {
    let mut config = OfferConfig::default();
    set_setting(&mut config, "listener_state", 1.0);
    for &(name, value) in settings {
        set_setting(&mut config, name, value);
    }
    OfferConfig { offer_by_states: true, ..config }
}

/// The slice that begins at `start`, within a thousandth of a quarter note, as triplets fall between floats.
fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there")
}
