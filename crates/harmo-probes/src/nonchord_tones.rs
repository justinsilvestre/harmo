//! A probe of how often the notes contradict the experts' chords: at each frame that the main expert labels,
//! whether a note outside an expert's chord is left unexplained as decoration, and why.
//! At a segment's first slice every sounding note is judged, and later only the notes struck.
//!
//! Two tests are measured. The trial's (`chord_fit::contradiction`) is the strictest test of the fit trial
//! of f51986b. The test by kind takes a note outside the chord to contradict it unless it is a nonchord tone
//! of a kind the sources name (`chord_nonchord_tone`).

use harmo::engine::chord::hooks::ChordSliceContext;
use harmo::rules::chord::contradiction::points_to_new_chord;
use harmo::rules::chord::contradiction::{
    SUPPORT_MEMBERS, contradiction as figure_contradiction, is_unstated, is_unsupported,
    leaves_unanswered_anticipation, states_no_chord,
};
use harmo::rules::chord::fit::contradiction;
use harmo::rules::chord::nonchord_tone::{Motion, NoteLine, pedal_onset};
use harmo::score::frames::{FRAME, frame_slices};
use harmo::theory::label::Label;
use harmo_bench::runner::BenchPiece;
use rayon::prelude::*;
use std::collections::{BTreeMap, HashSet};

/// How often one test contradicts the experts' chords.
#[derive(Default)]
pub struct Verdicts {
    /// Frames whose main expert's chord a note contradicts, and those where every expert's is.
    pub contradicted: u64,
    pub all_contradicted: u64,
    /// Contradicted frames by how the first contradicting note is judged.
    pub reasons: BTreeMap<String, u64>,
    /// Contradicted frames by whether the first contradicting note is the bass or the melody.
    pub roles: BTreeMap<String, u64>,
    /// Contradicted frames whose first contradicting note fits a figure that no chord rule can name.
    pub named: BTreeMap<String, u64>,
}

/// The tallies of one or more pieces.
#[derive(Default)]
pub struct Tallies {
    pub frames: u64,
    pub trial: Verdicts,
    pub by_kind: Verdicts,
    /// The test by kind judged as the segment goes on (`chord::contradiction`).
    pub by_figure: Verdicts,
    /// Judged notes outside the main expert's chord, counted once per frame, by the kind that explains them.
    pub kinds: BTreeMap<String, u64>,
    /// The places where the test by kind contradicts the main expert's chord, one per note and label.
    pub places: Vec<Place>,
    /// Frames whose main expert's chord would not enter where its label begins, by why
    /// (`chord::contradiction::points_to_new_chord`, and the test by figure at the label's first frame).
    pub not_entering: BTreeMap<String, u64>,
    /// The places where the test by figure contradicts the main expert's chord, one per note and label.
    pub figure_places: Vec<Place>,
    /// The listener state's chord conditions on the main expert's chords (`listener`).
    pub listener: listener::ListenerTallies,
}

/// A note that contradicts the main expert's chord by the test by kind.
#[derive(Clone, Copy)]
pub struct Place {
    pub piece: usize,
    pub frame: usize,
    pub slice: usize,
    pub note: usize,
    pub label: Label,
    /// For the test by figure, the reason that judges the whole slice rather than a note, if any.
    pub whole: Option<&'static str>,
}

pub fn probe(pieces: &[BenchPiece]) -> Tallies {
    let parts: Vec<Tallies> =
        pieces.par_iter().enumerate().map(|(i, piece)| piece_tallies(i, piece)).collect();
    let mut sum = Tallies::default();
    for part in parts {
        sum.frames += part.frames;
        add(&mut sum.trial, part.trial);
        add(&mut sum.by_kind, part.by_kind);
        add(&mut sum.by_figure, part.by_figure);
        merge(&mut sum.not_entering, part.not_entering);
        sum.figure_places.extend(part.figure_places);
        merge(&mut sum.kinds, part.kinds);
        sum.places.extend(part.places);
        sum.listener.add(part.listener);
    }
    sum
}

fn add(sum: &mut Verdicts, part: Verdicts) {
    sum.contradicted += part.contradicted;
    sum.all_contradicted += part.all_contradicted;
    merge(&mut sum.reasons, part.reasons);
    merge(&mut sum.roles, part.roles);
    merge(&mut sum.named, part.named);
}

fn merge(sum: &mut BTreeMap<String, u64>, part: BTreeMap<String, u64>) {
    for (name, n) in part {
        *sum.entry(name).or_default() += n;
    }
}

/// One expert's labels, with where each frame's label began and the label that follows it.
struct Analysis<'a> {
    labels: &'a [Option<Label>],
    run_starts: Vec<usize>,
    next_labels: Vec<Option<Label>>,
}

