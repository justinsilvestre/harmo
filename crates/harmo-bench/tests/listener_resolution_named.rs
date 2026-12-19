//! On a beat whose notes state a whole triad over its root, the chord the voices move to is not proposed
//! (`listener_resolution_named`; docs/design/listener-state.md, "Notes outside the chord"), checked on the real score.
//! A target of its own, since the settings are seen by every search its process runs
//! (`search::listener::alternative`); its tests hold a lock while they search. It reads the corpus in `data/` and
//! passes without it.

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

const MADRIGAL_4_18: &str = "early-choral-monteverdi-claudio-madrigals-book-4-18";
const CHORALE_340: &str = "early-choral-bach-johann-sebastian-chorales-340";

/// Line-of-fifths spellings of the roots checked.
const D: i32 = 2;
const A: i32 = 3;
const E: i32 = 4;

/// Held while a test searches, since each search sets the process-wide alternatives as it starts.
static SEARCHING: Mutex<()> = Mutex::new(());

/// Monteverdi, madrigal 4/18, m. 57, beat 2: all five voices strike E–G–B over E3, each reached by step from the F
/// chord before, and G3 and B4 move on by step to the A minor chord of beat 3. A minor over E is no longer offered
/// on the beat as though they resolved into it; E minor still is.
#[test]
fn a_minor_over_e_is_not_offered_on_the_e_minor_beat_of_madrigal_4_18_m57() {
    let at = ("57", 2.0);
    assert_eq!(offered(MADRIGAL_4_18, "59", at, Chord::new(A, Quality::Minor), 3.0), Some(false));
    assert_eq!(offered(MADRIGAL_4_18, "59", at, Chord::new(A, Quality::Minor), 0.0), Some(true));
    assert_eq!(offered(MADRIGAL_4_18, "59", at, Chord::new(E, Quality::Minor), 3.0), Some(true));
}

/// Bach's chorale 340, m. 11, beat 3: A2–A3–C♯4–E4, the C♯ and E reached by step from the D and F before, which
/// move back to D and F on beat 4. D minor over A is no longer offered on the beat; A major still is.
#[test]
fn d_minor_over_a_is_not_offered_on_the_a_major_beat_of_chorale_340_m11() {
    let at = ("11", 3.0);
    assert_eq!(offered(CHORALE_340, "13", at, Chord::new(D, Quality::Minor), 3.0), Some(false));
    assert_eq!(offered(CHORALE_340, "13", at, Chord::new(D, Quality::Minor), 0.0), Some(true));
    assert_eq!(offered(CHORALE_340, "13", at, Chord::new(A, Quality::Major), 3.0), Some(true));
}

/// Whether a reading of `chord` is offered once settled at the slice that begins at `(bar, beat)` of the piece,
/// heard up to the bar `until`, with `listener_resolution_named` at `value`; `None` without the corpus.
fn offered(id: &str, until: &str, at: (&str, f64), chord: Chord, value: f64) -> Option<bool> {
    offered_with(id, until, at, chord, &[("listener_resolution_named", value)])
}

/// Whether a reading of `chord` is offered as `offered` tells, with those given.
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
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<Label> = offered_at(&analysis, &slices, at, &config.settled());
    Some(offered.iter().any(|label| label.chord() == chord))
}

/// The default settings, with those given.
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
