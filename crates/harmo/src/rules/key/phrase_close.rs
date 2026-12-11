//! Rules about the chord that ends a phrase as evidence for a key.

use crate::engine::key::contexts::KeyCloseContext;
use crate::engine::key::hooks::KeyHook;
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::sources::{KOSTKA_PAYNE_ALMEN_2023, SCHULTZ_ET_AL_2018};
use crate::theory::chord::Quality;

pub const RULES: &[Rule] = &[Rule {
    id: "key.phrase_close",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Prefer keys in which the chord that ends a phrase is the tonic, or else the dominant. \
              A phrase ends at a fermata or at the end of the piece, and its last chord is a \
              cadence: an authentic cadence ends on the tonic and a half cadence on the dominant, \
              which is the less final of the two.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 145–148 (a cadence is a harmonic goal; the authentic cadence ends on I, the half cadence on V)",
        },
        Citation {
            source: SCHULTZ_ET_AL_2018,
            locator: "p. 69 (a phrase of a Bach chorale ends where the voices reach a fermata)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 1.0,
    params: &[HALF_CADENCE],
    hooks: &[Hook::Key(KeyHook::Close(phrase_close))],
}];

/// The score of a phrase that ends on the dominant, relative to one that ends on the tonic.
const HALF_CADENCE: Param = Param {
    index: 0,
    name: "half_cadence",
    default: 0.5,
    unit: "ratio to the tonic",
    provenance: "measured: e332070, round 2 (0 and 1 gained less tune full than 0.5); measured: sweeps/round7-constants.json, round 7 (0.25 / 0.375 / 0.75 / 1: tune full +0.00 / -0.01 / -0.04 / -0.07; kept)",
};

fn phrase_close(context: &KeyCloseContext, params: &[f64]) -> f32 {
    let (chord, function) = (context.segment.heard.chord, context.segment.function);
    if !ends_phrase(context) || function.tonicized.is_some() {
        return 0.0;
    }
    let root = chord.root;
    let is_major = matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    if root == function.key.tonic {
        1.0
    } else if root == function.key.tonic + 1 && is_major {
        HALF_CADENCE.read(params) as f32
    } else {
        0.0
    }
}

/// Reports whether a segment ends a phrase: it reaches a fermata or the end of the piece.
pub fn ends_phrase(context: &KeyCloseContext) -> bool {
    let Some(last) = context.slices.last() else { return false };
    context.next_slice.is_none_or(|next| next.phrase != last.phrase)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::key::contexts::KeyHistory;

    use crate::engine::model::{Function, Reading};
    use crate::engine::test_layers::key_segment;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::Slice;
    use crate::theory::chord::Chord;
    use crate::theory::key::{Key, Mode};

    fn slice(phrase: usize) -> Slice {
        Slice {
            start: 0.0,
            duration: 1.0,
            notes: vec![],
            measure: 0,
            metric_level: 0,
            phrase,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// Scores a chord with the given root, read in C major, followed by a slice in the given phrase.
    fn close(root: &str, next_phrase: Option<usize>) -> f32 {
        let key = Key::new(tpc_from_name("C").unwrap(), Mode::Major);
        let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
        let reading = Reading { chord, function: Function::diatonic(key) };
        let segment = key_segment(reading);
        let next = next_phrase.map(slice);
        phrase_close(
            &KeyCloseContext {
                segment: &segment,
                slices: &[slice(0)],
                next_slice: next.as_ref(),
                history: KeyHistory::empty(&[]),
            },
            &RULES[0].default_params(),
        )
    }

    #[test]
    fn tonic_before_a_fermata_ends_the_phrase() {
        assert_eq!(close("C", Some(1)), 1.0);
    }

    #[test]
    fn dominant_at_the_end_of_the_piece_is_a_half_cadence() {
        assert_eq!(close("G", None), 0.5);
    }

    #[test]
    fn subdominant_does_not_end_a_phrase() {
        assert_eq!(close("F", Some(1)), 0.0);
    }

    #[test]
    fn tonic_within_a_phrase_earns_nothing() {
        assert_eq!(close("C", Some(0)), 0.0);
    }
}
