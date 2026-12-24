//! Why each hypothesis stored was let in and kept, as the steps of the search decided it.

use crate::engine::chord::rules::Proposers;
use crate::engine::layers::Layers;
use crate::engine::model::KeyHypothesisId;
use crate::engine::parents::opens::Opens;
use crate::engine::search::listener::chord::Enters;
use crate::engine::search::listener::keys::{NamedIn, WhyNamed};
use crate::engine::search::listener::merge::Stands;

/// Why a hypothesis is held after the slice it is stored at: what each step gave for keeping it, in turn.
pub type WhyHeld = (WhyNamed, Stands);

/// Why a new chord began, in the reading a hypothesis gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Began {
    /// The rules that proposed the chord (`ChordRules::ids_of`).
    pub by: Proposers,
    /// Why the reading opens after the hypothesis before.
    pub opens: Opens,
    /// Why the chord enters.
    pub enters: Enters,
}

/// Why the reading that a hypothesis gives its last chord was let in.
#[derive(Clone, Copy, Debug)]
pub struct LetIn {
    /// Why the chord began, in this key or in the one it was first named in.
    pub began: Began,
    /// Why the chord could be named in the key of the reading where it was first named so: `NamedIn::BroughtIn` where
    /// that was after it began.
    pub named: NamedIn,
    /// The hypothesis stored where the reading was let in.
    pub at: KeyHypothesisId,
}

impl Layers {
    /// Returns why the reading that a hypothesis gives its last chord was let in, as its own history has it.
    pub fn let_in(&self, hypothesis: KeyHypothesisId) -> LetIn {
        let mut last = hypothesis;
        let mut named: Option<(NamedIn, KeyHypothesisId)> = None;
        loop {
            let (((chord, _), key), _) = self.reasons[last.0 as usize];
            if key == NamedIn::BroughtIn {
                named = named.or(Some((key, last)));
            }
            if let Some(began) = chord.began() {
                let (named, at) = named.unwrap_or((key, last));
                return LetIn { began, named, at };
            }
            last = self.key.get(last).parent;
        }
    }
}
