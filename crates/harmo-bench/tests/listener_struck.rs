//! Where a struck note outside the chord may be a nonchord tone (docs/design/listener-state.md, "Notes outside the
//! chord", by where a kind comes), checked on the real score: a bass struck on a beat under other notes is no
//! neighbor tone, appoggiatura, escape tone or incomplete neighbor, and an anticipation comes on a weaker beat than
//! the note it moves to, after its chord has begun; a tone struck again at its own pitch while the chord goes on is
//! the tone held on, unless struck again on a stronger beat, with no move to another pitch heard, or together with
//! another tone struck again, a sonority restated. At each place the chord the rule takes away is not offered, and the chord the experts hear is. It reads the corpus in `data/` and passes without it.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::offered_at;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::label::Label;
use harmo_bench::manifest::Manifest;
use std::path::Path;

const CHORALE_304: &str = "early-choral-bach-johann-sebastian-chorales-304";
const CHORALE_007: &str = "early-choral-bach-johann-sebastian-chorales-007";
const PRELUDE_20: &str = "keyboard-other-chopin-frederic-preludes-op-28-20";
const MADRIGAL_4_5: &str = "early-choral-monteverdi-claudio-madrigals-book-4-05";
const OP_18_6_IV: &str = "quartets-beethoven-ludwig-van-op018-no6-4";
const OP_101_I: &str = "piano-sonatas-beethoven-ludwig-van-op101-1";
const OP_18_6_II: &str = "quartets-beethoven-ludwig-van-op018-no6-2";
const ICH_GROLLE_NICHT: &str =
    "openscore-liedercorpus-schumann-robert-dichterliebe-op-48-07-ich-grolle-nicht";

/// Line-of-fifths spellings of the roots checked.
const C: i32 = 0;
const E: i32 = 4;
const C_SHARP: i32 = 7;
const D: i32 = 2;
const E_FLAT: i32 = -3;
const B_FLAT: i32 = -2;
const G: i32 = 1;
const F_SHARP: i32 = 6;
const G_SHARP: i32 = 8;

/// Chorale 304, m. 11, beat 1: every voice strikes B♭–D–F over a bass that leaps F–B♭. The D minor chord begun at
/// m. 10, beat 3 does not go on over it, the bass B♭ heard as an appoggiatura.
#[test]
fn no_d_minor_chord_goes_on_over_the_struck_b_flat_bass_of_chorale_304_m11() {
    let offered = offered(CHORALE_304, "12", ("11", 1.0));
    assert_eq!(offered.as_ref().map(|labels| has(labels, D, Quality::Minor)), Some(false));
    assert_eq!(offered.as_ref().map(|labels| has(labels, B_FLAT, Quality::Major)), Some(true));
}

/// Chorale 007, m. 22, beat 3: every voice strikes F♯–B–E–C♯, the dominant seventh of B minor over its root. The
/// G major chord struck at m. 22, beat 2 does not go on over it, the F♯ heard as a nonchord tone.
#[test]
fn no_g_chord_goes_on_over_the_struck_f_sharp_bass_of_chorale_007_m22() {
    let offered = offered(CHORALE_007, "24", ("22", 3.0));
    assert_eq!(offered.as_ref().map(|labels| has(labels, G, Quality::Major)), Some(false));
    assert_eq!(offered.as_ref().map(|labels| has(labels, F_SHARP, Quality::DominantSeventh)), Some(true));
}

/// Chopin's op. 28/20, m. 11, beat 1: C4 is struck with E♭ and G, the C minor chord in first inversion. The C is not
/// heard as an anticipation, and no E♭ major chord comes in.
#[test]
fn no_e_flat_chord_takes_the_struck_c_of_prelude_20_m11_as_an_anticipation() {
    let offered = offered(PRELUDE_20, "13", ("11", 1.0));
    assert_eq!(offered.as_ref().map(|labels| has(labels, E_FLAT, Quality::Major)), Some(false));
    assert_eq!(offered.as_ref().map(|labels| has(labels, C, Quality::Minor)), Some(true));
}

/// Beethoven's op. 18/6/iv, m. 17: the four instruments strike C3–A3–D♯4–F♯4 on the downbeat and again on beats
/// 2 and 2.5, a diminished seventh chord, none of whose lines moves to another pitch within the look-ahead. No move
/// heard, no tone held on (docs/design/listener-state.md, "A tone struck again"): so no G minor chord goes on over
/// them, and the diminished seventh chord on F♯ is offered.
#[test]
fn no_g_minor_chord_goes_on_over_the_tones_struck_again_of_op_18_6_iv_m17() {
    let offered = offered(OP_18_6_IV, "19", ("17", 1.0));
    assert_eq!(offered.as_ref().map(|labels| has(labels, G, Quality::Minor)), Some(false));
    assert_eq!(offered.as_ref().map(|labels| has(labels, F_SHARP, Quality::DiminishedSeventh)), Some(true));
}