impl<'a> Analysis<'a> {
    fn new(labels: &'a [Option<Label>]) -> Analysis<'a> {
        let mut run_starts = vec![0; labels.len()];
        for frame in 1..labels.len() {
            let goes_on = labels[frame].is_some() && labels[frame - 1] == labels[frame];
            run_starts[frame] = if goes_on { run_starts[frame - 1] } else { frame };
        }
        let mut next_labels = vec![None; labels.len()];
        for frame in (0..labels.len().saturating_sub(1)).rev() {
            let differs = labels[frame + 1] != labels[frame];
            next_labels[frame] = if differs { labels[frame + 1] } else { next_labels[frame + 1] };
        }
        Analysis { labels, run_starts, next_labels }
    }

    /// Returns the label in force at a time, if any.
    fn label_at(&self, time: f64) -> Option<Label> {
        self.labels.get((time / FRAME + 1e-6).floor() as usize).copied().flatten()
    }
}

/// A note that the test by kind finds contradicting a label.
struct Contradiction {
    note: usize,
    reason: String,
    role: &'static str,
    named: Option<&'static str>,
}

/// What one analysis's label at one frame meets: the trial's reason and the test by kind's contradiction,
/// if any, and the kinds that explain the notes outside the chord.
struct FrameVerdict {
    trial: Option<(&'static str, bool)>,
    by_kind: Option<Contradiction>,
    by_figure: Option<Contradiction>,
    kinds: Vec<&'static str>,
}

/// Judges the notes at `frame` against the label of `analysis` there; `None` where it labels no chord.
fn judged(
    piece: &BenchPiece,
    lines: &[Vec<NoteLine>],
    analysis: &Analysis,
    at: &[usize],
    frame: usize,
) -> Option<FrameVerdict> {
    let label = analysis.labels.get(frame).copied().flatten()?;
    let (slice, opening) = (at[frame], at[analysis.run_starts[frame]]);
    let context = ChordSliceContext::at(&piece.slices, slice, label.chord(), slice == opening);
    let notes = context.slice.notes.iter().enumerate();
    let judged_notes: Vec<_> = notes.filter(|(_, note)| slice == opening || note.attacked).collect();
    let trial =
        judged_notes.iter().find_map(|(_, note)| contradiction(&context, note).map(|r| (r, note.melody)));
    let whole = if states_no_chord(&piece.slices, slice) {
        None
    } else if is_unsupported(&context, SUPPORT_MEMBERS) {
        Some("unsupported")
    } else if is_unstated(&context, opening) {
        Some("unstated")
    } else if context.slice.notes.iter().any(|note| leaves_unanswered_anticipation(&context, opening, note)) {
        Some("anticipates no chord")
    } else {
        None
    };
    let unsupported = whole.map(|reason| Contradiction {
        note: 0,
        reason: reason.to_string(),
        role: "whole slice",
        named: None,
    });
    let mut verdict = FrameVerdict { trial, by_kind: None, by_figure: unsupported, kinds: Vec::new() };
    let chord = label.chord();
    for &(index, note) in &judged_notes {
        if chord.member_index_enharmonic(note.tpc).is_some() {
            continue;
        }
        let line = &lines[slice][index];
        let held_into_chord = slice == opening && !note.attacked;
        let began = analysis.label_at(piece.slices[pedal_onset(&piece.slices, slice, note)].start);
        let began_as_chord_tone =
            began.is_some_and(|b| b.chord().member_index_enharmonic(note.tpc).is_some());
        let kind = line.kind(held_into_chord, began_as_chord_tone);
        let is_judged = verdict.by_figure.is_none() && !states_no_chord(&piece.slices, slice);
        if let Some(found) = is_judged.then(|| figure_contradiction(&context, opening, line, kind)).flatten()
        {
            verdict.by_figure = Some(Contradiction {
                note: index,
                reason: format!("{}: {}", found.name(), motion_text(line, held_into_chord)),
                role: role(index, note.melody),
                named: None,
            });
        }
        match kind {
            Some(kind) => verdict.kinds.push(kind_name(kind)),
            None if verdict.by_kind.is_none() => {
                let next = analysis.next_labels.get(frame).copied().flatten();
                let in_next = next.is_some_and(|n| n.chord().member_index_enharmonic(note.tpc).is_some());
                verdict.by_kind = Some(Contradiction {
                    note: index,
                    reason: motion_text(line, held_into_chord),
                    role: role(index, note.melody),
                    named: named_figure(line, held_into_chord, in_next),
                });
            }
            None => {}
        }
    }
    Some(verdict)
}

fn kind_name(kind: harmo::rules::chord::nonchord_tone::NonchordKind) -> &'static str {
    use harmo::rules::chord::nonchord_tone::NonchordKind as K;
    match kind {
        K::PassingTone => "passing tone",
        K::NeighboringTone => "neighboring tone",
        K::Suspension => "suspension",
        K::EmbellishedSuspension => "embellished suspension",
        K::Retardation => "retardation",
        K::Appoggiatura => "appoggiatura",
        K::EscapeTone => "escape tone",
        K::IncompleteNeighbor => "incomplete neighbor (step in, leap on)",
        K::NeighborGroup => "neighbor group",
        K::Anticipation => "anticipation",
        K::PedalPoint => "pedal point",
    }
}

/// Names a motion as the breakdown counts it.
pub fn motion_name(motion: Motion) -> &'static str {
    match motion {
        Motion::Same => "same tone",
        Motion::Step(_) => "step",
        Motion::Leap(_) => "leap",
        Motion::Silence => "silence",
        Motion::Beyond => "beyond the look-ahead",
    }
}

