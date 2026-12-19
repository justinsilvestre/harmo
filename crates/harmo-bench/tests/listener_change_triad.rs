//! Where the notes state another chord though no note outside the chord held is struck (decision 38 of
//! docs/design/listener-state.md), checked on the real score: a whole triad of the held seventh
//! chord's members that lacks its root, sounding while the root is silent, brings a change into play. A target of
//! its own, since the settings are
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
const CHORALE_124: &str = "early-choral-bach-johann-sebastian-chorales-124";
const HEURES_4: &str = "openscore-liedercorpus-holmes-augusta-mary-anne-les-heures-4-lheure-dazur";
const OP135_4: &str = "quartets-beethoven-ludwig-van-op135-4";

/// Line-of-fifths spellings of the roots checked.
const C: i32 = 0;
const F_SHARP: i32 = 6;
const G_SHARP: i32 = 8;

/// Held while a test searches, since each search sets the process-wide alternatives as it starts.
static SEARCHING: Mutex<()> = Mutex::new(());

/// Monteverdi, Madrigals Book 4 no. 11, m. 61: C major seventh, struck at m. 58 over E3, is not heard going on
/// through E3–G3–B3 at m. 59, beat 3, with C silent since m. 58, beat 4: the E minor triad states another chord,
/// and the bass then leaves E3.
#[test]
fn c_major_seventh_is_not_held_through_the_e_minor_triad_of_madrigal_4_11_m59() {
    let chord = Chord::new(C, Quality::MajorSeventh);
    assert_eq!(held(MADRIGAL_4_11, "63", ("61", 3.0), chord, &[]), Some(false));
}

/// Chorale 124, m. 6: F♯ minor, begun on beat 2 over the D major of the downbeat, is not kept through C♯–E–A on
/// the second half of beat 2 with F♯ silent: E counts as F♯ minor's seventh and no note outside it, though its
/// root is silent, so the A major triad states no other chord.
#[test]
fn f_sharp_minor_is_kept_through_the_a_major_triad_of_chorale_124_m6() {
    let chord = Chord::new(F_SHARP, Quality::Minor);
    assert_eq!(held(CHORALE_124, "8", ("6", 3.0), chord, &[]), Some(true));
}

/// Holmes, Les heures 4, m. 13: B3–D♯4–G♯4 struck over the F♯2 held on beat 2 is G♯ minor seventh over F♯, and
/// the half beat after it B–D♯–F♯ is struck with G♯ silent. The B major triad states another chord, and
/// the bass then leaves F♯2; the history that heard the seventh chord may open the B major chord there, so the
/// seventh chord of beat 2 is still offered.
#[test]
fn g_sharp_minor_seventh_goes_on_to_the_b_major_triad_of_les_heures_4_m13() {
    let chord = Chord::new(G_SHARP, Quality::MinorSeventh);
    assert_eq!(held(HEURES_4, "16", ("13", 2.0), chord, &[]), Some(true));
}

/// Beethoven, op. 135/iv, m. 68: F♯2–A3–C♯4–E5 on the downbeat is F♯ minor seventh, and A3–C♯4 struck over E2 on
/// beat 3, with E5 held and F♯ silent, is the A major triad over its fifth. F♯ minor seventh is offered on the
/// downbeat and not on beat 3.
#[test]
fn f_sharp_minor_seventh_gives_way_to_the_a_major_triad_of_op135_iv_m68() {
    let chord = Chord::new(F_SHARP, Quality::MinorSeventh);
    assert_eq!(held(OP135_4, "71", ("68", 1.0), chord, &[]), Some(true));
    assert_eq!(held(OP135_4, "71", ("68", 3.0), chord, &[]), Some(false));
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
