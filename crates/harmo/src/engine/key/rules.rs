//! The key layer's hooks of a rule set, with their weights.

use crate::engine::key::contexts::{
    KeyCloseContext, KeyDepartureContext, KeySliceContext, KeyTransitionContext,
};
use crate::engine::key::hooks::{
    AdmitFn, HeldKey, InterpretFn, KeyAdmitContext, KeyCloseFn, KeyDepartureFn, KeyHook, KeySliceFn,
    KeyTransitionFn, ProposeKeysFn, RivalCandidateFn,
};
use crate::engine::model::Reading;
use crate::engine::ruleset::Scorer;
use crate::score::slicing::Slice;
use crate::theory::key::Key;

/// A hook that scores transitions. Transition and departure hooks share one list in rule order,
/// so that their scores are summed in the same order whichever kind a rule uses.
#[derive(Clone, Copy)]
pub enum TransitionScorer {
    Each(KeyTransitionFn),
    Departure(KeyDepartureFn),
}

/// The key layer's hooks, grouped by kind, in rule order.
#[derive(Default)]
pub struct KeyRules {
    pub proposers: Vec<ProposeKeysFn>,
    pub interpreters: Vec<InterpretFn>,
    pub slice: Vec<Scorer<KeySliceFn>>,
    pub transition: Vec<Scorer<TransitionScorer>>,
    pub close: Vec<Scorer<KeyCloseFn>>,
    pub rival_candidate: Vec<RivalScorer>,
    pub admit: Vec<(AdmitFn, Box<[f64]>)>,
}

/// A rival-candidate hook with its rule's weight, parameters and index in the rule set,
/// so that a reading it keeps records the rule that kept it.
pub struct RivalScorer {
    pub rival_of: RivalCandidateFn,
    pub weight: f32,
    pub params: Box<[f64]>,
    pub rule: u16,
}

impl KeyRules {
    /// Adds a hook of the rule at `rule` in the rule set, with its weight and parameters.
    pub fn add(&mut self, hook: KeyHook, (weight, rule): (f32, usize), params: Box<[f64]>) {
        match hook {
            KeyHook::Propose(f) => self.proposers.push(f),
            KeyHook::Interpret(f) => self.interpreters.push(f),
            KeyHook::Slice(f) => self.slice.push((f, weight, params)),
            KeyHook::Transition(f) => self.transition.push((TransitionScorer::Each(f), weight, params)),
            KeyHook::Departure(f) => self.transition.push((TransitionScorer::Departure(f), weight, params)),
            KeyHook::Close(f) => self.close.push((f, weight, params)),
            KeyHook::Admit(f) => self.admit.push((f, params)),
            KeyHook::RivalCandidate(rival_of) => {
                self.rival_candidate.push(RivalScorer { rival_of, weight, params, rule: rule as u16 })
            }
        }
    }

    /// Returns every key that some proposer offers for a segment opening on the slice,
    /// in order and without repeats.
    pub fn propose(&self, slice: &Slice) -> Vec<Key> {
        let mut keys: Vec<Key> = self.proposers.iter().flat_map(|propose| propose(slice)).collect();
        keys.sort();
        keys.dedup();
        keys
    }

    /// Reports whether every admission hook lets the reading open a new segment after an interpretation
    /// that holds `held`, or after nothing at the start of the piece.
    pub fn admits(&self, held: Option<HeldKey>, next: &Reading) -> bool {
        let context = KeyAdmitContext { held, next };
        self.admit.iter().all(|(f, params)| f(&context, params))
    }

    #[track_caller]
    pub fn score_slice(&self, context: &KeySliceContext) -> f32 {
        crate::engine::unscored::touched_by(&self.slice, "key slice score");
        self.slice.iter().map(|(f, w, params)| w * f(context, params)).sum()
    }

    /// Returns the weighted score of each departure hook, in rule order, for `score_transition`.
    #[track_caller]
    pub fn score_departures(&self, context: &KeyDepartureContext) -> Vec<f32> {
        crate::engine::unscored::touched_by(&self.transition, "key departure score");
        let score = |(scorer, w, params): &Scorer<TransitionScorer>| match scorer {
            TransitionScorer::Departure(f) => Some(w * f(context, params)),
            TransitionScorer::Each(_) => None,
        };
        self.transition.iter().filter_map(score).collect()
    }

    /// Scores a transition, given the departure scores of its hypothesis from `score_departures`.
    /// They count only if the transition changes key; at the start of the piece there are none.
    #[track_caller]
    pub fn score_transition(&self, context: &KeyTransitionContext, departures: &[f32]) -> f32 {
        crate::engine::unscored::touched_by(&self.transition, "key transition score");
        let changes_key = context.departure().is_some();
        let mut departures = departures.iter();
        let score = |(scorer, w, params): &Scorer<TransitionScorer>| match scorer {
            TransitionScorer::Each(f) => w * f(context, params),
            TransitionScorer::Departure(_) => departures.next().filter(|_| changes_key).map_or(0.0, |d| *d),
        };
        self.transition.iter().map(score).sum()
    }

    #[track_caller]
    pub fn score_close(&self, context: &KeyCloseContext) -> f32 {
        crate::engine::unscored::touched_by(&self.close, "key close score");
        self.close.iter().map(|(f, w, params)| w * f(context, params)).sum()
    }
}