/// Writes how a note is approached and left, a note held into the chord being approached by itself.
pub fn motion_text(line: &NoteLine, held_into_chord: bool) -> String {
    let approach = if held_into_chord { "held" } else { motion_name(line.approach()) };
    format!("{approach} in, {} out", motion_name(line.departure()))
}

fn role(index: usize, melody: bool) -> &'static str {
    match (index == 0, melody) {
        (true, true) => "bass and melody",
        (true, false) => "bass",
        (false, true) => "melody",
        (false, false) => "inner voice",
    }
}

/// Names the figures the sources describe but that a chord rule cannot tell: a note entering after silence in
/// its line, and the free anticipation, approached and left by leap and belonging to the next chord
/// (Kostka, Payne and Almén 2023, p. 209).
fn named_figure(line: &NoteLine, held_into_chord: bool, in_next_chord: bool) -> Option<&'static str> {
    let leaps = matches!((line.approach(), line.departure()), (Motion::Leap(_), Motion::Leap(_)));
    match () {
        _ if !held_into_chord && line.approach() == Motion::Silence => Some("after silence"),
        _ if !held_into_chord && leaps && in_next_chord => {
            Some("free anticipation (in the next label's chord)")
        }
        _ => None,
    }
}

fn piece_tallies(piece_index: usize, piece: &BenchPiece) -> Tallies {
    let slices = &piece.slices;
    let lines: Vec<Vec<NoteLine>> = (0..slices.len())
        .map(|i| slices[i].notes.iter().map(|note| NoteLine::of(slices, i, note)).collect())
        .collect();
    let analyses: Vec<Analysis> = piece.analyses.iter().map(|(_, labels)| Analysis::new(labels)).collect();
    let count = analyses[0].labels.len();
    let at = frame_slices(slices, count);
    let mut tallies = Tallies::default();
    let mut seen = HashSet::new();
    let mut figure_seen = HashSet::new();
    let mut entry: Option<&'static str> = None;
    tallies.listener = listener::walk(piece_index, piece, &analyses[0], &at);
    for frame in 0..count {
        let Some(label) = analyses[0].labels[frame] else { continue };
        tallies.frames += 1;
        let verdicts: Vec<FrameVerdict> =
            analyses.iter().filter_map(|analysis| judged(piece, &lines, analysis, &at, frame)).collect();
        let main = &verdicts[0];
        let start = analyses[0].run_starts[frame];
        if frame == start {
            entry = entry_failure(piece, &analyses[0], &at, start, main);
        }
        if let Some(why) = entry {
            count_one(&mut tallies.not_entering, why.to_string());
        }
        if let Some((reason, melody)) = main.trial {
            let name = format!("{reason}{}", if melody { " (melody)" } else { "" });
            count_one(&mut tallies.trial.reasons, name);
            tallies.trial.contradicted += 1;
        }
        tallies.trial.all_contradicted += u64::from(verdicts.iter().all(|v| v.trial.is_some()));
        tallies.by_kind.all_contradicted += u64::from(verdicts.iter().all(|v| v.by_kind.is_some()));
        tallies.by_figure.all_contradicted += u64::from(verdicts.iter().all(|v| v.by_figure.is_some()));
        if let Some(found) = &main.by_figure {
            tallies.by_figure.contradicted += 1;
            count_one(&mut tallies.by_figure.reasons, found.reason.clone());
            count_one(&mut tallies.by_figure.roles, found.role.to_string());
            if figure_seen.insert((at[frame], found.note, analyses[0].run_starts[frame])) {
                let whole = match found.role {
                    "whole slice" => ["unstated", "unsupported", "anticipates no chord"]
                        .into_iter()
                        .find(|reason| found.reason == *reason),
                    _ => None,
                };
                tallies.figure_places.push(Place {
                    piece: piece_index,
                    frame,
                    slice: at[frame],
                    note: found.note,
                    label,
                    whole,
                });
            }
        }
        for kind in &main.kinds {
            count_one(&mut tallies.kinds, kind.to_string());
        }
        let Some(found) = &main.by_kind else { continue };
        tallies.by_kind.contradicted += 1;
        count_one(&mut tallies.by_kind.reasons, found.reason.clone());
        count_one(&mut tallies.by_kind.roles, found.role.to_string());
        if let Some(name) = found.named {
            count_one(&mut tallies.by_kind.named, name.to_string());
        }
        let slice = at[frame];
        if seen.insert((slice, found.note, analyses[0].run_starts[frame])) {
            tallies.places.push(Place {
                piece: piece_index,
                frame,
                slice,
                note: found.note,
                label,
                whole: None,
            });
        }
    }
    tallies
}

