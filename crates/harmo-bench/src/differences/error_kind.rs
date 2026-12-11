//! The kinds of error a wrong frame can show, and how a wrong label is assigned to one.

use super::chord_relation::{QualityChange, RootInterval, quality_change, root_interval};
use super::key::relation::{KeyRelation, relate_keys};
use super::producibility::Gap;
use harmo::theory::label::Label;

/// Why the engine's first-ranked reading differs from the expert's label at a frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ErrorKind {
    /// The piece's analysts label the frame differently, so it is judged separately.
    Disagreement,
    NoReading,
    /// The engine has the expert's label, but its chord change falls up to a quarter note away.
    Timing,
    /// The engine has no way to produce the expert's label.
    Unproducible(Gap),
    Key {
        relation: KeyRelation,
        is_sustained: bool,
    },
    Root(RootInterval),
    /// The same key and chord, read as an applied chord by one side and not by the other.
    Function,
    Quality(QualityChange),
    Inversion,
}

impl ErrorKind {
    /// Returns the broad group the kind belongs to.
    pub fn group(self) -> &'static str {
        match self {
            ErrorKind::Disagreement => "disagreement",
            ErrorKind::NoReading => "no reading",
            ErrorKind::Timing => "timing",
            ErrorKind::Unproducible(_) => "unproducible",
            ErrorKind::Key { .. } => "key",
            ErrorKind::Root(_) => "root",
            ErrorKind::Function => "function",
            ErrorKind::Quality(_) => "quality",
            ErrorKind::Inversion => "inversion",
        }
    }

    /// Returns a name such as "key: relative, sustained" that identifies the kind.
    pub fn name(self) -> String {
        let detail = match self {
            ErrorKind::Unproducible(gap) => gap.name().to_string(),
            ErrorKind::Key { relation, is_sustained } => {
                format!("{}, {}", relation.name(), if is_sustained { "sustained" } else { "brief" })
            }
            ErrorKind::Root(interval) => interval.name().to_string(),
            ErrorKind::Quality(change) => change.name().to_string(),
            _ => return self.group().to_string(),
        };
        format!("{}: {detail}", self.group())
    }
}

/// Classifies how a wrong engine label differs from a producible expert label,
/// checking the key first, then the root, the function, the quality and the inversion.
/// A key error is sustained when the two keys stay apart for `is_sustained_key` frames.
pub fn classify_difference(expert: &Label, engine: &Label, is_sustained_key: bool) -> ErrorKind {
    if expert.key != engine.key {
        ErrorKind::Key { relation: relate_keys(expert, engine), is_sustained: is_sustained_key }
    } else if expert.root != engine.root {
        ErrorKind::Root(root_interval(expert, engine))
    } else if expert.secondary != engine.secondary {
        ErrorKind::Function
    } else if expert.quality != engine.quality {
        ErrorKind::Quality(quality_change(expert.quality, engine.quality))
    } else {
        ErrorKind::Inversion
    }
}
