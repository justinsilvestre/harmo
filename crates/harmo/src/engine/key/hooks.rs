//! The hooks of the key layer. What they receive is in `contexts.rs`.

use crate::engine::key::contexts::{
    KeyCloseContext, KeyDepartureContext, KeySliceContext, KeyTransitionContext,
};
use crate::engine::model::{Function, Reading};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::key::Key;

pub type ProposeKeysFn = fn(&Slice) -> Vec<Key>;
pub type InterpretFn = fn(Key, Chord) -> Vec<Function>;
/// Scoring hooks receive the context and the values of their rule's parameters.
pub type KeySliceFn = fn(&KeySliceContext, &[f64]) -> f32;
pub type KeyTransitionFn = fn(&KeyTransitionContext, &[f64]) -> f32;
pub type KeyDepartureFn = fn(&KeyDepartureContext, &[f64]) -> f32;
pub type KeyCloseFn = fn(&KeyCloseContext, &[f64]) -> f32;
/// Returns a rival reading of a slice for a candidate reading of it, or `None`.
pub type RivalCandidateFn = fn(&Reading, &Slice, &[f64]) -> Option<RivalCandidate>;
/// Reports whether a reading may open a new segment after an interpretation (a hard constraint).
pub type AdmitFn = fn(&KeyAdmitContext, &[f64]) -> bool;

/// What a rule that admits readings knows of the interpretation before a new segment:
/// the key it holds once its last segment closes, and whether a chord whose notes all lie in that key's scale
/// has sounded in the key's area.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct HeldKey {
    pub key: Key,
    pub diatonic_heard: bool,
}

/// What an admission hook receives: the key held before a new segment, `None` at the start of the piece,
/// and the reading proposed for the segment.
pub struct KeyAdmitContext<'a> {
    pub held: Option<HeldKey>,
    pub next: &'a Reading,
}

/// A rival reading that a rule names for a candidate reading.
#[derive(Clone, Copy, Debug)]
pub struct RivalCandidate {
    pub reading: Reading,
    /// How far below its fit to the slice the rival scores when the candidate limit would have dropped it
    /// and it is kept only as a rival.
    pub cost: f32,
}

#[derive(Clone, Copy)]
pub enum KeyHook {
    /// Proposes keys in which a new segment opening on this slice might be read.
    Propose(ProposeKeysFn),
    /// Lists the ways a chord can function in a key.
    Interpret(InterpretFn),
    /// Scores how well one slice fits a reading.
    Slice(KeySliceFn),
    /// Scores opening a new segment after the previous one.
    Transition(KeyTransitionFn),
    /// Scores opening a new segment in a different key from the previous one,
    /// from the hypothesis and the slice alone. Since the new reading plays no part,
    /// the engine scores it once per hypothesis and slice instead of once per new reading.
    Departure(KeyDepartureFn),
    /// Scores a segment once its extent is known.
    Close(KeyCloseFn),
    /// Names a rival reading of a slice for each candidate reading kept for a segment opening on it.
    /// When the proposers and interpreters produce the rival reading
    /// but its fit to the slice falls below the candidate limit, it is kept as a candidate as well,
    /// scored below its fit by the rival's cost.
    RivalCandidate(RivalCandidateFn),
    /// Decides whether a reading may open a new segment after an interpretation, from the key it holds.
    /// A reading that no interpretation held admits is not proposed, and a reading opens only after
    /// the interpretations that admit it.
    Admit(AdmitFn),
}

impl KeyHook {
    pub fn kind(&self) -> &'static str {
        match self {
            KeyHook::Propose(_) => "key_propose",
            KeyHook::Interpret(_) => "key_interpret",
            KeyHook::Slice(_) => "key_slice",
            KeyHook::Transition(_) => "key_transition",
            KeyHook::Departure(_) => "key_departure",
            KeyHook::Close(_) => "key_close",
            KeyHook::RivalCandidate(_) => "key_rival_candidate",
            KeyHook::Admit(_) => "key_admit",
        }
    }
}
