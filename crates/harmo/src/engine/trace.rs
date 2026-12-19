//! Explains a hypothesis by running again each rule that reports findings along its path.
//!
//! Rules are pure, so the search stores only its hypotheses and the findings are rebuilt on demand.

use super::chord::trace::ChordTrace;
use super::finding::{Finding, FoundNote};
use super::key::trace::KeyTrace;
use super::layers::Layers;
use super::model::KeyHypothesisId;
use super::rule::Hook;
use super::ruleset::RuleSet;
use crate::score::slicing::Slice;

/// The member names of a chord, in the order root, third, fifth, seventh.
const MEMBERS: [&str; 4] = ["root", "third", "fifth", "seventh"];

/// Returns what each rule that reports findings found in the segment that the key hypothesis `last` ends in,
/// given the segment's span of slices, in rule order.
/// Each rule is run as the search ran it.
/// The bass that the bass rules decided is reported under the first rule with a bass hook.
pub fn trace_findings(
    layers: &Layers,
    (slices, span): (&[Slice], (usize, usize)),
    rules: &RuleSet,
    last: KeyHypothesisId,
) -> Vec<Finding> {
    let chord = ChordTrace::of(layers, slices, layers.key.get(last).reads, span);
    let key = KeyTrace::of(layers, slices, last, span);
    findings_of((&chord, &key), (slices, span), rules)
}

/// Returns what each rule found through its explainers, in rule order.
fn findings_of(
    (chord, key): (&ChordTrace, &KeyTrace),
    (slices, span): (&[Slice], (usize, usize)),
    rules: &RuleSet,
) -> Vec<Finding> {
    let mut all = Vec::new();
    let rules_with_params = rules.rules.iter().zip(&rules.weights).zip(&rules.params);
    for ((rule, _), params) in rules_with_params.filter(|((_, w), _)| **w != 0.0) {
        let mut found = Vec::new();
        for &explainer in rule.explainers {
            let _ = chord
                .explain(explainer, params, &mut found)
                .or_else(|| key.explain(explainer, params, &mut found));
        }
        let is_bass_rule =
            rule.hooks.iter().any(|h| matches!(h, Hook::Chord(super::chord::hooks::ChordHook::Bass(_))));
        let bass =
            chord.bass_note().filter(|_| is_bass_rule && !all.iter().any(|f: &Finding| f.kind == "bass"));
        if let Some((slice, index, member)) = bass {
            found.push(Finding::new("bass", 0.0).at(slice).note(slice, index, MEMBERS[member]));
        }
        for finding in &mut found {
            finding.rule = rule.id;
            finding.slice = finding.slice.or(Some(span.0));
            finding.found_notes = finding.notes.iter().map(|&n| found_note(slices, n)).collect();
        }
        all.extend(merged(found));
    }
    all
}

/// Merges each run of findings that name no notes and are alike but for their slice,
/// such as a rule's finding at every slice of one measure, into one finding with a `last_slice`.
fn merged(findings: Vec<Finding>) -> Vec<Finding> {
    let mut kept: Vec<Finding> = Vec::new();
    for finding in findings {
        let alike = |last: &Finding| {
            last.notes.is_empty()
                && finding.notes.is_empty()
                && last.kind == finding.kind
                && last.values.iter().filter(|(k, _)| **k != "last_slice").eq(finding.values.iter())
                && last.conditions == finding.conditions
        };
        match kept.last_mut() {
            Some(last) if alike(last) => {
                last.raw += finding.raw;
                last.values.insert("last_slice", finding.slice.into());
            }
            _ => kept.push(finding),
        }
    }
    kept
}

/// Describes a note of a slice, with where it began.
fn found_note(slices: &[Slice], (slice, index, role): (usize, usize, &'static str)) -> FoundNote {
    let note = slices[slice].notes[index];
    let mut onset_slice = slice;
    let same = |s: &Slice| s.notes.iter().find(|n| n.midi == note.midi && n.part == note.part).copied();
    while onset_slice > 0
        && same(&slices[onset_slice]).is_some_and(|n| !n.attacked)
        && same(&slices[onset_slice - 1]).is_some()
    {
        onset_slice -= 1;
    }
    let octave = note.midi.div_euclid(12) - 1;
    FoundNote {
        slice,
        name: format!("{}{}", crate::pitch::tpc_name(note.tpc), octave),
        midi: note.midi,
        onset: slices[onset_slice].start,
        part: note.part,
        melody: note.melody,
        role,
    }
}
