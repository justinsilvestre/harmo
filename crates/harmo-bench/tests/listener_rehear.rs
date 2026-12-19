//! A history whose chord the notes rule out goes on with a new chord in the keys it holds, whatever the tests that
//! keep a chord from giving way say (`listener_rehear`; docs/design/listener-state.md, "Where the chord changes"),
//! checked on the real score. A target of its own, since the settings are seen by every search its process runs
//! (`search::listener::alternative`); its tests hold a lock while they search. It reads the corpus in `data/` and
//! passes without it.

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

const MADRIGAL_3_20: &str = "early-choral-monteverdi-claudio-madrigals-book-3-20";

/// Line-of-fifths spellings of the tonics and roots checked.
const G: i32 = 1;
const C: i32 = 0;

/// Held while a test searches, since each search sets the process-wide alternatives as it starts.
static SEARCHING: Mutex<()> = Mutex::new(());

/// Monteverdi's madrigal 3/20, m. 19: D–F–A after the B♭ major of m. 18. With a change still in play keeping the
/// chord before from giving way (`listener_change_unsettled` 5), the histories holding G minor could neither carry
/// their chord on nor open a new one, and G minor was lost; rehearing keeps it, as i in G minor's key.
#[test]
fn g_minor_stays_offered_at_m19_of_madrigal_3_20() {
    let g_minor = Key { tonic: G, mode: Mode::Minor };
    let wanted = |label: &Label| label.key == g_minor;
    assert_eq!(offered(MADRIGAL_3_20, "21", ("19", 1.0), &wanted, 1.0), Some(true));
    assert_eq!(offered(MADRIGAL_3_20, "21", ("19", 1.0), &wanted, 0.0), Some(false));
}

/// The same madrigal, m. 55, beat 3: A♭–E♭–C over A♭2 after the B♭ major triad. C minor, lost in the same way, is
/// kept by rehearing.
#[test]
fn c_minor_stays_offered_at_m55_of_madrigal_3_20() {
    let c_minor = Key { tonic: C, mode: Mode::Minor };
    let wanted = |label: &Label| label.key == c_minor;
    assert_eq!(offered(MADRIGAL_3_20, "58", ("55", 3.0), &wanted, 1.0), Some(true));
    assert_eq!(offered(MADRIGAL_3_20, "58", ("55", 3.0), &wanted, 0.0), Some(false));
}

/// Whether a reading that `wanted` accepts is offered once settled at the slice that begins at `(bar, beat)` of the
/// piece, heard up to the bar `until`, with `listener_change_unsettled` at 5 and `listener_rehear` at `value`;
/// `None` without the corpus.
fn offered(
    id: &str,
    until: &str,
    (bar, beat): (&str, f64),
    wanted: &dyn Fn(&Label) -> bool,
    value: f64,
) -> Option<bool> {
    let _searching = SEARCHING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let mut config = OfferConfig::default();
    set_setting(&mut config, "listener_change_unsettled", 5.0);
    set_setting(&mut config, "listener_rehear", value);
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<Label> = offered_at(&analysis, &slices, at, &config.settled());
    Some(offered.iter().any(wanted))
}

/// The slice that begins at `start`, within a thousandth of a quarter note, as triplets fall between floats.
fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there")
}
