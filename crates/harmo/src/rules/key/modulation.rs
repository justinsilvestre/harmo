//! Rules about changes of key.

use crate::engine::finding::{Explainer, Finding, Recorder, Silent};
use crate::engine::key::contexts::KeyTransitionContext;
use crate::engine::key::hooks::KeyHook;
use crate::engine::rule::{Citation, Hook, Principle, Rule, Topic};
use crate::rules::sources::{KOSTKA_PAYNE_ALMEN_2023, TEMPERLEY_2001};

pub const RULES: &[Rule] = &[Rule {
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
}];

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

#[cfg(test)]
mod tests {
    use crate::engine::layers::Layers;
    use crate::engine::model::{ChordSegment, Function, KeySegment, Reading};
    use crate::engine::test_layers::{history_after, key_segment, path_of};
    use crate::pitch::tpc_from_name;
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

    #[test]
    fn the_key_held_sums_the_latest_segments_in_the_key() {
        assert_eq!(heard(&[("G", 4.0), ("C", 2.0), ("C", 3.0)]), 5.0);
    }

    #[test]
    fn the_key_held_sums_the_whole_area() {
        assert_eq!(heard(&[("C", 10.0), ("C", 10.0), ("C", 10.0)]), 30.0);
    }
}
