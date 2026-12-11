//! Explains a hypothesis by re-evaluating each rule along its path.
//!
//! Rules are pure, so the search stores only scores and the trace is rebuilt on demand.

pub mod difference;
pub mod lead_in;

use super::chord::trace::ChordTrace;
use super::finding::{Finding, FoundNote};
use super::key::hooks::KeyHook;
use super::key::trace::KeyTrace;
use super::layers::Layers;
use super::model::KeyHypothesisId;
use super::path::SegmentReading;
use super::rule::{Hook, Topic};
use super::ruleset::RuleSet;
use super::search::Analysis;
use crate::score::slicing::Slice;
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Contribution {
    pub rule: &'static str,
    pub hook: &'static str,
    pub topic: Topic,
    /// The rule's unweighted evidence, summed over the segment.
    pub raw: f32,
    pub weighted: f32,
}

/// Returns each scoring rule's contribution to one segment of a hypothesis, in rule order.
/// Each rule is evaluated again on the hypothesis of its own layer that the segment ends in.
pub fn trace_segment(
    analysis: &Analysis,
    slices: &[Slice],
    rules: &RuleSet,
    segment: &SegmentReading,
) -> Vec<Contribution> {
    trace_hooks(&analysis.layers, (slices, segment.slices), rules, segment.hypothesis, true)
}

/// Returns each scoring rule's contribution to the segment that the key hypothesis `last` ends in,
/// given the segment's span of slices, in rule order.
/// Without `with_slice_hooks`, it leaves out the slice hooks, which read only the segment's own slices.
pub fn trace_hooks(
    layers: &Layers,
    (slices, span): (&[Slice], (usize, usize)),
    rules: &RuleSet,
    last: KeyHypothesisId,
    with_slice_hooks: bool,
) -> Vec<Contribution> {
    let chord = ChordTrace::of(layers, slices, layers.key.get(last).reads, span);
    let key = KeyTrace::of(layers, slices, last, span);
    let kept = |kind: &str| with_slice_hooks || !is_segment_hook(kind);
    contributions_of((&chord, &key), rules, &kept)
}

/// Returns each rule's contribution to opening the segment that the key hypothesis `last` ends in after the
/// hypothesis `after`, in place of its own parent: the transition and departure hooks alone, in rule order.
/// `span` is the segment's span of slices.
pub fn trace_opening(
    layers: &Layers,
    (slices, span): (&[Slice], (usize, usize)),
    rules: &RuleSet,
    (after, last): (KeyHypothesisId, KeyHypothesisId),
) -> Vec<Contribution> {
    let chords = (layers.key.get(after).reads, layers.key.get(last).reads);
    let chord = ChordTrace::after(layers, slices, chords, span);
    let key = KeyTrace::after(layers, slices, (after, last), span);
    contributions_of((&chord, &key), rules, &is_opening_hook)
}

/// Reports whether a hook of the given kind scores nothing but the segment's own slices and reading:
/// a slice hook, or a rival candidate's cost for keeping the reading on its opening slice.
fn is_segment_hook(kind: &str) -> bool {
    kind.ends_with("_slice") || kind == "key_rival_candidate"
}

/// Reports whether a hook of the given kind scores the move into a segment rather than the segment itself.
pub fn is_opening_hook(kind: &str) -> bool {
    kind.ends_with("_transition") || kind.ends_with("_departure")
}

/// Returns each scoring rule's contribution through the hooks whose kinds `kept` accepts, in rule order.
fn contributions_of(
    (chord, key): (&ChordTrace, &KeyTrace),
    rules: &RuleSet,
    kept: &dyn Fn(&str) -> bool,
) -> Vec<Contribution> {
    let mut contributions = Vec::new();
    let rules_with_params = rules.rules.iter().zip(&rules.weights).zip(&rules.params);
    let admitted = key.admitted();
    for (index, ((rule, &weight), params)) in
        rules_with_params.enumerate().filter(|(_, ((_, w), _))| **w != 0.0)
    {
        for hook in rule.hooks.iter().filter(|hook| kept(hook.kind())) {
            let raw = match *hook {
                Hook::Chord(hook) => chord.raw(hook, params),
                Hook::Key(KeyHook::RivalCandidate(_)) => {
                    admitted.filter(|a| usize::from(a.rule) == index).map(|a| a.raw)
                }
                Hook::Key(hook) => key.raw(hook, params),
            };
            let Some(raw) = raw else {
                continue;
            };
            let (rule, kind, topic) = (rule.id, hook.kind(), rule.topic);
            contributions.push(Contribution { rule, hook: kind, topic, raw, weighted: raw * weight });
        }
    }
    contributions
}

/// The member names of a chord, in the order root, third, fifth, seventh.
const MEMBERS: [&str; 4] = ["root", "third", "fifth", "seventh"];

/// Returns what each rule that reports findings found in the segment that the key hypothesis `last` ends in,
/// given the segment's span of slices, in rule order.
/// Each rule is run as the search ran it, so a finding's evidence is part of the rule's contribution.
/// The bass that the bass rules decided is reported under the first rule with a bass hook.
pub fn trace_findings(
    layers: &Layers,
    (slices, span): (&[Slice], (usize, usize)),
    rules: &RuleSet,
    last: KeyHypothesisId,
) -> Vec<Finding> {
    let chord = ChordTrace::of(layers, slices, layers.key.get(last).reads, span);
    let key = KeyTrace::of(layers, slices, last, span);
    findings_of((&chord, &key), (slices, span), rules, &|_| true)
}

/// Returns what each rule that reports findings found in opening the segment that the key hypothesis `last`
/// ends in after the hypothesis `after`, as `trace_opening` scores it: in its transition and departure alone.
pub fn trace_opening_findings(
    layers: &Layers,
    (slices, span): (&[Slice], (usize, usize)),
    rules: &RuleSet,
    (after, last): (KeyHypothesisId, KeyHypothesisId),
) -> Vec<Finding> {
    let chords = (layers.key.get(after).reads, layers.key.get(last).reads);
    let chord = ChordTrace::after(layers, slices, chords, span);
    let key = KeyTrace::after(layers, slices, (after, last), span);
    findings_of((&chord, &key), (slices, span), rules, &is_opening_hook)
}

/// Returns what each rule found through the explainers whose hook kinds `kept` accepts, in rule order.
fn findings_of(
    (chord, key): (&ChordTrace, &KeyTrace),
    (slices, span): (&[Slice], (usize, usize)),
    rules: &RuleSet,
    kept: &dyn Fn(&str) -> bool,
) -> Vec<Finding> {
    let mut all = Vec::new();
    let rules_with_params = rules.rules.iter().zip(&rules.weights).zip(&rules.params);
    for ((rule, &weight), params) in rules_with_params.filter(|((_, w), _)| **w != 0.0) {
        let mut found = Vec::new();
        for &explainer in rule.explainers.iter().filter(|explainer| kept(explainer.kind())) {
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
            finding.weighted = finding.raw * weight;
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
                last.weighted += finding.weighted;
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
