//! How two chords with different roots or qualities relate.

use harmo::pitch::pitch_class;
use harmo::theory::chord::Quality;
use harmo::theory::label::Label;
use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize)]
pub enum RootInterval {
    Third,
    Fifth,
    Step,
    /// A tritone, or two spellings of the same pitch.
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize)]
pub enum QualityChange {
    /// The engine adds a seventh to the expert's triad.
    ExtraSeventh,
    /// The engine reads a triad where the expert hears a seventh chord built on it.
    MissingSeventh,
    Other,
}

impl RootInterval {
    pub fn name(self) -> &'static str {
        match self {
            RootInterval::Third => "third",
            RootInterval::Fifth => "fifth",
            RootInterval::Step => "step",
            RootInterval::Other => "other",
        }
    }
}

impl QualityChange {
    pub fn name(self) -> &'static str {
        match self {
            QualityChange::ExtraSeventh => "extra seventh",
            QualityChange::MissingSeventh => "missing seventh",
            QualityChange::Other => "other",
        }
    }
}

/// Classifies the interval between two roots by pitch class, in either direction.
pub fn root_interval(a: &Label, b: &Label) -> RootInterval {
    match pitch_class(b.root - a.root) {
        3 | 4 | 8 | 9 => RootInterval::Third,
        5 | 7 => RootInterval::Fifth,
        1 | 2 | 10 | 11 => RootInterval::Step,
        _ => RootInterval::Other,
    }
}

/// Classifies how the engine's chord quality differs from the expert's.
pub fn quality_change(expert: Quality, engine: Quality) -> QualityChange {
    if adds_seventh(expert, engine) {
        QualityChange::ExtraSeventh
    } else if adds_seventh(engine, expert) {
        QualityChange::MissingSeventh
    } else {
        QualityChange::Other
    }
}

/// Reports whether `seventh` is a seventh chord built on the triad `triad`, as V7 is on V.
pub fn adds_seventh(triad: Quality, seventh: Quality) -> bool {
    !triad.is_seventh() && seventh.is_seventh() && seventh.template()[..3] == *triad.template()
}

/// Formats a label as its numeral in root position, such as "V7/V" or "viio".
pub fn root_position_figure(label: &Label) -> String {
    Label { inversion: 0, ..*label }.figure()
}
