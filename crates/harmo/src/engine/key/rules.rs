//! The key layer's hooks of a rule set.

use crate::engine::key::hooks::{
    AdmitFn, Admitted, InterpretFn, KeyAdmitContext, KeyHook, NotAdmitted, ProposeKeysFn,
};
use crate::engine::model::Reading;
use crate::score::slicing::Slice;
use crate::theory::key::Key;

/// The key layer's hooks, grouped by kind, in rule order.
#[derive(Default)]
pub struct KeyRules {
    pub proposers: Vec<ProposeKeysFn>,
    pub interpreters: Vec<InterpretFn>,
    pub admit: Vec<(AdmitFn, Box<[f64]>)>,
}

impl KeyRules {
    /// Adds a hook with the values of its rule's parameters.
    pub fn add(&mut self, hook: KeyHook, params: Box<[f64]>) {
        match hook {
            KeyHook::Propose(f) => self.proposers.push(f),
            KeyHook::Interpret(f) => self.interpreters.push(f),
            KeyHook::Admit(f) => self.admit.push((f, params)),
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

    /// Returns why the reading may open a new segment after an interpretation that holds `held`, or after nothing at the
    /// start of the piece, as the last admission hook gives it, or why a hook does not let it.
    pub fn admits(&self, held: Option<Key>, next: &Reading) -> Result<Admitted, NotAdmitted> {
        let context = KeyAdmitContext { held, next };
        self.admit.iter().try_fold(Admitted::Unrestricted, |_, (f, params)| f(&context, params))
    }
}
