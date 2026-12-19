//! A chord gives way only once its neighbor tones, suspensions, retardations and appoggiaturas have resolved within
//! it, an unaccented neighbor tone or appoggiatura resolving at the slice where the next chord begins
//! (`listener_resolve_in_chord`; docs/design/listener-state.md, "Notes outside the chord"), checked on the real
//! score. A target of its own, since the settings are seen by every search its process runs
//! (`search::listener::alternative`); its tests hold a lock while they search. It reads the corpus in `data/` and
//! passes without it.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::label::Label;
use harmo_bench::manifest::Manifest;
use std::path::Path;
use std::sync::Mutex;

const CHORALE_007: &str = "early-choral-bach-johann-sebastian-chorales-007";
const CHORALE_341: &str = "early-choral-bach-johann-sebastian-chorales-341";

/// Held while a test searches, since each search sets the process-wide alternatives as it starts.
static SEARCHING: Mutex<()> = Mutex::new(());

/// Chorale 007, m. 23, beat 1: B–B–D♯–B struck over the B minor chord that some histories carry from m. 22 as iv in
/// F♯ minor. Its alto E, held into that chord from m. 22 and left by step down only after the chord gives way, is a
/// suspension that never resolves within it; iv in F♯ minor is still offered there, as without the setting, since a
/// chord the notes rule out gives way whatever its unresolved notes say (docs/design/listener-state.md, "A chord heard wrong").
#[test]
fn iv_in_f_sharp_minor_is_still_offered_over_the_unresolved_e_of_chorale_007_m23() {
    let at = ("23", 1.0);
    assert_eq!(offered(CHORALE_007, "25", at, "f#: iv", 1.0), Some(true));
    assert_eq!(offered(CHORALE_007, "25", at, "f#: iv", 0.0), Some(true));
}

/// Chorale 341, m. 7, beat 4.5: over E3, the soprano's F♯4 and the alto's D♯4 are unaccented neighbors of G♯4 and
/// E4, which return on m. 8, beat 1, where the chord changes to A–C♯–E–G♯. Their tones are heard before and after
/// them, so I in E major is still offered there.
#[test]
fn i_in_e_major_is_offered_under_the_unaccented_neighbors_of_chorale_341_m7() {
    let at = ("7", 4.5);
    assert_eq!(offered(CHORALE_341, "9", at, "E: I", 1.0), Some(true));
}

/// Whether a reading written `KEY: FIGURE` is offered once settled at the slice that begins at `(bar, beat)` of the
/// piece, heard up to the bar `until`, with `listener_resolve_in_chord` at `value`; `None` without the corpus.
fn offered(id: &str, until: &str, (bar, beat): (&str, f64), reading: &str, value: f64) -> Option<bool> {
    let _searching = SEARCHING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let mut config = OfferConfig::default();
    set_setting(&mut config, "listener_resolve_in_chord", value);
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<Label> = offered_at(&analysis, &slices, at, &config.settled());
    Some(offered.iter().any(|label| format!("{}: {}", label.key.name(), label.figure()) == reading))
}

/// The slice that begins at `start`, within a thousandth of a quarter note.
fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there")
}
