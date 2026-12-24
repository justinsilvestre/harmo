//! A chord gives way only once its neighbor tones, suspensions, retardations and appoggiaturas have resolved within
//! it, an unaccented neighbor tone or appoggiatura resolving at the slice where the next chord begins, and a passing
//! tone moves to a note outside the chord of any kind, as any tone does where the notes state no chord
//! (docs/design/listener-state.md, "Notes outside the chord"),
//! checked on the real score. It reads the corpus in `data/` and passes without it.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::chosen_at;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::label::Label;
use harmo_bench::manifest::Manifest;
use std::path::Path;

const CHORALE_007: &str = "early-choral-bach-johann-sebastian-chorales-007";
const CHORALE_341: &str = "early-choral-bach-johann-sebastian-chorales-341";
const MADRIGAL_4_6: &str = "early-choral-monteverdi-claudio-madrigals-book-4-06";
const WETTERFAHNE: &str = "openscore-liedercorpus-schubert-franz-winterreise-d-911-02-die-wetterfahne";
const PURCELL_Z807: &str = "variations-and-grounds-purcell-henry-sonata-z807";

/// Chorale 007, m. 23, beat 1: B–B–D♯–B struck over the B minor chord that some histories carry from m. 22 as vi in
/// D major. Its alto E, held into that chord from m. 22 and left by step down only after the chord gives way, is a
/// suspension that never resolves within it; vi in D major is still held there, since a chord the notes rule
/// out gives way whatever its unresolved notes say (docs/design/listener-state.md, "A chord heard wrong").
#[test]
fn vi_in_d_major_is_still_held_over_the_unresolved_e_of_chorale_007_m23() {
    let at = ("23", 1.0);
    if let Some(found) = given(CHORALE_007, "25", at, "D: vi") {
        assert!(found);
    }
}

/// Chorale 341, m. 7, beat 4.5: over E3, the soprano's F♯4 and the alto's D♯4 are unaccented neighbors of G♯4 and
/// E4, which return on m. 8, beat 1, where the chord changes to A–C♯–E–G♯. Their tones are heard before and after
/// them, so I in E major is still held there.
#[test]
fn i_in_e_major_is_held_under_the_unaccented_neighbors_of_chorale_341_m7() {
    let at = ("7", 4.5);
    if let Some(found) = given(CHORALE_341, "9", at, "E: I") {
        assert!(found);
    }
}

/// Madrigal 4/6, m. 5, beat 2.5: over D, the upper voice moves A4–G4–F4 and returns to G4 on beat 3, where the
/// bass moves to B♭. Under the D major triad the G is a passing tone from A, moving to F, the lower neighbor of the
/// G that returns where the chord changes: the tones a passing tone connects may be nonchord tones themselves
/// (KPA p. 187), so V in G minor is still held there.
#[test]
fn v_in_g_minor_is_held_under_the_passing_g_of_madrigal_4_6_m5() {
    let at = ("5", 2.5);
    if let Some(found) = given(MADRIGAL_4_6, "7", at, "g: V") {
        assert!(found);
    }
}

/// Die Wetterfahne, m. 9, beat 2.5: the piano's octave line E–D–C–F–E–D♯ states no chord. Under the Italian sixth
/// that the line implies from m. 8, the E on the downbeat moves to D, another note outside the chord; where the notes
/// state no chord no complete harmony waits on its resolution (KPA pp. 153, 213), so the sixth goes on and is
/// held as the line reaches F.
#[test]
fn the_italian_sixth_is_held_over_the_bare_line_of_die_wetterfahne_m9() {
    let at = ("9", 2.5);
    if let Some(found) = given(WETTERFAHNE, "11", at, "a: It6") {
        assert!(found);
    }
}

/// Purcell's Sonata Z. 807, m. 93, beat 2: two voices, E♭3 held under C5–C♯5–B4–C♯5, state no chord. The C on the
/// downbeat, outside the Italian sixth on E♭, moves to C♯; in two voices the chord is implied, not stated, so the
/// sixth is held there.
#[test]
fn the_italian_sixth_is_held_over_two_voices_of_purcell_z807_m93() {
    let at = ("93", 2.0);
    if let Some(found) = given(PURCELL_Z807, "95", at, "g: It6") {
        assert!(found);
    }
}

/// Whether the search gives a reading written `KEY: FIGURE`, whatever it costs to believe, once settled at the slice that
/// begins at `(bar, beat)` of the piece, heard up to the bar `until`; `None` without the corpus.
fn given(id: &str, until: &str, (bar, beat): (&str, f64), reading: &str) -> Option<bool> {
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id).expect("the piece is in the manifest");
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let config = OfferConfig::default();
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    let chosen: Vec<Label> = chosen_at(&analysis, &slices, at, &config.settled());
    Some(chosen.iter().any(|label| format!("{}: {}", label.key.name(), label.figure()) == reading))
}

/// The slice that begins at `start`, within a thousandth of a quarter note.
fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there")
}
