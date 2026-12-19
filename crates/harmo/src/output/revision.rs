//! Why the listener came to hear a span as the reading ranked first at the end, when it heard it otherwise
//! at the time: the rules that found something in the new hearing or the old one since the two parted,
//! with what each found.

use super::analysis::{ReadingOutput, reading_output};
use crate::engine::finding::Finding;
use crate::engine::history::reading_at;
use crate::engine::model::{KeyHypothesisId, Reading};
use crate::engine::path::{SegmentReading, parted_at, segment_covering, segments_of};
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Analysis;
use crate::engine::trace::trace_findings;
use crate::score::model::Score;
use crate::score::slicing::Slice;
use crate::score::slicing::measure_at;
use serde::Serialize;

/// The rules whose findings a revision leaves out: the chord fit names every note of every slice,
/// which the chord's own explanation already gives.
const LEFT_OUT: &[&str] = &["chord.compatibility"];

/// How the hearing of a span's first slice changed to the reading ranked first at the end.
#[derive(Serialize)]
pub struct RevisionOutput {
    /// What changed: `chord`, `key` or both.
    pub about: Vec<&'static str>,
    /// The slice after which the listener first ranks the reading first, after the readings were offered.
    pub slice: usize,
    pub time: f64,
    pub measure: String,
    /// The reading of the span ranked first just before.
    pub from: ReadingOutput,
    /// The reading the new hearing gives the span.
    pub to: ReadingOutput,
    /// How the new hearing reads the music at that slice, where the change is heard.
    pub heard_there: ReadingOutput,
    /// Where the two hearings part, in quarter notes, and its measure.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parted: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parted_measure: Option<String>,
    /// The rules that found something in either hearing since they parted, in rule order, with what each found
    /// in each hearing.
    pub rules: Vec<RevisionRule>,
    /// Where the hearing comes round to the reading for the last time, when it turns away and back after the change.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept_from: Option<KeptFrom>,
    /// The earlier measure that the measure of the change repeats note for note, when it is one of the few before it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeats: Option<String>,
}

#[derive(Serialize)]
pub struct KeptFrom {
    pub slice: usize,
    pub time: f64,
    pub measure: String,
}

#[derive(Serialize)]
pub struct RevisionRule {
    pub rule: &'static str,
    /// What the rule found in the new hearing's segments since the two parted.
    pub to: Vec<Finding>,
    /// What it found in the old hearing's.
    pub from: Vec<Finding>,
}

/// What finding a revision needs.
pub struct RevisionContext<'a> {
    pub score: &'a Score,
    pub slices: &'a [Slice],
    pub analysis: &'a Analysis,
    pub rules: &'a RuleSet,
}

