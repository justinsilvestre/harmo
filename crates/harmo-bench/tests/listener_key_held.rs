//! Where every history would end at a slice, each holds its key through it with no chord heard and goes on in that
//! key with a new chord (`search::listener::key_held`; docs/design/listener-state.md, "The key held", decision 45),
//! checked on the real score. A target of its own, since the settings are seen by every search its
//! process runs (`search::listener::alternative`); its tests hold a lock while they search. It reads the corpus in
//! `data/` and passes without it.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_bench::manifest::Manifest;
use std::path::Path;
use std::sync::Mutex;

const WIEGENLIED: &str = "openscore-liedercorpus-lang-josephine-6-lieder-op-26-1-wiegenlied";

/// Line-of-fifths spelling of the tonic checked.
const E_FLAT: i32 = -3;

/// Held while a test searches, since each search sets the process-wide alternatives as it starts.
static SEARCHING: Mutex<()> = Mutex::new(());

/// Lang's Wiegenlied op. 26 no. 1, m. 33, beat 3: E♭2–A♭3–B♭3–E♭4 in E♭ major, with a free anticipation answered
/// only by the next chord (`listener_anticipation` 3). The A♭ struck again fits no kind of nonchord tone under any
/// chord, so no chord fits the notes and every history ended; the search began again as at the opening and offered
/// nothing until m. 36. Holding the key through the slice offers nothing there, as no chord is heard, and keeps
/// E♭ major, as V65 at m. 34.
#[test]
fn e_flat_major_stays_offered_at_m34_of_wiegenlied() {
    let e_flat = Key { tonic: E_FLAT, mode: Mode::Major };
    let wanted = |label: &Label| label.key == e_flat;
    assert_eq!(offered(WIEGENLIED, "36", ("33", 3.0), &|_| true), Some(false));
    assert_eq!(offered(WIEGENLIED, "36", ("34", 1.0), &wanted), Some(true));
}

/// Whether a reading that `wanted` accepts is offered once settled at the slice that begins at `(bar, beat)` of the
/// piece, heard up to the bar `until`, with `listener_rehear` at 1 and `listener_anticipation` at 3; `None` without
/// the corpus.
fn offered(id: &str, until: &str, (bar, beat): (&str, f64), wanted: &dyn Fn(&Label) -> bool) -> Option<bool> {
    let _searching = SEARCHING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let mut config = OfferConfig::default();
    set_setting(&mut config, "listener_rehear", 1.0);
    set_setting(&mut config, "listener_anticipation", 3.0);
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<Label> = offered_at(&analysis, &slices, at, &config.settled());
    Some(offered.iter().any(wanted))
}

/// The slice that begins at `start`, within a thousandth of a quarter note, as triplets fall between floats.
fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there")
}
