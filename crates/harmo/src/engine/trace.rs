//! Explains a hypothesis by what the rules found along its path.
//!
//! Rules are pure, so the search stores only its hypotheses and the findings are rebuilt on demand.

use super::chord::hooks::ChordHook;
use super::finding::{Finding, FoundNote};
use super::layers::Layers;
use super::model::{ChordSegment, KeyHypothesisId};
use super::rule::Hook;
use super::ruleset::RuleSet;
use crate::score::slicing::Slice;

/// The member names of a chord, in the order root, third, fifth, seventh.
const MEMBERS: [&str; 4] = ["root", "third", "fifth", "seventh"];

/// Returns what the rules found in the segment that the key hypothesis `last` ends in, given the segment's span
/// of slices: the bass that the bass rules decided, reported under the first rule with a bass hook.
pub fn trace_findings(
    layers: &Layers,
    (slices, span): (&[Slice], (usize, usize)),
    rules: &RuleSet,
    last: KeyHypothesisId,
) -> Vec<Finding> {
    let segment = &layers.chord.get(layers.key.get(last).reads).unit;
    let is_bass_rule = |hooks: &[Hook]| hooks.iter().any(|h| matches!(h, Hook::Chord(ChordHook::Bass(_))));
    let rules_on = rules.rules.iter().zip(&rules.weights).filter(|(_, w)| **w != 0.0);
    let Some((rule, _)) = rules_on.into_iter().find(|(rule, _)| is_bass_rule(rule.hooks)) else {
        return vec![];
    };
    let Some((slice, index, member)) = bass_note(segment, slices, span) else { return vec![] };
    let mut finding = Finding::new("bass").at(slice).note(slice, index, MEMBERS[member]);
    finding.rule = rule.id;
    finding.found_notes = finding.notes.iter().map(|&n| found_note(slices, n)).collect();
    vec![finding]
}

/// Returns the segment's bass note as the bass rules decided it, as (slice index, note index, member),
/// at the first slice of the segment where it sounds.
fn bass_note(
    segment: &ChordSegment,
    slices: &[Slice],
    (first, end): (usize, usize),
) -> Option<(usize, usize, usize)> {
    let (midi, tpc) = segment.bass.note?;
    let member = segment.chord.member_index(tpc)?;
    (first..end).find_map(|i| {
        let index = slices[i].notes.iter().position(|n| n.midi == midi)?;
        Some((i, index, member))
    })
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
