//! A round 30 trial: a brief key area heard inside the key around it, so that returning to that key is free.

use crate::engine::key::contexts::KeyTransitionContext;
use crate::engine::key::hooks::KeyHook;
use crate::engine::rule::{Citation, Hook, Param, Rule, Topic};
use crate::rules::key::confirmation::STRONG_BEAT;
use crate::rules::key::modulation::ESTABLISHED_AREA;
use crate::rules::sources::{BURSTEIN_STRAUS_2016, KOSTKA_PAYNE_ALMEN_2023};

pub const RULES: &[Rule] = &[Rule {
    id: "key.nested_return",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "A brief key area that returns to the key heard before it lies inside that key, and \
              coming back to it is no change of key. Returning to the key heard before an area that \
              lasted less than four quarter-note measures repays the cost of a change of key. Off by \
              default (round 30 trial).",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 315 (short modulations that return at once to the first key are better called tonicizations)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 298–299 (the line between modulation and tonicization is not clearly defined)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 374 (a change of key is a tonicization if it is brief and not confirmed with a cadence)",
        },
    ],
    principles: &[],
    explainers: &[],
    default_weight: 0.0,
    params: &[ESTABLISHED_AREA, ONLY_UNCONFIRMED],
    hooks: &[Hook::Key(KeyHook::Transition(nested_return))],
}];

/// Whether an area confirmed by a cadence or a phrase ending is left out of the repayment.
const ONLY_UNCONFIRMED: Param = Param {
    index: 1,
    name: "only_unconfirmed",
    default: 0.0,
    unit: "0 or 1",
    provenance: "chosen: round 30 trial (a confirmed area is a modulation; Burstein and Straus 2016, p. 374)",
};

/// Repays a change of key that returns to the key heard before a brief area.
fn nested_return(context: &KeyTransitionContext, params: &[f64]) -> f32 {
    let Some(previous) = context.previous else { return 0.0 };
    let next_key = context.next.function.key;
    let held = context.remembered().held;
    if previous.function.key == next_key || held.before != Some(next_key) {
        return 0.0;
    }
    if held.heard >= ESTABLISHED_AREA.read(params) {
        return 0.0;
    }
    let strong_beat = STRONG_BEAT.default as u8;
    let is_confirmed = || held.confirmation(context.history.slices, context.slice, strong_beat).is_some();
    if ONLY_UNCONFIRMED.read(params) > 0.5 && is_confirmed() { 0.0 } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::layers::Layers;
    use crate::engine::model::{ChordSegment, Function, KeySegment, Reading};
    use crate::engine::test_layers::{history_after, key_segment, path_of};
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::Slice;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    fn reading(tonic: &str) -> Reading {
        let tpc = tpc_from_name(tonic).unwrap();
        let chord = Chord::new(tpc, Quality::Major);
        Reading { chord, function: Function::diatonic(Key::new(tpc, Mode::Major)) }
    }

    fn path(segments: &[(&str, f64)]) -> Layers {
        let segment = |&(tonic, duration): &(&str, f64)| {
            let segment = key_segment(reading(tonic));
            KeySegment { heard: ChordSegment { duration, ..segment.heard }, ..segment }
        };
        path_of(&segments.iter().map(segment).collect::<Vec<_>>())
    }

    /// Scores moving from the last of the given segments to a tonic triad in `next`.
    fn moving_to(segments: &[(&str, f64)], next: &str) -> f32 {
        let (path, next) = (path(segments), reading(next));
        let slice = Slice {
            start: 0.0,
            duration: 1.0,
            notes: vec![],
            measure: 0,
            metric_level: 0,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        };
        let history = history_after(&path, &[]);
        let previous = path.segment(history.last);
        let context = KeyTransitionContext::new(Some(&previous), &next, &slice, history);
        nested_return(&context, &RULES[0].default_params())
    }

    #[test]
    fn returning_from_a_brief_area_is_repaid() {
        assert_eq!(moving_to(&[("C", 8.0), ("G", 4.0)], "C"), 1.0);
    }

    #[test]
    fn returning_from_an_established_area_is_not_repaid() {
        assert_eq!(moving_to(&[("C", 8.0), ("G", 16.0)], "C"), 0.0);
    }

    #[test]
    fn moving_on_to_a_third_key_is_not_a_return() {
        assert_eq!(moving_to(&[("C", 8.0), ("G", 4.0)], "D"), 0.0);
    }
}
