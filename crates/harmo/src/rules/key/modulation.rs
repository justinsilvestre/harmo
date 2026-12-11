//! Rules about changes of key.

use crate::engine::finding::{Explainer, Finding, Recorder, Silent};
use crate::engine::key::contexts::{KeyCloseContext, KeyDepartureContext, KeyTransitionContext};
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
    Rule {
        id: "key.brief_return",
        location: concat!(file!(), ":", line!()),
        topic: Topic::Key,
        summary: "Prefer not to hear a brief key area that returns at once to the key before it as a \
                  modulation. Returning to the key heard before an area that lasted less than four \
                  quarter-note measures costs in proportion to the shortfall: such an area is better \
                  heard as a tonicization within the surrounding key. Off by default (round 11 trial).",
        citations: &[
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 315 (short modulations that return at once to the first key are better called tonicizations)",
            },
            Citation {
                source: KOSTKA_PAYNE_ALMEN_2023,
                locator: "p. 299 (the length of time spent in the new key area as evidence of modulation)",
            },
        ],
        principles: &[],
        explainers: &[],
        default_weight: 0.0,
        params: &[ESTABLISHED_AREA],
        hooks: &[Hook::Key(KeyHook::Transition(brief_return))],
    },
    ESTABLISHED,
];

/// A round 11 trial, off by default: rewards a key area reached by a change of key once it has lasted
/// `established_area` quarter notes, when the segment that closes takes it past that length.
pub const ESTABLISHED: Rule = Rule {
    id: "key.established_area",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Prefer a change of key after which the music stays in the new key. A key area entered \
              from another key earns this once it has lasted four quarter-note measures, as the \
              segment that takes it past that length closes. Off by default (round 11 trial).",
    citations: &[Citation {
        source: KOSTKA_PAYNE_ALMEN_2023,
        locator: "p. 299 (the length of time spent in the new key area as evidence of modulation)",
    }],
    principles: &[],
    explainers: &[],
    default_weight: 0.0,
    params: &[ESTABLISHED_AREA],
    hooks: &[Hook::Key(KeyHook::Close(established_area))],
};

fn established_area(context: &KeyCloseContext, params: &[f64]) -> f32 {
    let (held, established) = (context.history.remembered_before().held, ESTABLISHED_AREA.read(params));
    let reaches = held.heard < established && held.heard + context.segment.heard.duration >= established;
    if !held.opens_piece && reaches { 1.0 } else { 0.0 }
}

/// Charges a return to the key heard before the area just left, by how brief that area was.
fn brief_return(context: &KeyTransitionContext, params: &[f64]) -> f32 {
    let Some(previous) = context.previous else { return 0.0 };
    let next_key = context.next.function.key;
    let held = context.remembered().held;
    if previous.function.key == next_key || held.before != Some(next_key) {
        return 0.0;
    }
    let established = ESTABLISHED_AREA.read(params);
    -((1.0 - held.heard / established).max(0.0) as f32)
}

/// The duration at which a key area is long enough to cost nothing when it ends.
pub(crate) const ESTABLISHED_AREA: Param = Param {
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

    fn empty_slice() -> Slice {
        Slice {
            start: 0.0,
            duration: 1.0,
            notes: vec![],
            measure: 0,
            metric_level: 0,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
        }
    }

    /// Scores moving from the last of the given segments to a tonic triad in `next`.
    fn moving_to(segments: &[(&str, f64)], next: &str) -> f32 {
        let (path, slice, next) = (path(segments), empty_slice(), reading(next));
        let history = history_after(&path, &[]);
        let previous = path.segment(history.last);
        let context = KeyTransitionContext::new(Some(&previous), &next, &slice, history);
        brief_return(&context, &RULES[2].default_params())
    }

    /// Scores closing the last of the given segments.
    fn closing(segments: &[(&str, f64)]) -> f32 {
        let path = path(segments);
        let history = history_after(&path, &[]);
        let segment = path.segment(history.last);
        let context = KeyCloseContext { segment: &segment, slices: &[], next_slice: None, history };
        established_area(&context, &ESTABLISHED.default_params())
    }

    #[test]
    fn returning_at_once_from_a_brief_area_costs_its_shortfall() {
        assert_eq!(moving_to(&[("C", 8.0), ("G", 4.0)], "C"), -0.75);
    }

    #[test]
    fn moving_on_from_a_brief_area_to_a_third_key_is_not_a_return() {
        assert_eq!(moving_to(&[("C", 8.0), ("G", 4.0)], "D"), 0.0);
    }

    #[test]
    fn an_entered_area_is_established_by_the_segment_that_reaches_the_length() {
        assert_eq!(closing(&[("C", 8.0), ("G", 10.0), ("G", 8.0)]), 1.0);
    }

    #[test]
    fn an_area_already_established_earns_nothing_more() {
        assert_eq!(closing(&[("C", 8.0), ("G", 16.0), ("G", 8.0)]), 0.0);
    }

    #[test]
    fn the_opening_area_earns_nothing() {
        assert_eq!(closing(&[("G", 10.0), ("G", 8.0)]), 0.0);
    }
}
