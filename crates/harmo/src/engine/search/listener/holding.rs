//! What the search keeps after a slice: one hypothesis for each state, and the
//! answers to the states' open questions carried beside them (`answers`).

use crate::engine::decision::Kept;
use crate::engine::layers::reasons::WhyHeld;
use crate::engine::model::KeyHypothesisId;
use crate::engine::search::listener::keys::OutOfPlay;
use crate::engine::search::listener::opening::{OutOfOpening, Stated};
use crate::engine::search::pending::PendingKeyHypothesis;
use crate::memory::key::play::KeysNow;

/// The hypotheses kept after a slice: one for each listener state, in the order the states were first proposed,
/// then the answers carried beside them, in the same order; each with the pasts merged into it and the keys in
/// play in its state.
pub struct Holding {
    pub kept: Kept<PendingKeyHypothesis, WhyHeld>,
    /// For each hypothesis kept, the pasts merged into it, here or where its chord begins at the slice, each once, in the
    /// order they were stored.
    pub pasts: Vec<Vec<KeyHypothesisId>>,
    /// For each hypothesis kept, the keys in play in its state.
    pub keys: Vec<KeysNow>,
    /// How many of the hypotheses kept, from the first, are held for their states.
    pub states: usize,
    /// The hypotheses dropped by their opening key, and those dropped by the key they name their chord in.
    pub by_opening: Vec<(Stated, OutOfOpening)>,
    pub by_key: Vec<(Stated, OutOfPlay)>,
}
