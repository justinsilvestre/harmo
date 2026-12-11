//! How the key of an engine reading relates to the key of an expert label.

use harmo::theory::key::Mode;
use harmo::theory::label::Label;
use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize)]
pub enum KeyRelation {
    /// The expert applies a chord to another degree of the key, and the engine modulates to that degree.
    ExpertTonicizes,
    /// The engine applies a chord to another degree of the key, and the expert modulates to that degree.
    EngineTonicizes,
    /// Major and minor keys that share a key signature, such as C and a.
    Relative,
    /// The engine's key lies a fifth above the expert's.
    Dominant,
    /// The engine's key lies a fifth below the expert's.
    Subdominant,
    /// The same tonic in the other mode, such as C and c.
    Parallel,
    Other,
}

impl KeyRelation {
    pub fn name(self) -> &'static str {
        match self {
            KeyRelation::ExpertTonicizes => "expert tonicizes, engine modulates",
            KeyRelation::EngineTonicizes => "engine tonicizes, expert modulates",
            KeyRelation::Relative => "relative",
            KeyRelation::Dominant => "dominant",
            KeyRelation::Subdominant => "subdominant",
            KeyRelation::Parallel => "parallel",
            KeyRelation::Other => "other",
        }
    }
}

/// Relates the key of the engine's label to that of the expert's, which must differ.
pub fn relate_keys(expert: &Label, engine: &Label) -> KeyRelation {
    if is_tonicization_of(expert, engine) {
        return KeyRelation::ExpertTonicizes;
    }
    if is_tonicization_of(engine, expert) {
        return KeyRelation::EngineTonicizes;
    }
    let (from, to) = (expert.key, engine.key);
    match (from.mode == to.mode, to.tonic - from.tonic) {
        (false, 0) => KeyRelation::Parallel,
        (false, 3) if from.mode == Mode::Major => KeyRelation::Relative,
        (false, -3) if from.mode == Mode::Minor => KeyRelation::Relative,
        (_, 1) => KeyRelation::Dominant,
        (_, -1) => KeyRelation::Subdominant,
        _ => KeyRelation::Other,
    }
}

/// Reports whether `applied` tonicizes the tonic of the key that `local` is read in.
pub fn is_tonicization_of(applied: &Label, local: &Label) -> bool {
    applied.key != local.key && applied.tonicized.is_some_and(|t| t.tonic == local.key.tonic)
}
