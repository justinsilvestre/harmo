//! Decides whether the engine could produce a label at all,
//! by asking the rule set's own chord proposers and vocabulary.

use harmo::engine::ruleset::RuleSet;
use harmo::score::slicing::Slice;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode, all_keys};
use harmo::theory::label::Label;
use harmo::theory::label::equivalence::{is_applied_in_other_key, is_leading_tone_chord_of_either_mode};
use serde::Serialize;

/// Why the engine cannot produce a label.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize)]
pub enum Gap {
    /// The expert's pitch set matches no chord template, for example a chord with an added sixth.
    UnknownQuality,
    /// The key is not among those the engine can represent.
    KeyOutOfRange,
    /// The vocabulary has no reading of the chord in the key.
    ChordNotInKey,
    /// The label applies the chord to another degree, but the engine reads it in the key itself.
    AppliedReadInKey,
    /// The label gives the chord a function other
    /// than dominant or leading tone in the tonicized key, such as ii/V or IV/IV.
    AppliedNonDominant,
    /// The label applies a dominant or leading-tone chord to a degree the engine does not tonicize.
    AppliedTargetMissing,
    /// The vocabulary allows the reading, but no rule proposes the chord,
    /// or no rule proposes the key, on any of the label's slices.
    NotProposed,
    /// No rule proposes the key on any of the label's slices.
    /// Only the key alone is checked for this; the whole label counts it as `NotProposed`.
    KeyNotProposed,
}

impl Gap {
    pub fn name(self) -> &'static str {
        match self {
            Gap::UnknownQuality => "quality outside the chord templates",
            Gap::KeyOutOfRange => "key outside the engine's keys",
            Gap::ChordNotInKey => "chord not in the key's vocabulary",
            Gap::AppliedReadInKey => "applied chord read in the key",
            Gap::AppliedNonDominant => "non-dominant applied function",
            Gap::AppliedTargetMissing => "target cannot be tonicized",
            Gap::NotProposed => "chord not proposed from the notes",
            Gap::KeyNotProposed => "key not proposed from the notes",
        }
    }
}

/// Returns why the engine cannot produce `label` on any of `slices`, or `None` if it can.
pub fn find_gap(rules: &RuleSet, label: &Label, slices: &[Slice]) -> Option<Gap> {
    if label.quality == Quality::Other {
        return Some(Gap::UnknownQuality);
    }
    if !all_keys().contains(&label.key) {
        return Some(Gap::KeyOutOfRange);
    }
    let chord = Chord::new(label.root, label.quality);
    vocabulary_gap(rules, label, chord).or_else(|| proposal_gap(rules, label, chord, slices))
}

/// Returns why the engine cannot produce `label` on any of `slices`,
/// nor any label that the equivalences counts as the same wherever it stands,
/// or `None` if it can produce one of them.
/// Those are, for an applied chord X/Y, X in the key that Y stands for,
/// and a leading-tone chord applied to the same root in the other mode.
pub fn find_equivalent_gap(rules: &RuleSet, label: &Label, slices: &[Slice]) -> Option<Gap> {
    let gap = find_gap(rules, label, slices)?;
    let is_producible = |other: &Label| find_gap(rules, other, slices).is_none();
    (!equivalent_labels(label).iter().any(is_producible)).then_some(gap)
}

fn equivalent_labels(label: &Label) -> Vec<Label> {
    let Some(target) = label.tonicized else {
        return Vec::new();
    };
    let other_mode = match target.mode {
        Mode::Major => Mode::Minor,
        Mode::Minor => Mode::Major,
    };
    let (chord, bass) = (label.chord(), label.bass());
    let in_target_key = Label::new(target, None, chord, bass);
    let to_other_mode = Label::new(label.key, Some(Key::new(target.tonic, other_mode)), chord, bass);
    let is_equivalent = |other: &Label| {
        is_applied_in_other_key(label, other) || is_leading_tone_chord_of_either_mode(label, other)
    };
    [in_target_key, to_other_mode].into_iter().filter(is_equivalent).collect()
}

fn vocabulary_gap(rules: &RuleSet, label: &Label, chord: Chord) -> Option<Gap> {
    let readings: Vec<_> =
        rules.key.interpreters.iter().flat_map(|interpret| interpret(label.key, chord)).collect();
    if readings.iter().any(|function| has_same_numeral(label, function.tonicized, chord)) {
        return None;
    }
    let is_dominant_function = matches!(label.degree.number, 5 | 7);
    Some(match label.tonicized {
        None => Gap::ChordNotInKey,
        Some(_) if readings.iter().any(|function| function.tonicized.is_none()) => Gap::AppliedReadInKey,
        Some(_) if !is_dominant_function => Gap::AppliedNonDominant,
        Some(_) => Gap::AppliedTargetMissing,
    })
}

/// Reports whether reading `chord` as tonicizing `tonicized` gives the label's degree
/// and secondary degree, which is all the benchmark compares.
/// The mode of a tonicized key matters only where it changes a degree,
/// as it does for leading-tone chords but not for dominants.
fn has_same_numeral(label: &Label, tonicized: Option<Key>, chord: Chord) -> bool {
    let reading = Label::new(label.key, tonicized, chord, chord.root);
    reading.degree == label.degree && reading.secondary == label.secondary
}

fn proposal_gap(rules: &RuleSet, label: &Label, chord: Chord, slices: &[Slice]) -> Option<Gap> {
    let is_proposed = |index: usize| {
        rules.key.propose(&slices[index]).contains(&label.key)
            && rules
                .chord
                .proposers
                .iter()
                .any(|(propose, params)| propose(slices, index, params).contains(&chord))
    };
    (!(0..slices.len()).any(is_proposed)).then_some(Gap::NotProposed)
}
