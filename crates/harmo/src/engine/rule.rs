//! The interface between the engine and the rules it hooks into.

use super::chord::hooks::ChordHook;
use super::finding::Explainer;
use super::key::hooks::KeyHook;
use serde::Serialize;

/// What a rule judges: chords, keys, or the functions of chords in keys.
/// A rule's id and file are prefixed by its topic.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub enum Topic {
    Chord,
    Key,
    Function,
}

impl Topic {
    /// Returns the layer of the search whose rules judge the topic.
    /// Function rules belong to the key layer, which hears keys and functions together.
    pub fn layer(self) -> Layer {
        match self {
            Topic::Chord => Layer::Chord,
            Topic::Key | Topic::Function => Layer::Key,
        }
    }
}

/// A layer of the search, named for its unit. The layers are listed in order, lowest first:
/// each reads the one before it, and the last holds complete interpretations.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize)]
pub enum Layer {
    Chord,
    Key,
}

impl Layer {
    /// The layer whose hypotheses are complete interpretations, which the search holds.
    pub const TOP: Layer = Layer::Key;
}

/// A pointer into the source catalog, e.g. a page range in a textbook.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Citation {
    pub source: &'static str,
    pub locator: &'static str,
}

/// A rule's reasoning as a teacher would put it to a student, for one kind of finding,
/// with the page of one of the rule's citations that states it.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Principle {
    /// The finding it explains: a finding's kind, or a kind and one of its conditions, as `seventh.short`.
    pub about: &'static str,
    pub text: &'static str,
    /// The index of the citation, among the rule's, that states it.
    pub citation: usize,
    /// The page or pages of that citation that state it, such as "p. 247".
    pub pages: &'static str,
}

/// A rule: one judgment, documented with its sources, made at one or more hooks of one layer.
///
/// Scoring hooks return unweighted evidence; the engine multiplies it by the rule's weight.
/// A judgment that is scored in parts at different moments, such as a cost charged when
/// something begins and repaid when it is resolved, hooks in at each of them,
/// so that its parts share one weight and one set of parameters.
/// Generator and constraint hooks are switched off by a weight of zero.
#[derive(Clone, Copy)]
pub struct Rule {
    pub id: &'static str,
    /// Where the rule is registered in the source, as `file:line`, from `file!()` and `line!()`,
    /// so that it cannot go stale; its hooks are the functions it names there.
    pub location: &'static str,
    pub topic: Topic,
    pub summary: &'static str,
    pub citations: &'static [Citation],
    /// The rule's reasoning in a teacher's words, one statement for each kind of finding that explains it.
    pub principles: &'static [Principle],
    /// The rule's scoring hooks run with a recorder, so that a trace can say what the rule found;
    /// empty for a rule that reports no findings.
    pub explainers: &'static [Explainer],
    pub default_weight: f32,
    /// The constants inside the rule that can be overridden at runtime, in the order of their `index`.
    pub params: &'static [Param],
    /// The hooks at which the rule scores, all in the same layer.
    pub hooks: &'static [Hook],
}

impl Rule {
    /// Returns the default value of each of the rule's parameters, in order.
    pub fn default_params(&self) -> Vec<f64> {
        self.params.iter().map(|p| p.default).collect()
    }

    /// Returns the layer of the search whose state the rule's hooks receive.
    pub fn layer(&self) -> Layer {
        self.hooks[0].layer()
    }

    /// Returns the names of the kinds of the rule's hooks, such as `key_departure`.
    pub fn hook_kinds(&self) -> Vec<&'static str> {
        self.hooks.iter().map(Hook::kind).collect()
    }
}

/// A constant inside a rule, such as a threshold, a duration or a ratio,
/// that can be overridden at runtime as `<rule id>.<name>` beside the rule weights.
///
/// A scoring hook receives the values of its rule's parameters in order and reads each one with `read`.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Param {
    /// The parameter's position in its rule's `params`.
    pub index: usize,
    pub name: &'static str,
    pub default: f64,
    pub unit: &'static str,
    /// Where the default comes from: "cited: <source, page>", or "measured:
    /// <sweep or commit>" with the values tried and what they gave.
    pub provenance: &'static str,
}

impl Param {
    #[inline]
    pub fn read(&self, values: &[f64]) -> f64 {
        values[self.index]
    }
}

/// The point at which a rule hooks into the search, by the layer whose state it receives.
#[derive(Clone, Copy)]
pub enum Hook {
    Chord(ChordHook),
    Key(KeyHook),
}

impl Hook {
    /// Returns the layer of the search whose state the hook receives.
    pub fn layer(&self) -> Layer {
        match self {
            Hook::Chord(_) => Layer::Chord,
            Hook::Key(_) => Layer::Key,
        }
    }

    /// Reports whether the hook only scores: a slice, transition, departure or close hook, which adds to a
    /// hypothesis's score and decides nothing else.
    pub fn only_scores(&self) -> bool {
        ["_slice", "_transition", "_departure", "_close"].iter().any(|end| self.kind().ends_with(end))
    }

    /// Reports whether the hook serves only a search that cuts by score: it names a rival chord or reading, or
    /// readings kept beyond the limit on candidates, so that a score cut does not drop them.
    pub fn serves_score_cut(&self) -> bool {
        ["chord_rival", "chord_keep", "key_rival_candidate"].contains(&self.kind())
    }

    /// Returns the name of the hook's kind, prefixed by its layer, such as `chord_slice`.
    pub fn kind(&self) -> &'static str {
        match self {
            Hook::Chord(hook) => hook.kind(),
            Hook::Key(hook) => hook.kind(),
        }
    }
}
