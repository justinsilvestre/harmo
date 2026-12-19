//! Where a struck note outside the chord may be a nonchord tone (docs/design/listener-state.md, "Notes outside the
//! chord"), checked on the real score: a bass struck on a strong beat under other notes is no neighbor tone,
//! appoggiatura, escape tone or incomplete neighbor (`listener_struck_bass`), and an anticipation comes on a weaker
//! beat than the note it moves to, after its chord has begun (`listener_anticipation`). At each place the chord the
//! rule takes away is offered without the setting and not with it, and the chord the experts hear is still offered.
//! A target of its own, since the settings are seen by every search its process runs
//! (`search::listener::alternative`). It reads the corpus in `data/` and passes without it.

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

/// Held by each search of this file: the trial settings are process-wide, and the tests run in threads.
static SEARCHING: Mutex<()> = Mutex::new(());

const CHORALE_304: &str = "early-choral-bach-johann-sebastian-chorales-304";
const CHORALE_007: &str = "early-choral-bach-johann-sebastian-chorales-007";
const PRELUDE_20: &str = "keyboard-other-chopin-frederic-preludes-op-28-20";
const K398: &str = "variations-and-grounds-mozart-wolfgang-amadeus-k398";

/// Line-of-fifths spellings of the roots checked.
const C: i32 = 0;
const D: i32 = 2;
const E_FLAT: i32 = -3;
const B_FLAT: i32 = -2;
const G: i32 = 1;
const F_SHARP: i32 = 6;

/// Chorale 304, m. 11, beat 1: every voice strikes B♭–D–F over a bass that leaps F–B♭. Without the setting the
/// D minor chord begun at m. 10, beat 3 goes on, the bass B♭ heard as an appoggiatura.
#[test]
fn no_d_minor_chord_goes_on_over_the_struck_b_flat_bass_of_chorale_304_m11() {
    let at = ("11", 1.0);
    let without = offered(CHORALE_304, "12", at, &[]);
    let with = offered(CHORALE_304, "12", at, &[("listener_struck_bass", 2.0)]);
    assert_eq!(without.as_ref().map(|labels| has(labels, D, Quality::Minor)), Some(true));
    assert_eq!(with.as_ref().map(|labels| has(labels, D, Quality::Minor)), Some(false));
    assert_eq!(with.as_ref().map(|labels| has(labels, B_FLAT, Quality::Major)), Some(true));
}

/// Chorale 007, m. 22, beat 3: every voice strikes F♯–B–E–C♯, the dominant seventh of B minor over its root.
/// Without the setting the G major chord struck at m. 22, beat 2 goes on, the F♯ heard as a nonchord tone.
#[test]
fn no_g_chord_goes_on_over_the_struck_f_sharp_bass_of_chorale_007_m22() {
    let at = ("22", 3.0);
    let without = offered(CHORALE_007, "24", at, &[]);
    let with = offered(CHORALE_007, "24", at, &[("listener_struck_bass", 2.0)]);
    assert_eq!(without.as_ref().map(|labels| has(labels, G, Quality::Major)), Some(true));
    assert_eq!(with.as_ref().map(|labels| has(labels, G, Quality::Major)), Some(false));
    assert_eq!(with.as_ref().map(|labels| has(labels, F_SHARP, Quality::DominantSeventh)), Some(true));
}

/// Chopin's op. 28/20, m. 11, beat 1: C4 is struck with E♭ and G, the C minor chord in first inversion. Without
/// the setting the C is heard as an anticipation and an E♭ major chord comes in.
#[test]
fn no_e_flat_chord_takes_the_struck_c_of_prelude_20_m11_as_an_anticipation() {
    let at = ("11", 1.0);
    let without = offered(PRELUDE_20, "13", at, &[]);
    let with = offered(PRELUDE_20, "13", at, &[("listener_anticipation", 1.0)]);
    assert_eq!(without.as_ref().map(|labels| has(labels, E_FLAT, Quality::Major)), Some(true));
    assert_eq!(with.as_ref().map(|labels| has(labels, E_FLAT, Quality::Major)), Some(false));
    assert_eq!(with.as_ref().map(|labels| has(labels, C, Quality::Minor)), Some(true));
}

/// Mozart's K. 398, m. 65, beat 3: over C3 the upper line falls B♭–A–G an octave apart, B♭5–B♭4–A5–A4–G5–G4. The A5
/// leaps to A4, its own pitch class, so its line goes on in the A4 and it anticipates nothing: timing it as an
/// anticipation struck where the chord begins ruled out the dominant seventh the experts hear.
#[test]
fn the_dominant_seventh_of_k398_m65_goes_on_under_its_line_falling_in_octaves() {
    let with = offered(K398, "67", ("65", 3.0), &[("listener_anticipation", 3.0), ("listener_rehear", 1.0)]);
    assert_eq!(with.as_ref().map(|labels| has(labels, C, Quality::DominantSeventh)), Some(true));
}

/// Reports whether a reading offered names the chord of `quality` on `root`.
fn has(labels: &[Label], root: i32, quality: Quality) -> bool {
    labels.iter().any(|label| label.chord() == Chord::new(root, quality))
}

/// The readings offered once settled at the slice that begins at `(bar, beat)` of the piece, heard up to the bar
/// `until`, by the search with the settings given; `None` without the corpus.
fn offered(id: &str, until: &str, (bar, beat): (&str, f64), settings: &[(&str, f64)]) -> Option<Vec<Label>> {
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let mut config = OfferConfig::default();
    for (name, value) in settings {
        set_setting(&mut config, name, *value);
    }
    let _searching = SEARCHING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    Some(offered_at(&analysis, &slices, at, &config.settled()))
}

fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-6).expect("a slice begins there")
}