/// Beethoven's op. 101/i, m. 42: over the F♯ pedal, the A5 struck on the downbeat is struck again through the bar, as
/// is the C♯5 below it, and the A5's line moves to no other pitch within the look-ahead. No move heard, no tone held
/// on: so no G♯ half-diminished seventh chord goes on over them, and the F♯ minor chord is offered.
#[test]
fn no_half_diminished_chord_goes_on_over_the_tones_struck_again_of_op_101_i_m42() {
    let offered = offered(OP_101_I, "44", ("42", 1.0));
    assert_eq!(
        offered.as_ref().map(|labels| has(labels, G_SHARP, Quality::HalfDiminishedSeventh)),
        Some(false)
    );
    assert_eq!(offered.as_ref().map(|labels| has(labels, F_SHARP, Quality::Minor)), Some(true));
}

/// Madrigal 4/5, mm. 42–43: B♭–D–F on m. 42, beat 1, then F major on beat 4, where an inner voice moves F4–E4 on
/// beat 4.5, strikes the E4 again on m. 43, beat 1, and goes on down to D4 and C4. Heard under F major, the E is no
/// anticipation: struck again while the chord goes on, it is the E held on, a passing tone. So the histories in F
/// major go on, and IV in F major, the chord the expert hears on m. 42, beat 1, is offered.
#[test]
fn iv_in_f_is_offered_before_the_passing_tone_struck_again_of_madrigal_4_5_m42() {
    let offered = offered(MADRIGAL_4_5, "44", ("42", 1.0));
    assert_eq!(offered.as_ref().map(|labels| names(labels, "F: IV")), Some(true));
}

/// Beethoven's op. 18/6/ii, m. 39, beat 2.5: over the B♭ pedal struck again, the upper strings strike G3–B♭3–E♭4,
/// then G♭3–A3–E♭4 on beat 2.75, the cello striking B♭2 again with them. The E♭4 is struck again together with the
/// B♭2, a sonority restated, so it is not held on to its step down to D4 on m. 40 (docs/design/listener-state.md,
/// "A tone struck again"): no B♭ dominant seventh chord goes on over the E♭, and the E♭ major chord is offered.
#[test]
fn no_dominant_seventh_goes_on_over_the_sonority_struck_again_of_op_18_6_ii_m39() {
    let offered = offered(OP_18_6_II, "41", ("39", 2.5));
    assert_eq!(offered.as_ref().map(|labels| has(labels, B_FLAT, Quality::DominantSeventh)), Some(false));
    assert_eq!(offered.as_ref().map(|labels| has(labels, E_FLAT, Quality::Major)), Some(true));
}

/// Schumann's "Ich grolle nicht", m. 18: over A♯ in the bass, the piano strikes G3–C♯4–E4 four times, a
/// diminished chord restated. The C♯ struck again with the G and E is not held on to its move on beat 3: no E minor
/// chord goes on over it, and the diminished triad on C♯ is offered.
#[test]
fn no_e_minor_chord_goes_on_over_the_chord_struck_again_of_ich_grolle_nicht_m18() {
    let offered = offered(ICH_GROLLE_NICHT, "20", ("18", 1.0));
    assert_eq!(offered.as_ref().map(|labels| has(labels, E, Quality::Minor)), Some(false));
    assert_eq!(offered.as_ref().map(|labels| has(labels, C_SHARP, Quality::Diminished)), Some(true));
}

/// Reports whether a reading offered is written `KEY: FIGURE`.
fn names(labels: &[Label], reading: &str) -> bool {
    labels.iter().any(|label| format!("{}: {}", label.key.name(), label.figure()) == reading)
}

/// Reports whether a reading offered names the chord of `quality` on `root`.
fn has(labels: &[Label], root: i32, quality: Quality) -> bool {
    labels.iter().any(|label| label.chord() == Chord::new(root, quality))
}

/// The readings offered once settled at the slice that begins at `(bar, beat)` of the piece, heard up to the bar
/// `until`; `None` without the corpus.
fn offered(id: &str, until: &str, (bar, beat): (&str, f64)) -> Option<Vec<Label>> {
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).expect("the bar").start;
    let slices = slice_score(&score.heard_until(bar_start(until)));
    let at = slice_at(&slices, bar_start(bar) + beat - 1.0);
    let config = OfferConfig::default();
    let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    Some(offered_at(&analysis, &slices, at, &config.settled()))
}

/// The slice that begins at `start`, within a thousandth of a quarter note.
fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there")
}