/// Returns why the main expert's chord would not enter at the label beginning at frame `start`, if it would not:
/// the label begins while no note is struck, the notes struck there all belong to the chord of the label
/// before and the bass stays, or the test by figure rules the chord out at once.
fn entry_failure(
    piece: &BenchPiece,
    analysis: &Analysis,
    at: &[usize],
    start: usize,
    verdict: &FrameVerdict,
) -> Option<&'static str> {
    let slice = at[start];
    let previous = start.checked_sub(1).and_then(|f| analysis.labels[f]);
    let label = analysis.labels[start]?;
    let begins_between = (piece.slices[slice].start - start as f64 * FRAME).abs() > 1e-3;
    if let Some(previous) = previous.filter(|p| p.chord() != label.chord()) {
        if begins_between {
            return Some("label begins between onsets");
        }
        if !points_to_new_chord(&piece.slices, slice, previous.chord()) {
            if std::env::var_os("HARMO_ENTRY_PLACES").is_some() {
                let place =
                    harmo_bench::compare_runs::position::place_at(&piece.measures, start as f64 * FRAME);
                eprintln!(
                    "ENTRY\t{}\t{}\t{:?} -> {:?}",
                    piece.id,
                    place.unwrap_or_default(),
                    previous.chord(),
                    label.chord()
                );
            }
            return Some("nothing struck points away from the chord before");
        }
    }
    verdict.by_figure.as_ref().map(|found| match found.role {
        "whole slice" => match found.reason.as_str() {
            "unstated" => "ruled out at once: unstated",
            "unsupported" => "ruled out at once: unsupported",
            _ => "ruled out at once: unanswered anticipation",
        },
        _ => "ruled out at once: a note",
    })
}

fn count_one(counts: &mut BTreeMap<String, u64>, name: String) {
    *counts.entry(name).or_default() += 1;
}

/// Prints the tallies.
pub fn print(tallies: &Tallies) {
    let share = |n: u64| 100.0 * n as f64 / tallies.frames.max(1) as f64;
    println!("labelled frames: {}", tallies.frames);
    let tests = [
        ("trial's test", &tallies.trial),
        ("test by kind", &tallies.by_kind),
        ("test by figure", &tallies.by_figure),
    ];
    for (name, verdicts) in tests {
        println!(
            "{name}: main expert's chord contradicted {:.2}%; every expert's {:.2}%",
            share(verdicts.contradicted),
            share(verdicts.all_contradicted)
        );
        for (title, counts) in
            [("by motion", &verdicts.reasons), ("by voice", &verdicts.roles), ("named", &verdicts.named)]
        {
            if counts.is_empty() {
                continue;
            }
            println!("  {title}:");
            let mut sorted: Vec<_> = counts.iter().collect();
            sorted.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
            for (reason, n) in sorted {
                println!("    {reason}: {:.2}%", share(*n));
            }
        }
    }
    let entering: u64 = tallies.not_entering.values().sum();
    println!("main expert's chord would not enter where its label begins: {:.2}%", share(entering));
    for (why, n) in &tallies.not_entering {
        println!("    {why}: {:.2}%", share(*n));
    }
    let ruled: u64 = tallies.listener.ruled.values().sum();
    println!("listener's chord conditions: main expert's chord ruled out {:.2}%", share(ruled));
    for (why, n) in &tallies.listener.ruled {
        println!("    {why}: {:.2}%", share(*n));
    }
    let refused: u64 = tallies.listener.refused.values().sum();
    println!("  may not enter where its label begins: {:.2}%", share(refused));
    for (why, n) in &tallies.listener.refused {
        println!("    {why}: {:.2}%", share(*n));
    }
    println!("notes outside the main expert's chord explained, per frame, by kind:");
    for (kind, n) in &tallies.kinds {
        println!("  {kind}: {:.2}%", share(*n));
    }
}

pub mod listener;
pub mod sample;
