//! The readings in minor that `function.vocabulary` leaves out without a source, on trial in the search that holds
//! a listener state, which switches the rule on (`engine::search::listener::RULE_OVERRIDES`).
//!
//! A chord whose notes all lie in a minor key's scale, with either form of its sixth and seventh degrees, is a
//! diatonic chord of the key: "scale steps 6̂ and 7̂ are variable" (Kostka, Payne and Almén 2023, p. 65). The
//! vocabulary reads four such chords only as applied to VII, or not at all; this rule adds their diatonic readings.
//! And the subtonic triad, which "very often" tonicizes III, "should be labeled as V/III" (p. 263): it is read both
//! ways, as VII and as V/III, until its goal is heard.

use crate::engine::key::hooks::KeyHook;
use crate::engine::model::{Category, Function};
use crate::engine::rule::{Citation, Hook, Rule, Topic};
use crate::rules::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};

pub const RULES: &[Rule] = &[Rule {
    id: "function.minor_scale",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Function,
    summary: "In minor, also read as diatonic the chords whose notes all lie in the key's scale that the \
              vocabulary reads otherwise: IV7, the raised vi° and viø7, ii7 and the major seventh on the \
              subtonic; and read the subtonic triad as V/III as well as VII. Off by default; the search that \
              holds a listener state switches it on.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 65 (in minor, scale degrees 6 and 7 are variable)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 263 (III in minor is very often tonicized by VII or VII7, which should be labeled as V/III)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 0.0,
    params: &[],
    hooks: &[Hook::Key(KeyHook::Interpret(interpret))],
}];

/// The diatonic chords of a minor key that the vocabulary leaves out, as (root in fifths above the tonic, quality).
const DIATONIC: &[(i32, Quality)] = &[
    (-1, Quality::DominantSeventh),
    (3, Quality::Diminished),
    (3, Quality::HalfDiminishedSeventh),
    (2, Quality::MinorSeventh),
    (-2, Quality::MajorSeventh),
];

/// Returns the readings of the chord in the key that this rule adds to the vocabulary's.
pub fn interpret(key: Key, chord: Chord) -> Vec<Function> {
    if key.mode != Mode::Minor {
        return Vec::new();
    }
    let root = chord.root - key.tonic;
    if DIATONIC.contains(&(root, chord.quality)) {
        return vec![Function::diatonic(key)];
    }
    if (root, chord.quality) == (-2, Quality::Major) {
        let relative = Key::new(key.tonic - 3, Mode::Major);
        return vec![Function { key, tonicized: Some(relative), category: Category::Applied }];
    }
    Vec::new()
}
