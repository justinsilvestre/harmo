//! A dominant chord and the goal it points to, as the listener remembers them.

use crate::engine::finding::{Bears, Explainer, Finding, Recorder, Silent};
use crate::engine::key::contexts::KeyTransitionContext;
use crate::engine::key::hooks::KeyHook;
use crate::engine::model::KeyHypothesisId;
use crate::engine::rule::{Citation, Hook, Principle, Rule, Topic};
use crate::memory::key::Awaited;
use crate::rules::function::arrival;
use crate::rules::sources::{BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023};
use crate::theory::chord::Chord;

pub const RULES: &[Rule] = &[Rule {
    id: "function.goal_reached",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Function,
    summary: "Prefer readings in which a dominant chord (V, V7, or the leading-tone triad or seventh \
              chord), in its own key or applied to another degree, is followed by the chord it points \
              to: the tonic chord of the key it is the dominant of. The listener remembers the goal \
              while dominants on the same root follow one another. A dominant heard in its own key \
              reaches its goal only where the goal is heard in the same key; an applied chord reaches \
              it however the goal is heard, and a chord applied to V also reaches it through the \
              cadential six-four that delays V. A goal not heard is no evidence against the dominant, \
              since dominants also move deceptively or stop on a half cadence. Nor is a goal heard \
              where its arrival sounds another chord, the bass struck there lying outside it and the \
              notes sounding there spelling another complete chord, as V–vi does; or where a dominant \
              in its own key moves to a tonic six-four, which delays the dominant rather than \
              resolving it.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 95–98 (harmonic progression; the I and V chords)",
        },
        Citation { source: KOSTKA_PAYNE_ALMEN_2023, locator: "p. 102 (vii° substitutes for V)" },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 240, 242 (viiø7 and vii°7 have a dominant function and resolve to tonic)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 256–260, 273–276 (secondary functions in context)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 261, 276 (V7/V or viiø7/V moving to I64 is not an irregular resolution, since the I64 delays V)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 135 (the cadential I64 does not represent a tonic function)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 88, 147, 262, 286 (V–vi is the deceptive progression; a dominant followed by anything but a tonic triad moves deceptively; secondary functions also resolve deceptively)",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "pp. 274, 280 (V–vi substitutes for V–I, a deceptive cadence; vi6 over the tonic is a tonic with an embellishing tone)",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 151 (the final tonic replaced by another harmony, most often VI over the sixth degree)",
        },
    ],
    principles: &[Principle {
        about: "goal_reached",
        text: "A dominant chord points to a goal, the tonic of the key it is the dominant of; hearing that goal arrive bears the dominant out.",
        citation: 3,
        pages: "pp. 256–260",
    }],
    explainers: &[Explainer::KeyTransition(assess_goal)],
    default_weight: 0.75,
    params: &[],
    hooks: &[Hook::Key(KeyHook::Transition(goal_reached))],
}];

pub fn goal_reached(context: &KeyTransitionContext, params: &[f64]) -> f32 {
    assess_goal(context, params, &mut Silent)
}

/// Scores a transition as `goal_reached` does, and records the dominant remembered and the goal it reached.
pub fn assess_goal<R: Recorder>(context: &KeyTransitionContext, _: &[f64], recorder: &mut R) -> f32 {
    if context.history.last == KeyHypothesisId::NONE {
        return 0.0;
    }
    let Some(awaited) = context.remembered().open.goal else { return 0.0 };
    if !is_reached(&awaited, context) {
        return 0.0;
    }
    if R::ON {
        let finding = Finding::new("goal_reached", 1.0)
            .value("dominant", crate::pitch::tpc_name(awaited.root))
            .value("goal", awaited.key.name())
            .value("dominant_slice", awaited.at)
            .condition_if(is_tonic_six_four(context), "delayed_by_six_four", Bears::For);
        recorder.record(finding);
    }
    1.0
}

/// Reports whether the chord opening the next segment is the awaited goal, or for a chord applied to V,
/// the tonic six-four that delays it.
fn is_reached(awaited: &Awaited, context: &KeyTransitionContext) -> bool {
    let next = context.next;
    if !(awaited.applied || next.function.key == awaited.heard_in) {
        return false;
    }
    let over_fifth = is_tonic_six_four(context);
    if awaited.is_reached_by(next.chord) {
        return !(over_fifth && !awaited.applied) && !arrival::contradicts(context.slice, next.chord);
    }
    over_fifth && awaited.applied && delays_goal(awaited, next.chord)
}

/// Reports whether a chord is the tonic of the key in which the awaited chord was heard,
/// and the awaited goal is that key's dominant, so that the chord, sounding over its fifth,
/// is a cadential six-four delaying the goal.
fn delays_goal(awaited: &Awaited, chord: Chord) -> bool {
    let key = awaited.heard_in;
    chord.root == key.tonic && awaited.key.tonic == key.tonic + 1
}

/// Reports whether the next chord sounds over its fifth on the slice where it opens.
fn is_tonic_six_four(context: &KeyTransitionContext) -> bool {
    context.slice.bass().is_some_and(|n| context.next.chord.member_index(n.tpc) == Some(2))
}
