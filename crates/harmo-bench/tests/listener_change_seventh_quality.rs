//! A seventh above the root of the chord held counts as no note outside it in the test of a change only where it
//! makes a seventh chord of a quality the sources name (`listener_change_seventh_quality`; decision 38 of
//! docs/design/listener-state.md), checked on the real score: a major seventh over an augmented triad is a note
//! outside it, so the whole triad it completes states another chord. A target of its own, since the settings are
//! seen by every search its process runs (`search::listener::alternative`); its tests hold a lock while they
//! search. It reads the corpus in `data/` and passes without it.

use harmo::engine::ruleset::{Overrides, RuleSet};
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
const OP18_4_I: &str = "quartets-beethoven-ludwig-van-op018-no4-1";

/// Line-of-fifths spellings of the roots checked.
const C: i32 = 0;
const A_FLAT: i32 = -4;

/// Held while a test searches, since each search sets the process-wide alternatives as it starts.
static SEARCHING: Mutex<()> = Mutex::new(());

/// Monteverdi, Madrigals Book 4 no. 11, m. 45: C augmented is not held through E–G♯–B on the downbeat. B lies a
/// major seventh above C, and C–E–G♯–B is no seventh chord the sources name (KPA p. 218), so B is a note outside
/// the chord and the E major triad states another chord. Without the setting, B counts as C's seventh and C
/// augmented is offered there.
#[test]
fn c_augmented_is_not_held_through_the_e_major_triad_of_madrigal_4_11_m45() {
    let chord = Chord::new(C, Quality::Augmented);
    let quality = [("listener_change_seventh_quality", 1.0)];
    assert_eq!(held(MADRIGAL_4_11, "48", ("45", 1.0), chord, &quality), Some(false));
    assert_eq!(held(MADRIGAL_4_11, "48", ("45", 1.0), chord, &[]), Some(true));
}

/// Beethoven, op. 18 no. 4/i, m. 111: after F minor over F2, the C major chord of the downbeat is not heard as
/// A♭ augmented held with G as its major seventh, a quality no source names; G is a note outside it, and C–E–G
/// states another chord.
#[test]
fn a_flat_augmented_is_not_held_through_the_c_major_triad_of_op18_4_i_m111() {
    let chord = Chord::new(A_FLAT, Quality::Augmented);
    let quality = [("listener_change_seventh_quality", 1.0)];
    assert_eq!(held(OP18_4_I, "114", ("111", 1.0), chord, &quality), Some(false));
    assert_eq!(held(OP18_4_I, "114", ("111", 1.0), chord, &[]), Some(true));
}

/// Whether a reading of `chord` is offered once settled at the slice that begins at `(bar, beat)` of the piece,
/// heard up to the bar `until`, with `settings`; `None` without the corpus.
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
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<Label> = offered_at(&analysis, &slices, at, &config.settled());
    Some(offered.iter().any(|label| label.chord() == chord))
}

/// The default settings, with `settings` on top.
fn listener_config(settings: &[(&str, f64)]) -> OfferConfig {
    let mut config = OfferConfig::default();
    for &(name, value) in settings {
        set_setting(&mut config, name, value);
    }
    config
}

/// The slice that begins at `start`, within a thousandth of a quarter note, as triplets fall between floats.
fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there")
}
