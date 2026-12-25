//! When a common chord is heard again in a key to come (`offers::offer::pool::key_to_come`), on progressions of one chord a
//! quarter note, judged once the whole piece is heard.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::engine::test_layers::slice_of;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offer::pool::OfferPool;
use harmo::rules::default_rules;
use harmo::score::slicing::Slice;
use harmo::theory::key::Key;

type Notes<'a> = &'a [(&'a str, i32)];

const C: Notes = &[("C", 48), ("E", 64), ("G", 67)];
const F: Notes = &[("F", 41), ("A", 65), ("C", 72)];
const G7: Notes = &[("G", 43), ("B", 62), ("D", 67), ("F", 65)];
const G: Notes = &[("G", 43), ("B", 62), ("D", 67)];
const D7: Notes = &[("D", 50), ("F#", 66), ("A", 69), ("C", 72)];
const F_SHARP_DIMINISHED: Notes = &[("A", 45), ("C", 64), ("F#", 66)];
const G_OVER_B: Notes = &[("B", 47), ("D", 62), ("G", 67)];
const A_MINOR: Notes = &[("A", 45), ("C", 64), ("E", 69)];
const E_MINOR: Notes = &[("E", 40), ("G", 64), ("B", 67)];

/// Whether chord `now` of the progression, heard as I in C, may be heard again in G, at the end.
fn is_heard_again_in_g(progression: &[Notes], now: usize) -> bool {
    let slices: Vec<Slice> =
        progression.iter().enumerate().map(|(at, notes)| slice_of(at as f64, notes)).collect();
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let config = OfferConfig::default();
    let analysis = analyze(&slices, &rules, &config.engine);
    let heard = Heard::at(&analysis, &slices, now, f64::INFINITY);
    let pool = OfferPool::for_offers(&heard, &config).expect("readings are offered");
    let (c, g) = (Key::parse("C", "major").unwrap(), Key::parse("G", "major").unwrap());
    let mut held =
        pool.read_hypotheses().filter(|(_, label)| label.key == c && label.figure() == "I").peekable();
    assert!(held.peek().is_some(), "the chord is heard as I in C");
    held.any(|(hypothesis, _)| pool.keys_to_come(&heard, hypothesis, c).iter().any(|&(key, _)| key == g))
}

/// "C (I = IV)" before the chord with F♯ that signals the modulation (Kostka, Payne and Almén 2023, p. 304, example 18-4).
#[test]
fn the_common_chord_before_the_point_of_modulation_is_heard_in_the_new_key() {
    let to_g = [C, G7, C, C, D7, G, C, D7, G, G, D7, G];
    assert!(is_heard_again_in_g(&to_g, 3));
}

/// The same chord "followed not by a modulation to G but by a cadence in C" (p. 304, example 18-5), though G comes later.
#[test]
fn a_chord_after_which_the_old_key_is_heard_again_is_no_pivot() {
    let by_way_of_c = [C, G7, C, C, F, G7, C, D7, G, C, D7, G, G, D7, G];
    assert!(!is_heard_again_in_g(&by_way_of_c, 3) && is_heard_again_in_g(&by_way_of_c, 6));
}

/// Before an applied chord "a change of tonic has not taken place" (p. 256), where G is a key area nowhere in the piece.
#[test]
fn a_chord_before_a_key_only_ever_touched_is_no_pivot() {
    let touched = [C, G7, C, C, F_SHARP_DIMINISHED, G_OVER_B, C, F, G7, C, F, G7, C];
    assert!(!is_heard_again_in_g(&touched, 3));
}

/// "G: IV–V⁴₂–I⁶" is so named though the music returns to C at once (Kostka, Payne and Almén 2023, p. 315), where G is a
/// key area elsewhere in the piece: the chord leads into the dominant of G.
#[test]
fn a_chord_that_leads_into_a_passing_tonicization_is_heard_in_its_key() {
    let touched = [C, G7, C, C, D7, G, G7, C, F, G7, C, D7, G, C, D7, G, G, D7, G];
    assert!(is_heard_again_in_g(&touched, 3));
}

/// After D7–G the music may still be in G while no note tells C from it (Burstein and Straus 2016, p. 386), but not once
/// "the seventh" of the old key's dominant has sounded (Caplin 2024, p. 121).
#[test]
fn a_chord_after_a_passing_tonic_is_heard_in_its_key_until_a_note_of_the_old_key_sounds() {
    let touched = [C, G7, C, D7, G, C, G7, C, F, G7, C, D7, G, C, D7, G, G, D7, G];
    assert!(is_heard_again_in_g(&touched, 5) && !is_heard_again_in_g(&touched, 7));
}

/// Chords of both keys, however many, form "a kind of pivot area" (Aldwell, Schachter and Cadwallader 2019, p. 251).
#[test]
fn a_chord_long_before_the_new_key_is_a_pivot_where_only_common_chords_follow() {
    let area = [
        C, G7, C, C, A_MINOR, C, E_MINOR, A_MINOR, C, E_MINOR, A_MINOR, C, A_MINOR, D7, G, C, D7, G, G, D7, G,
    ];
    assert!(is_heard_again_in_g(&area, 3));
}
