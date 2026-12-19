//! A chord kept through another chord the notes state, whose change has not settled where its history opens a new
//! chord (`listener_change_unsettled`; docs/design/listener-state.md, decision 9), checked on the real score: where
//! the notes rule out the chord kept as the next chord opens, it gives way all the same, so it is still offered at
//! the moments of that other chord; and the chord the notes state there is offered. A
//! target of its own, since the setting is seen by every search its process runs (`search::listener::alternative`).
//! It reads the corpus in `data/` and passes without it.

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

const OP_101_1: &str = "piano-sonatas-beethoven-ludwig-van-op101-1";
const K_309_2: &str = "piano-sonatas-mozart-wolfgang-amadeus-k309-2";
const CHORALE_254: &str = "early-choral-bach-johann-sebastian-chorales-254";
const CHORALE_227: &str = "early-choral-bach-johann-sebastian-chorales-227";

/// The values of `listener_change_unsettled` checked: every change, and the narrower reading at 5.
const VALUES: [f64; 2] = [1.0, 5.0];

/// Line-of-fifths spellings of the roots checked.
const C: i32 = 0;
const F: i32 = -1;
const G: i32 = 1;
const F_SHARP: i32 = 6;
const C_SHARP: i32 = 7;
const E_SHARP: i32 = 11;

/// Op. 101/i, m. 68: the diminished seventh on E♯ of m. 67 goes to F♯–A–C♯ over F♯2, come by step from E♯2, and the
/// bass then stops and the music goes on to A major at the next beat: E♯–G♯–B–D never returns.
/// The history that keeps it hears it ruled out where the next chord opens, and a chord the notes rule out gives way
/// whatever the change in play says (docs/design/listener-state.md, "A chord heard wrong"), so that history goes on
/// and the diminished seventh kept through F♯ minor is still offered, beside F♯ minor.
#[test]
fn the_diminished_seventh_is_still_kept_through_the_deceptive_vi_of_op_101_i_m68() {
    for value in VALUES {
        let offered = offered_with_setting(OP_101_1, "71", ("68", 2.0), value);
        let kept = offered.as_ref().map(|labels| has_chord(labels, E_SHARP, Quality::DiminishedSeventh));
        let stated = offered.as_ref().map(|labels| has_chord(labels, F_SHARP, Quality::Minor));
        assert_eq!((kept, stated), (Some(true), Some(true)), "at {value}");
    }
}

/// K. 309/ii, m. 59: C♯–E–G goes on to the cadential six-four over G3, come by step from F3, and G7 over it; the
/// next chord opens over the G3 held, and C♯–E–G never returns.
/// The history that keeps it hears it ruled out where the next chord opens, and a chord the notes rule out gives way
/// whatever the change in play says (docs/design/listener-state.md, "A chord heard wrong"), so that history goes on
/// and C♯–E–G kept through G7 is still offered, beside G7.
#[test]
fn the_c_sharp_triad_is_still_kept_through_the_dominant_seventh_of_k_309_ii_m59() {
    for value in VALUES {
        let offered = offered_with_setting(K_309_2, "62", ("59", 3.5), value);
        let kept = offered.as_ref().map(|labels| has_chord(labels, C_SHARP, Quality::Diminished));
        let stated = offered.as_ref().map(|labels| has_chord(labels, G, Quality::DominantSeventh));
        assert_eq!((kept, stated), (Some(true), Some(true)), "at {value}");
    }
}

/// Chorale 254, m. 5, beat 4: a C chord before it is kept through the F major triad the notes state there over a bass
/// come by step, and the next chord opens without C returning.
/// The history that keeps it hears it ruled out where the next chord opens, and a chord the notes rule out gives way
/// whatever the change in play says (docs/design/listener-state.md, "A chord heard wrong"), so that history goes on
/// and C kept through F major is still offered, beside F major.
#[test]
fn a_c_chord_is_still_kept_through_the_f_chord_of_chorale_254_m5() {
    for value in VALUES {
        let offered = offered_with_setting(CHORALE_254, "8", ("5", 4.0), value);
        let kept = offered.as_ref().map(|labels| {
            has_chord(labels, C, Quality::Major) || has_chord(labels, C, Quality::DominantSeventh)
        });
        let stated = offered.as_ref().map(|labels| has_chord(labels, F, Quality::Major));
        assert_eq!((kept, stated), (Some(true), Some(true)), "at {value}");
    }
}

/// Chorale 227, m. 7, beat 4: F3–A–C goes to C–E–G over E3, come by step, and the bass leaves E3 by step for F♯3
/// under D7 at m. 8: at 5, a bass that leaves by step lets F major go on, and it is still heard at the half beat.
#[test]
fn f_major_is_still_heard_over_the_e_of_chorale_227_m7_at_5() {
    let offered = offered_with_setting(CHORALE_227, "10", ("7", 4.5), 5.0);
    let held = offered.map(|labels| has_chord(&labels, F, Quality::Major));
    assert_eq!(held, Some(true));
}

fn has_chord(labels: &[Label], root: i32, quality: Quality) -> bool {
    labels.iter().any(|label| label.chord() == Chord::new(root, quality))
}

/// The readings offered once settled at the slice sounding at `(bar, beat)` of the piece, heard up to the bar
/// `until`, by the search with `listener_change_unsettled` at `value`; `None` without the corpus.
fn offered_with_setting(id: &str, until: &str, (bar, beat): (&str, f64), value: f64) -> Option<Vec<Label>> {
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_sounding(&slices, bar_start(bar) + beat - 1.0);
    let config = listener_config(value);
    let _searching = SEARCHING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    Some(offered_at(&analysis, &slices, at, &config.settled()))
}

/// The settings of `--listener-change-unsettled VALUE`.
fn listener_config(value: f64) -> OfferConfig {
    let mut config = OfferConfig::default();
    set_setting(&mut config, "listener_change_unsettled", value);
    config
}

/// The slice sounding at the time `at`, in quarter notes.
fn slice_sounding(slices: &[Slice], at: f64) -> usize {
    slices.iter().rposition(|slice| slice.start <= at + 1e-6).expect("a slice sounds there")
}