/// Returns how the hearing of the segment's first slice came round to the segment's reading after the slice
/// `offered` whose beam offered the readings: once for its chord and once for its key, or once for both
/// when they changed together. Empty when the reading ranked first then already had both.
pub fn revisions_output(
    context: &RevisionContext,
    segment: &SegmentReading,
    offered: usize,
) -> Vec<RevisionOutput> {
    let leaders = leaders(context, segment.slices.0);
    let leader_at = |slice: usize| leaders.iter().take_while(|(s, _)| *s <= slice).last().map(|&(_, r)| r);
    let target = segment.reading;
    let agrees = |about: About, reading: Reading| match about {
        About::Chord => reading.chord == target.chord,
        About::Key => reading.function.key == target.function.key,
    };
    let change_of = |about: About| -> Option<usize> {
        let then = leader_at(offered)?;
        if agrees(about, then) {
            return None;
        }
        leaders
            .iter()
            .find(|&&(slice, reading)| slice > offered && agrees(about, reading))
            .map(|&(slice, _)| slice)
    };
    let last_change = |about: About| {
        let mut last = None;
        let mut agreed = leader_at(offered).is_some_and(|r| agrees(about, r));
        for &(slice, reading) in leaders.iter().filter(|(slice, _)| *slice > offered) {
            if agrees(about, reading) && !agreed {
                last = Some(slice);
            }
            agreed = agrees(about, reading);
        }
        last
    };
    let mut changes: Vec<(usize, Vec<&'static str>, Option<usize>)> = Vec::new();
    for (about, name) in [(About::Chord, "chord"), (About::Key, "key")] {
        let Some(slice) = change_of(about) else { continue };
        let kept = last_change(about).filter(|&last| last != slice);
        match changes.iter_mut().find(|(s, _, _)| *s == slice) {
            Some((_, names, _)) => names.push(name),
            None => changes.push((slice, vec![name], kept)),
        }
    }
    changes.sort_by_key(|(slice, _, _)| *slice);
    let output = |(slice, about, kept): (usize, Vec<&'static str>, Option<usize>)| {
        let before = leader_at(slice - 1)?;
        revision_at(context, segment.slices.0, (slice, before), about, kept)
    };
    changes.into_iter().filter_map(output).collect()
}

#[derive(Clone, Copy)]
enum About {
    Chord,
    Key,
}

/// Describes the change of hearing at slice `changed`, from the reading `before` held just before it.
fn revision_at(
    context: &RevisionContext,
    at: usize,
    (changed, before): (usize, Reading),
    about: Vec<&'static str>,
    kept: Option<usize>,
) -> Option<RevisionOutput> {
    let analysis = context.analysis;
    let beam = analysis.layers.key.ranking(changed)?;
    let new = beam.first()?;
    let holds = |hypothesis: KeyHypothesisId| reading_at(analysis, hypothesis, at) == Some(before);
    let old = beam.iter().find(|&h| holds(h));
    let (rules, parted) = match old {
        Some(old) => rule_shares(context, (new, old)),
        None => (vec![], None),
    };
    let label_of = |hypothesis: KeyHypothesisId, slice: usize| {
        segment_covering(analysis, context.slices, hypothesis, slice)
            .map(|s| reading_output(&s.label, s.reading.function.category))
    };
    let held_before = analysis.layers.key.ranking(changed - 1)?.first()?;
    let place = |slice: usize| KeptFrom {
        slice,
        time: context.slices[slice].start,
        measure: measure_name(context, context.slices[slice].start),
    };
    let here = place(changed);
    Some(RevisionOutput {
        about,
        slice: changed,
        time: here.time,
        measure: here.measure,
        from: label_of(held_before, at)?,
        to: label_of(new, at)?,
        heard_there: label_of(new, changed)?,
        parted,
        parted_measure: parted.map(|time| measure_name(context, time)),
        rules,
        kept_from: kept.map(place),
        repeats: repeated_measure(context, changed),
    })
}

/// A slice of a measure as a repeat compares it: its place in the measure and its length, in 96ths of
/// a quarter note, and its notes, each as its pitch and whether it is struck there.
type SliceContent = (i64, i64, Vec<(i32, bool)>);

/// How many measures back a repeat is looked for.
const REPEAT_REACH: usize = 4;

/// Returns the nearest of the few measures before a slice's measure that it repeats note for note:
/// the same notes, struck and held alike, at the same places in the measure.
fn repeated_measure(context: &RevisionContext, slice: usize) -> Option<String> {
    let (slices, measures) = (context.slices, &context.score.measures);
    let content = |index: usize| -> Vec<SliceContent> {
        let start = measures[index].start;
        let ticks = |time: f64| (time * 96.0).round() as i64;
        slices
            .iter()
            .filter(|s| s.measure == index)
            .map(|s| {
                let mut notes: Vec<(i32, bool)> = s.notes.iter().map(|n| (n.midi, n.attacked)).collect();
                notes.sort_unstable();
                (ticks(s.start - start), ticks(s.duration), notes)
            })
            .collect()
    };
    let index = slices[slice].measure;
    let own = content(index);
    if own.is_empty() {
        return None;
    }
    (index.saturating_sub(REPEAT_REACH)..index)
        .rev()
        .find(|&earlier| measures[earlier].duration == measures[index].duration && content(earlier) == own)
        .map(|earlier| measures[earlier].number.clone())
}

/// The reading of slice `at` ranked first after each slice from `at` on where it changes.
fn leaders(context: &RevisionContext, at: usize) -> Vec<(usize, Reading)> {
    let analysis = context.analysis;
    let leader = |slice: usize| {
        let first = analysis.layers.key.ranking(slice)?.first()?;
        Some((slice, reading_at(analysis, first, at)?))
    };
    let mut events: Vec<(usize, Reading)> = (at..context.slices.len()).filter_map(leader).collect();
    events.dedup_by(|later, earlier| later.1 == earlier.1);
    events
}

fn measure_name(context: &RevisionContext, time: f64) -> String {
    let measures = &context.score.measures;
    measures[measure_at(measures, time)].number.clone()
}

/// Returns the rules that found something in the new or the old hearing since they parted, with what each found
/// in each, and where they parted.
pub fn rule_shares(
    context: &RevisionContext,
    (new, old): (KeyHypothesisId, KeyHypothesisId),
) -> (Vec<RevisionRule>, Option<f64>) {
    let (analysis, slices, rules) = (context.analysis, context.slices, context.rules);
    let Some(parted) = parted_at(analysis, slices, (new, old)) else { return (vec![], None) };
    let found = |hypothesis: KeyHypothesisId| -> Vec<Finding> {
        segments_of(analysis, slices, hypothesis)
            .into_iter()
            .filter(|segment| segment.start >= parted - 1e-6)
            .flat_map(|segment| {
                trace_findings(&analysis.layers, (slices, segment.slices), rules, segment.hypothesis)
            })
            .collect()
    };
    (with_findings(rules, (found(new), found(old))), Some(parted))
}

/// Gives each rule that found something in either hearing, other than those left out, with what it found in the
/// new hearing and in the old, in rule order.
pub fn with_findings(rules: &RuleSet, (in_new, in_old): (Vec<Finding>, Vec<Finding>)) -> Vec<RevisionRule> {
    let of = |findings: &[Finding], rule: &str| -> Vec<Finding> {
        findings.iter().filter(|f| f.rule == rule).cloned().collect()
    };
    let rule_ids = rules.rules.iter().map(|rule| rule.id).filter(|id| !LEFT_OUT.contains(id));
    let revision_rule =
        |rule: &'static str| RevisionRule { rule, to: of(&in_new, rule), from: of(&in_old, rule) };
    rule_ids.map(revision_rule).filter(|r| !r.to.is_empty() || !r.from.is_empty()).collect()
}
