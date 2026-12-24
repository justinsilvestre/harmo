//! The hooks of the key layer, and what they receive.

use crate::engine::model::{Function, Reading};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::key::Key;

pub type ProposeKeysFn = fn(&Slice) -> Vec<Key>;
pub type InterpretFn = fn(Key, Chord) -> Vec<Function>;
/// Reports whether a reading may open a new segment after an interpretation (a hard constraint).
pub type AdmitFn = fn(&KeyAdmitContext, &[f64]) -> bool;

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
