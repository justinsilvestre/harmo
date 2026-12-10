//! A rule about the rare forms of the mediant triad: iii in major and III+ in minor.

use super::sources::KOSTKA_PAYNE_ALMEN_2023;
use crate::engine::key_contexts::KeyCloseContext;
use crate::engine::key_hooks::KeyHook;
use crate::engine::model::Category;
use crate::engine::rule::{Citation, Hook, Principle, Rule, Topic};
use crate::theory::chord::Quality;
use crate::theory::key::Mode;

pub const RULES: &[Rule] = &[Rule {
    id: "function.rare_mediant",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Function,
    summary: "Avoid reading the mediant triad (iii) in major, the least used diatonic triad. A third or \
              sixth over the third degree in the bass is almost always I6 rather than iii. Over the fifth \
              degree in the bass, iii6 serves as a cadential six-four does, so it costs nothing there. In \
              minor, the mediant is the major triad III; the augmented III+ is rare.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 101 (iii is not often used in major; over 3̂ in the bass the chord is almost always I6)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 263 (iii is the least often used diatonic triad)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 58 (the common diatonic triads in minor include III but no augmented triad)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 323 (the iii6 serves the same function as a cadential I64)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 420 (the dominant with a sixth in place of its fifth holds the scale degrees of iii6, \
                      the leading tone among them, and its function is dominant)",
        },
    ],
    principles: &[
        Principle {
            about: "mediant.major",
            text: "The triad on the third degree of a major key, iii, is the least often used of its triads.",
            citation: 1,
            pages: "p. 263",
        },
        Principle {
            about: "mediant.augmented",
            text: "The common triads of a minor key include the major triad III on its third degree, but no augmented triad.",
            citation: 2,
            pages: "p. 58",
        },
    ],
    explainers: &[],
    default_weight: 1.0,
    params: &[],
    hooks: &[Hook::Key(KeyHook::Close(rare_mediant))],
}];

/// The mediant root in major, in fifths above the tonic.
const MEDIANT: i32 = 4;
/// The mediant root in minor, in fifths above the tonic.
const MINOR_MEDIANT: i32 = -3;
/// The dominant, in fifths above the tonic.
const DOMINANT: i32 = 1;
/// The index of a triad's fifth among its members (root, third, fifth).
const FIFTH: usize = 2;

fn rare_mediant(context: &KeyCloseContext, _: &[f64]) -> f32 {
    let (chord, function) = (context.segment.heard.chord, context.segment.function);
    if function.category != Category::Diatonic || function.tonicized.is_some() {
        return 0.0;
    }
    let degree = chord.root - function.key.tonic;
    let is_rare = match function.key.mode {
        Mode::Major => {
            let bass_degree = context.segment.heard.bass_tpc() - function.key.tonic;
            let is_cadential = bass_degree == DOMINANT && context.segment.heard.has_heard_member(FIFTH);
            chord.quality == Quality::Minor && degree == MEDIANT && !is_cadential
        }
        Mode::Minor => chord.quality == Quality::Augmented && degree == MINOR_MEDIANT,
    };
    if is_rare { -1.0 } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::key_contexts::KeyHistory;

    use crate::engine::model::{Function, Reading};
    use crate::engine::test_layers::key_segment;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::Chord;
    use crate::theory::key::Key;

    /// Scores a diatonic chord read in the given key.
    fn score(tonic: &str, mode: &str, root: &str, quality: Quality) -> f32 {
        score_over(tonic, mode, root, quality, None)
    }

    /// Scores a diatonic chord read in the given key, over the given bass note if any, with every member heard.
    fn score_over(tonic: &str, mode: &str, root: &str, quality: Quality, bass: Option<&str>) -> f32 {
        score_heard(tonic, mode, root, quality, (bass, 0b111))
    }

    /// Scores a diatonic chord read in the given key, over the given bass note if any, with the given members heard.
    fn score_heard(tonic: &str, mode: &str, root: &str, quality: Quality, heard: (Option<&str>, u8)) -> f32 {
        let (bass, members_heard) = heard;
        let key = Key::parse(tonic, mode).unwrap();
        let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
        let reading = Reading { chord, function: Function::diatonic(key) };
        let mut segment = key_segment(reading);
        segment.heard.bass.note = bass.map(|name| (55, tpc_from_name(name).unwrap()));
        segment.heard.members_heard = members_heard;
        rare_mediant(
            &KeyCloseContext {
                segment: &segment,
                slices: &[],
                next_slice: None,
                history: KeyHistory::empty(&[]),
            },
            &[],
        )
    }

    #[test]
    fn mediant_in_major_costs() {
        assert_eq!(score("C", "major", "E", Quality::Minor), -1.0);
    }

    #[test]
    fn mediant_over_the_dominant_is_free() {
        assert_eq!(score_over("C", "major", "E", Quality::Minor, Some("G")), 0.0);
    }

    #[test]
    fn mediant_over_the_dominant_without_its_fifth_costs() {
        assert_eq!(score_heard("C", "major", "E", Quality::Minor, (Some("G"), 0b011)), -1.0);
    }

    #[test]
    fn mediant_over_its_root_costs() {
        assert_eq!(score_over("C", "major", "E", Quality::Minor, Some("E")), -1.0);
    }

    #[test]
    fn tonic_in_major_is_free() {
        assert_eq!(score("C", "major", "C", Quality::Major), 0.0);
    }

    #[test]
    fn mediant_seventh_is_left_to_rare_seventh() {
        assert_eq!(score("C", "major", "E", Quality::MinorSeventh), 0.0);
    }

    #[test]
    fn augmented_mediant_in_minor_costs() {
        assert_eq!(score("A", "minor", "C", Quality::Augmented), -1.0);
    }

    #[test]
    fn mediant_in_minor_is_free() {
        assert_eq!(score("A", "minor", "C", Quality::Major), 0.0);
    }
}
