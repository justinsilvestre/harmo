//! Rules about changes of key.

use crate::engine::finding::{Explainer, Finding, Recorder, Silent};
use crate::engine::key::contexts::{KeyDepartureContext, KeyTransitionContext};
use crate::engine::key::hooks::KeyHook;
use crate::engine::rule::{Citation, Hook, Param, Principle, Rule, Topic};
use crate::rules::sources::{KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001};

pub const RULES: &[Rule] = &[
    Rule {
        id: "key.modulation",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Key,
        summary: "Prefer to stay in the same key from one chord to the next.",
        citations: &[
            Citation { source: TEMPERLEY_2001, locator: "p. 188 (KPR 2, Modulation Rule)" },
            Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "p. 298 (modulation and tonicization)" },
        ],
        principles: &[Principle {
            about: "change_of_key",
            text: "Music tends to stay in the key it is in: a change of key needs the notes to show it.",
            citation: 0,
            pages: "p. 188",
        }],
        explainers: &[Explainer::KeyTransition(assess_modulation)],
        default_weight: 1.0,
        params: &[],
        hooks: &[Hook::Key(KeyHook::Transition(modulation))],
    },
    Rule {
        id: "key.area_duration",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Key,
        summary: "Prefer key areas that last. Leaving a key that has lasted less than four quarter-note \
                  measures costs in proportion to the shortfall; briefer areas are better heard as \
                  tonicizations.",
        citations: &[Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 299 (the length of time spent in the new key area as evidence of modulation)",
        }],
        principles: &[],
        explainers: &[],
        default_weight: 0.1875,
        params: &[ESTABLISHED_AREA],
        hooks: &[Hook::Key(KeyHook::Departure(area_duration))],
    },
];

/// The duration at which a key area is long enough to cost nothing when it ends.
const ESTABLISHED_AREA: Param = Param {
    index: 0,
    name: "established_area",
    default: 16.0,
    unit: "quarter notes",
    provenance: "chosen: 4e0fbe2, round 1 (four measures of common time; Kostka, Payne and Almen 2023, p. 299, name the time spent in the new key as evidence but give no length); measured: sweeps/round7-constants.json, round 7 (4 / 8 / 12 / 24 / 32: tune full -0.03 / -0.03 / +0.01 / -0.00 / +0.02; kept)",
};

fn modulation(context: &KeyTransitionContext, params: &[f64]) -> f32 {
    assess_modulation(context, params, &mut Silent)
}

/// Scores a transition as `modulation` does, and records a change of key with the keys on either side.
pub fn assess_modulation<R: Recorder>(context: &KeyTransitionContext, _: &[f64], recorder: &mut R) -> f32 {
    match context.previous {
        Some(previous) if previous.function.key != context.next.function.key => {
            if R::ON {
                let finding = Finding::new("change_of_key", -1.0)
                    .value("from", previous.function.key.name())
                    .value("to", context.next.function.key.name());
                recorder.record(finding);
            }
            -1.0
        }
        _ => 0.0,
    }
}

fn area_duration(context: &KeyDepartureContext, params: &[f64]) -> f32 {
    let established = ESTABLISHED_AREA.read(params);
    -((1.0 - context.remembered().held.heard / established).max(0.0) as f32)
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
    use crate::theory::key::Key;
    use crate::theory::key::Mode;

    fn reading(tonic: &str) -> Reading {
        let tpc = tpc_from_name(tonic).unwrap();
        let chord = Chord::new(tpc, Quality::Major);
        Reading { chord, function: Function::diatonic(Key::new(tpc, Mode::Major)) }
    }

    /// Returns the path of one tonic triad segment per (tonic, duration).
    fn path(segments: &[(&str, f64)]) -> Layers {
        let segment = |&(tonic, duration): &(&str, f64)| {
            let segment = key_segment(reading(tonic));
            KeySegment { heard: ChordSegment { duration, ..segment.heard }, ..segment }
        };
        path_of(&segments.iter().map(segment).collect::<Vec<_>>())
    }

    fn heard(segments: &[(&str, f64)]) -> f64 {
        history_after(&path(segments), &[]).remembered().held.heard
    }

    /// Scores leaving the key of the given segments.
    fn leaving(segments: &[(&str, f64)]) -> f32 {
        let path = path(segments);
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
        let context = KeyDepartureContext::new(&previous, &slice, history);
        area_duration(&context, &RULES[1].default_params())
    }

    #[test]
    fn the_key_held_sums_the_latest_segments_in_the_key() {
        assert_eq!(heard(&[("G", 4.0), ("C", 2.0), ("C", 3.0)]), 5.0);
    }

    #[test]
    fn the_key_held_sums_the_whole_area() {
        assert_eq!(heard(&[("C", 10.0), ("C", 10.0), ("C", 10.0)]), 30.0);
    }

    #[test]
    fn leaving_a_brief_area_costs_its_shortfall() {
        assert_eq!(leaving(&[("C", 4.0)]), -0.75);
    }

    #[test]
    fn leaving_an_established_area_costs_nothing() {
        assert_eq!(leaving(&[("C", 10.0), ("C", 10.0)]), 0.0);
    }
}
