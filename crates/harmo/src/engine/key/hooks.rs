//! The hooks of the key layer, and what they receive.

use crate::engine::decision::Passed;
use crate::engine::model::{Function, Reading};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::key::Key;

pub type ProposeKeysFn = fn(&Slice) -> Vec<Key>;
pub type InterpretFn = fn(Key, Chord) -> Vec<Function>;
/// Returns why a reading may open a new segment after an interpretation, or `None` where it may not (a hard constraint).
pub type AdmitFn = fn(&KeyAdmitContext, &[f64]) -> Option<Admitted>;

/// Why a reading may open a new segment after an interpretation, by the key it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admitted {
    /// No rule restricts it.
    Unrestricted,
    /// No key is held before the first chord.
    FirstChord,
    /// It is in the key held.
    KeyHeld,
    /// The chord's notes all lie in the scale of its key.
    InScale,
    /// The chord is a chord of the key held too, a common chord.
    CommonChord,
    /// The chord is an augmented sixth leading to the dominant of its key.
    AugmentedSixth,
    /// A unit test switched off the rule that did not admit it.
    #[cfg(test)]
    SwitchedOff,
}

impl Passed for Admitted {
    #[cfg(test)]
    const SWITCHED_OFF: Admitted = Admitted::SwitchedOff;
}

/// What an admission hook receives: the key held before a new segment, `None` at the start of the piece,
/// and the reading proposed for the segment.
pub struct KeyAdmitContext<'a> {
    pub held: Option<Key>,
    pub next: &'a Reading,
}

#[derive(Clone, Copy)]
pub enum KeyHook {
    /// Proposes keys in which a new segment opening on this slice might be read.
    Propose(ProposeKeysFn),
    /// Lists the ways a chord can function in a key.
    Interpret(InterpretFn),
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
            KeyHook::Admit(_) => "key_admit",
        }
    }
}
