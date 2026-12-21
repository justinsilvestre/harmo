//! Where a struck note outside the chord may be a nonchord tone (docs/design/listener-state.md, "Notes outside the
//! chord", by where a kind comes), checked on the real score: a bass struck on a beat under other notes is no
//! neighbor tone, appoggiatura, escape tone or incomplete neighbor, and an anticipation comes on a weaker beat than
//! the note it moves to, after its chord has begun; a tone struck again at its own pitch while the chord goes on is
//! the tone held on; and a line that rests for no longer than the note before it goes on across the rest. At each place the chord the rule takes away is not
//! offered, and the chord the experts hear is. It reads the corpus in `data/` and passes without it.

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
const MADRIGAL_4_7: &str = "early-choral-monteverdi-claudio-madrigals-book-4-07";
const QUARTET_59_3: &str = "quartets-beethoven-ludwig-van-op059-no3-1";
const QUARTET_130: &str = "quartets-beethoven-ludwig-van-op130-1";

/// Line-of-fifths spellings of the roots checked.
const C: i32 = 0;
const D: i32 = 2;
const E_FLAT: i32 = -3;
const B_FLAT: i32 = -2;
const G: i32 = 1;
const F_SHARP: i32 = 6;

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

/// Madrigal 4/7, mm. 8–9: the voices strike their tones again on each syllable. The tenor's D4, reached by step
/// from C4 on m. 9, beat 1, is struck again on beat 2 and leaps to G4; the bass's G3, struck on beat 3, is struck
/// again on beats 4 and 4.5. A tone struck again while the chord goes on anticipates nothing: it is the tone held
/// on, judged by its line's first move to another pitch (docs/design/listener-state.md, "A tone struck again"). So
/// the histories in G minor go on, and V in G minor at beat 1 and I in G minor, with its major third, at beat 3,
/// the chords the expert hears, are offered.
#[test]
fn v_and_i_in_g_minor_are_offered_over_the_tones_struck_again_of_madrigal_4_7_m9() {
    let first = offered(MADRIGAL_4_7, "11", ("9", 1.0));
    assert_eq!(first.as_ref().map(|labels| names(labels, "g: V")), Some(true));
    let third = offered(MADRIGAL_4_7, "11", ("9", 3.0));
    assert_eq!(third.as_ref().map(|labels| names(labels, "g: I")), Some(true));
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

/// Op. 59/3, i, mm. 106–108: G–B–D–F struck on m. 106, beat 1, then a lower line in eighths, each followed by an
/// eighth rest: G3 on beat 2, A♭3 on beat 3, held, struck again, then A3, A♯3 and B3. Its A♭ does not stop: the line
/// rests for no longer than the note and goes on (docs/design/listener-state.md, "A line that rests"), so the A♭ is
/// a neighbor tone of G under the dominant seventh, and V7 in C major, the chord the expert hears, is offered.
#[test]
fn v7_in_c_is_offered_over_the_line_of_eighths_and_rests_of_op59_3_m106() {
    let offered = offered(QUARTET_59_3, "110", ("106", 1.0));
    assert_eq!(offered.as_ref().map(|labels| names(labels, "C: V7")), Some(true));
}

/// Op. 130, i, mm. 110–113: G major on the beats and the dominant seventh of G over C on the beats between, each
/// struck for an eighth and followed by an eighth rest, the cello moving B2–C3–B2–C3. The C3 does not stop: its line
/// rests for no longer than the note and goes on to B2, so it is a neighbor tone where a history hears the G major
/// chord go on. The histories go on, and the D dominant seventh, the chord the expert hears as V7 in G major, is
/// offered on m. 113, beat 2.
#[test]
fn the_d_dominant_seventh_is_offered_after_the_chords_and_rests_of_op130_m113() {
    let offered = offered(QUARTET_130, "116", ("113", 2.0));
    assert_eq!(offered.as_ref().map(|labels| has(labels, D, Quality::DominantSeventh)), Some(true));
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
