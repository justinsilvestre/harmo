//! Where the notes state another chord though no note outside the chord held is struck (decision 38 of
//! docs/design/listener-state.md), checked on the real score: with `listener_change_rootless`, a whole triad of the
//! held seventh chord's members that lacks its root, sounding while the root is silent, brings a change into play;
//! at 2, a seventh above the root of any chord held counts as a note outside it where the root is silent;
//! with `listener_change_struck_earlier`, so does a whole triad whose note outside the chord was struck earlier in
//! the chord and still sounds, where a note of the triad is struck. A target of its own, since the settings are
//! seen by every search its process runs (`search::listener::alternative`); its tests hold a lock while they
//! search. It reads the corpus in `data/` and passes without it.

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

const MADRIGAL_4_11: &str = "early-choral-monteverdi-claudio-madrigals-book-4-11";
const MADRIGAL_4_4: &str = "early-choral-monteverdi-claudio-madrigals-book-4-04";
const CHORALE_124: &str = "early-choral-bach-johann-sebastian-chorales-124";

/// Line-of-fifths spellings of the roots checked.
const C: i32 = 0;
const B: i32 = 5;
const F_SHARP: i32 = 6;

/// Held while a test searches, since each search sets the process-wide alternatives as it starts.
static SEARCHING: Mutex<()> = Mutex::new(());

/// Monteverdi, Madrigals Book 4 no. 11, m. 61: C major seventh, struck at m. 58 over E3, is not heard going on
/// through E3–G3–B3 at m. 59, beat 3, with C silent since m. 58, beat 4: the E minor triad states another chord,
/// and the bass then leaves E3.
#[test]
fn c_major_seventh_is_not_held_through_the_e_minor_triad_of_madrigal_4_11_m59() {
    let chord = Chord::new(C, Quality::MajorSeventh);
    let rootless = [("listener_change_rootless", 1.0)];
    assert_eq!(held(MADRIGAL_4_11, "63", ("61", 3.0), chord, &rootless), Some(false));
    assert_eq!(held(MADRIGAL_4_11, "63", ("61", 3.0), chord, &[]), Some(true));
}

/// Monteverdi, Madrigals Book 4 no. 4, m. 61: over the B diminished triad of m. 60, beat 2, G4 is struck on beat 3
/// with B2 under it and D5 on beat 4, so G–B–D is whole there with its G struck a slice before. With
/// `listener_change_struck_earlier` the change is in play, and the bass's leap to D3 on the downbeat lets B
/// diminished go.
#[test]
fn b_diminished_is_not_held_over_the_d_of_madrigal_4_4_m61() {
    let chord = Chord::new(B, Quality::Diminished);
    let earlier = [("listener_change_struck_earlier", 1.0)];
    assert_eq!(held(MADRIGAL_4_4, "63", ("61", 1.0), chord, &earlier), Some(false));
    assert_eq!(held(MADRIGAL_4_4, "63", ("61", 1.0), chord, &[]), Some(true));
}

/// Chorale 124, m. 6: F♯ minor, begun on beat 2 over the D major of the downbeat, is not kept through C♯–E–A on
/// the second half of beat 2 with F♯ silent. At 1, E counts as F♯ minor's seventh and no note outside it; at 2 a
/// seventh counts only beside its root, so A major states another chord.
#[test]
fn f_sharp_minor_is_not_kept_through_the_a_major_triad_of_chorale_124_m6() {
    let chord = Chord::new(F_SHARP, Quality::Minor);
    let at = |value| held(CHORALE_124, "8", ("6", 3.0), chord, &[("listener_change_rootless", value)]);
    assert_eq!(at(2.0), Some(false));
    assert_eq!(at(1.0), Some(true));
}

/// Whether a reading of `chord` is offered once settled at the slice that begins at `(bar, beat)` of the piece,
/// heard up to the bar `until`, with the listener settings and `settings`; `None` without the corpus.
fn held(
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

/// The settings of `--listener-state 1 --offer-by-states 1`, with `settings` on top.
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
