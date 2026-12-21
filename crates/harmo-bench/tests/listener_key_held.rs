//! Where every history would end at a slice, each holds its key through it with no chord heard and goes on in that
//! key with a new chord (`search::listener::key_held`; docs/design/listener-state.md, "The key held", decision 45),
//! checked on the real score. A target of its own, since the settings are seen by every search its
//! process runs (`search::listener::alternative`); its tests hold a lock while they search. It reads the corpus in
//! `data/` and passes without it.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::offered_at;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_bench::manifest::Manifest;
use std::path::Path;
use std::sync::Mutex;

const OP135_I: &str = "quartets-beethoven-ludwig-van-op135-1";

/// Line-of-fifths spelling of the tonic checked.
const F: i32 = -1;

/// Held while a test searches, since each search sets the process-wide alternatives as it starts.
static SEARCHING: Mutex<()> = Mutex::new(());

/// Beethoven's op. 135, i, m. 170, beat 1: D♯3 struck under B♭5, where no chord fits the notes after any history, so
/// every history ended and the search began again as at the opening, which offered nothing until beat 2. Holding the
/// key through the slice offers nothing there, as no chord is heard, and keeps F major half a beat later, as V65 (C7
/// over E3).
#[test]
fn f_major_stays_offered_after_the_chordless_slice_of_op135() {
    let f_major = Key { tonic: F, mode: Mode::Major };
    let wanted = |label: &Label| label.key == f_major;
    assert_eq!(offered(OP135_I, "176", ("170", 1.0), &|_| true), Some(false));
    assert_eq!(offered(OP135_I, "176", ("170", 1.5), &wanted), Some(true));
}

/// Whether a reading that `wanted` accepts is offered once settled at the slice that begins at `(bar, beat)` of the
/// piece, heard up to the bar `until`; `None` without the corpus.
fn offered(id: &str, until: &str, (bar, beat): (&str, f64), wanted: &dyn Fn(&Label) -> bool) -> Option<bool> {
    let _searching = SEARCHING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let config = OfferConfig::default();
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<Label> = offered_at(&analysis, &slices, at, &config.settled());
    Some(offered.iter().any(wanted))
}

/// The slice that begins at `start`, within a thousandth of a quarter note, as triplets fall between floats.
fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there")
}
