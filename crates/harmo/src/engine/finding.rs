//! What a rule found when it scored a segment: the notes it looked at and what it judged each to be,
//! the quantities it measured and the conditions that applied.
//!
//! A rule that reports findings scores through one function generic over a `Recorder`.
//! The search calls it with `Silent`, which records nothing and compiles away,
//! and a trace calls it with a list, so the findings and the score come from the same code.

use super::chord::hooks::{ChordCloseContext, ChordSliceContext};
use super::key::contexts::{KeyCloseContext, KeyDepartureContext, KeySliceContext, KeyTransitionContext};
use super::key::hooks::KeyAdmitContext;
use serde::Serialize;
use std::collections::BTreeMap;

/// One thing a rule found at one place, with its share of the rule's evidence there.
#[derive(Clone, Debug, Serialize)]
pub struct Finding {
    /// The rule's id, filled in by the trace.
    pub rule: &'static str,
    /// What was found, such as `nonchord_tone` or `seventh_share`.
    pub kind: &'static str,
    /// The slice the finding is about; the trace fills in the segment's first slice when the rule leaves it out.
    pub slice: Option<usize>,
    /// The notes looked at, as (slice index, index of the note in the slice, what the rule judged it).
    #[serde(skip)]
    pub notes: Vec<(usize, usize, &'static str)>,
    /// The notes looked at, as the trace describes them for the document.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub found_notes: Vec<FoundNote>,
    /// The quantities measured, by name.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<&'static str, serde_json::Value>,
    /// The conditions of the rule that applied, such as `followed_by_step`, each with the way it bears on the reading.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<Condition>,
    /// The finding's share of the rule's unweighted evidence.
    pub raw: f32,
    /// The finding's share of the rule's weighted contribution, filled in by the trace.
    pub weighted: f32,
}

impl Finding {
    pub fn new(kind: &'static str, raw: f32) -> Finding {
        Finding {
            rule: "",
            kind,
            slice: None,
            notes: Vec::new(),
            found_notes: Vec::new(),
            values: BTreeMap::new(),
            conditions: Vec::new(),
            raw,
            weighted: 0.0,
        }
    }

    pub fn at(self, slice: usize) -> Finding {
        Finding { slice: Some(slice), ..self }
    }

    pub fn note(mut self, slice: usize, index: usize, role: &'static str) -> Finding {
        self.notes.push((slice, index, role));
        self
    }

    pub fn value(mut self, name: &'static str, value: impl Into<serde_json::Value>) -> Finding {
        self.values.insert(name, value.into());
        self
    }

    pub fn condition(mut self, name: &'static str, bears: Bears) -> Finding {
        self.conditions.push(Condition { name, bears });
        self
    }

    /// Adds the condition when `applies` holds.
    pub fn condition_if(self, applies: bool, name: &'static str, bears: Bears) -> Finding {
        if applies { self.condition(name, bears) } else { self }
    }

    /// Reports whether a condition of the given name applied.
    pub fn has(&self, name: &str) -> bool {
        self.conditions.iter().any(|c| c.name == name)
    }
}

/// A condition of a rule that applied, and how the rule lets it bear on the reading it scores.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Condition {
    pub name: &'static str,
    pub bears: Bears,
}

/// How a condition bears on the reading a rule scores: in the rule, it lowers the reading's cost or raises
/// its evidence (`For`), raises its cost (`Against`), or only says how the finding was taken (`Neither`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Bears {
    For,
    Against,
    Neither,
}

/// A note that a finding names, located in the score.
#[derive(Clone, Debug, Serialize)]
pub struct FoundNote {
    pub slice: usize,
    /// The note's name with its octave, such as `C4`.
    pub name: String,
    pub midi: i32,
    /// Where the note begins, in quarter notes, which may be before the slice.
    pub onset: f64,
    pub part: u16,
    pub melody: bool,
    /// What the rule judged the note to be, such as `third` or `nonchord`.
    pub role: &'static str,
}

/// Receives what a rule finds as it scores.
pub trait Recorder {
    /// Whether findings are kept. Rules build a finding only when this is true.
    const ON: bool;
    fn record(&mut self, finding: Finding);
}

/// Records nothing: the recorder the search uses.
pub struct Silent;

impl Recorder for Silent {
    const ON: bool = false;
    fn record(&mut self, _: Finding) {}
}

impl Recorder for Vec<Finding> {
    const ON: bool = true;
    fn record(&mut self, finding: Finding) {
        self.push(finding);
    }
}

/// A rule's scoring hook run with a recorder: it returns the same evidence as the hook
/// and records what it found. Each variant matches a hook of the same name.
#[derive(Clone, Copy)]
pub enum Explainer {
    ChordSlice(fn(&ChordSliceContext, &[f64], &mut Vec<Finding>) -> f32),
    ChordClose(fn(&ChordCloseContext, &[f64], &mut Vec<Finding>) -> f32),
    KeySlice(fn(&KeySliceContext, &[f64], &mut Vec<Finding>) -> f32),
    KeyTransition(fn(&KeyTransitionContext, &[f64], &mut Vec<Finding>) -> f32),
    KeyDeparture(fn(&KeyDepartureContext, &[f64], &mut Vec<Finding>) -> f32),
    KeyClose(fn(&KeyCloseContext, &[f64], &mut Vec<Finding>) -> f32),
    /// An admission hook run with a recorder: it returns whether the hook admits the reading.
    KeyAdmit(fn(&KeyAdmitContext, &[f64], &mut Vec<Finding>) -> bool),
}

impl Explainer {
    /// Returns the kind of the hook the explainer runs, such as `chord_slice`.
    pub fn kind(&self) -> &'static str {
        match self {
            Explainer::ChordSlice(_) => "chord_slice",
            Explainer::ChordClose(_) => "chord_close",
            Explainer::KeySlice(_) => "key_slice",
            Explainer::KeyTransition(_) => "key_transition",
            Explainer::KeyDeparture(_) => "key_departure",
            Explainer::KeyClose(_) => "key_close",
            Explainer::KeyAdmit(_) => "key_admit",
        }
    }
}
