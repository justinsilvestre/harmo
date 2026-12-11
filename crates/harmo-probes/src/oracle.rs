//! An upper-bound probe, not a rule of the analysis: it rewards hypotheses that read what the main analyst
//! reads at chosen slices, to measure how many frames such evidence could revise
//! if a rule scored it when it is heard. It reads the ground truth, so it is only switched on by
//! `bench --oracle MODE` and is never part of the rule catalog.

pub mod boundary;
pub mod role;

use harmo::engine::key::contexts::{KeyCloseContext, KeySliceContext};
use harmo::engine::key::hooks::KeyHook;
use harmo::engine::model::Reading;
use harmo::engine::rule::{Hook, Rule, Topic};
use harmo::pitch::Tpc;
use harmo::score::frames::FRAME;
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;
use harmo_bench::runner::BenchPiece;
use role::{chord_role, label_role};
use std::cell::RefCell;
use std::sync::OnceLock;

pub const RULES: &[Rule] = &[Rule {
    id: "probe.oracle_cadence",
    location: concat!(file!(), ":", line!()),
    topic: Topic::Key,
    summary: "Probe only: rewards reading what the main analyst reads \
              at the slices the oracle's mode selects.",
    citations: &[],
    principles: &[],
    explainers: &[],
    default_weight: 1.0,
    params: &[],
    hooks: &[Hook::Key(KeyHook::Slice(oracle)), Hook::Key(KeyHook::Close(inversion_correction))],
}];

/// What the oracle rewards, and where:
/// - `cadence`: the analyst's key at labeled cadences and phrase endings; `typed`: at typed cadences only.
/// - `position`: any reading whose own chord at a labeled cadence is its tonic, or its dominant
///   at a half cadence or phrase ending (where the cadences are, not their key).
/// - `role`: at every slice, a chord whose role (tonic, pre-dominant, dominant) is the analyst's.
/// - `cadence-full`: the analyst's whole reading, from four quarter notes before each labeled cadence
///   or phrase ending to one quarter note after it.
/// - `full`: the analyst's whole reading at every slice. With a large weight the hypothesis ranked first at the end
///   is then the best path the rules can write that reads as the analyst does wherever they can.
/// - `sixfour`: the analyst's whole reading where the analyst labels a cadential six-four,
///   as a tonic six-four followed by V or as V over a six-four.
/// - `sixfour-numeral`: at the same slices, the analyst's Roman numeral,
///   read in whatever key the hypothesis reads.
///
/// The `boundary` modes belong to a probe of their own, in the chord layer.
pub static MODE: OnceLock<String> = OnceLock::new();

/// Sets the oracle's mode and returns the probe's rules for it.
pub fn rules_for(mode: &str) -> &'static [Rule] {
    let _ = MODE.set(mode.to_string());
    if boundary::is_boundary_mode(mode) { boundary::RULES } else { RULES }
}

/// How far before and after a labeled cadence `cadence-full` rewards, in quarter notes.
const CADENCE_WINDOW: (f64, f64) = (4.0, 1.0);

/// What the oracle knows of the analyst's reading at a slice it rewards.
#[derive(Clone, Copy)]
pub(super) struct Mark {
    truth: Label,
    /// A half cadence, or a phrase ending without a type.
    may_be_half: bool,
}

thread_local! {
    /// The address and length of the slices of the piece being analyzed on this thread, and their marks.
    static MARKS: RefCell<(usize, usize, Vec<Option<Mark>>)> = const { RefCell::new((0, 0, Vec::new())) };
}

pub(super) fn mode() -> &'static str {
    MODE.get().map_or("", String::as_str)
}

fn rewards_whole_reading() -> bool {
    matches!(mode(), "cadence-full" | "full" | "sixfour")
}

/// Prepares the oracle for a piece about to be analyzed on this thread, if the oracle is on.
pub fn install(piece: &BenchPiece) {
    if MODE.get().is_none() {
        return;
    }
    if boundary::is_boundary_mode(mode()) {
        return boundary::install(piece);
    }
    let marks = match mode() {
        "role" | "full" => every_slice(piece),
        "sixfour" | "sixfour-numeral" => cadential_six_fours(piece),
        _ => at_cadences(piece),
    };
    let slices = &piece.slices;
    MARKS.with(|m| *m.borrow_mut() = (slices.as_ptr() as usize, slices.len(), marks));
}

fn truth_at(piece: &BenchPiece, time: f64) -> Option<Label> {
    let frame = ((time + 1e-6) / FRAME) as usize;
    piece.analyses[0].1.get(frame).copied().flatten()
}

fn every_slice(piece: &BenchPiece) -> Vec<Option<Mark>> {
    let mark = |s: &Slice| truth_at(piece, s.start).map(|truth| Mark { truth, may_be_half: false });
    piece.slices.iter().map(mark).collect()
}

fn at_cadences(piece: &BenchPiece) -> Vec<Option<Mark>> {
    let mut marks = vec![None; piece.slices.len()];
    let Some(labels) = &piece.cadence_labels else { return marks };
    for label in labels.labels.iter().filter(|l| mode() != "typed" || l.kind.is_some()) {
        let may_be_half = label.kind.is_none_or(|k| k == harmo::readers::cadence::CadenceKind::Half);
        if mode() == "cadence-full" {
            let (before, after) = (label.time - CADENCE_WINDOW.0, label.time + CADENCE_WINDOW.1);
            for (at, slice) in piece.slices.iter().enumerate() {
                if slice.start + 1e-6 >= before && slice.start + 1e-6 < after {
                    marks[at] = truth_at(piece, slice.start).map(|truth| Mark { truth, may_be_half });
                }
            }
            continue;
        }
        let Some(truth) = truth_at(piece, label.time) else { continue };
        let at = piece.slices.partition_point(|s| s.start <= label.time + 1e-6).saturating_sub(1);
        marks[at] = Some(Mark { truth, may_be_half });
    }
    marks
}

/// Marks the slices where the analyst labels a cadential six-four: a tonic six-four whose next label
/// is the dominant in the same key, or a dominant over a slice that sounds only a six-four on its bass.
fn cadential_six_fours(piece: &BenchPiece) -> Vec<Option<Mark>> {
    let labels = &piece.analyses[0].1;
    let is_dominant = |label: &Label, of: &Label| {
        label.key == of.key && label.secondary.is_none() && label.root == label.key.tonic + 1
    };
    let next_label = |frame: usize, current: &Label| {
        labels[frame..].iter().find(|l| l.as_ref() != Some(current)).copied().flatten()
    };
    let mark = |slice: &Slice| {
        let frame = ((slice.start + 1e-6) / FRAME) as usize;
        let truth = labels.get(frame).copied().flatten()?;
        let is_tonic_six_four = truth.secondary.is_none()
            && truth.root == truth.key.tonic
            && truth.inversion == 2
            && !truth.quality.is_seventh();
        let is_cadential = if is_tonic_six_four {
            next_label(frame, &truth).is_some_and(|next| is_dominant(&next, &truth))
        } else {
            is_dominant(&truth, &truth) && six_four_bass(slice) == Some(truth.key.tonic + 1)
        };
        is_cadential.then_some(Mark { truth, may_be_half: false })
    };
    piece.slices.iter().map(mark).collect()
}

/// A perfect fourth above a pitch, on the line of fifths.
const FOURTH: Tpc = -1;
/// A major and a minor sixth above a pitch, on the line of fifths.
const SIXTHS: [Tpc; 2] = [3, -4];

/// Returns the slice's bass if the slice sounds only that bass, a perfect fourth above it,
/// and perhaps a sixth above it.
fn six_four_bass(slice: &Slice) -> Option<Tpc> {
    let bass = slice.bass()?.tpc;
    let fits = |tpc: Tpc| tpc == bass || tpc == bass + FOURTH || SIXTHS.iter().any(|&s| tpc == bass + s);
    let has_fourth = slice.notes.iter().any(|note| note.tpc == bass + FOURTH);
    (has_fourth && slice.notes.iter().all(|note| fits(note.tpc))).then_some(bass)
}

/// Returns the mark of slice `index` of `slices`, a span of the piece installed on this thread.
pub(super) fn mark_at(slices: &[Slice], index: usize) -> Option<Mark> {
    MARKS.with(|m| {
        let (base, len, marks) = &*m.borrow();
        let offset = (slices.as_ptr() as usize).checked_sub(*base)? / size_of::<Slice>();
        (offset + index < *len).then(|| marks.get(offset + index).copied().flatten())?
    })
}

fn oracle(context: &KeySliceContext, _: &[f64]) -> f32 {
    let Some(mark) = mark_at(context.slices, context.index) else { return 0.0 };
    let reading = context.reading;
    let (chord, function) = (reading.chord, reading.function);
    let is_right = match mode() {
        "position" => {
            let is_tonic = function.tonicized.is_none() && chord.root == function.key.tonic;
            let is_dominant = function.tonicized.is_none() && chord.root == function.key.tonic + 1;
            is_tonic || (mark.may_be_half && is_dominant)
        }
        "role" => {
            let reference = function.tonicized.unwrap_or(function.key);
            let fifth_in_bass = context.slice.bass().is_some_and(|b| b.tpc == reference.tonic + 1);
            chord_role(function.key, function.tonicized, chord, fifth_in_bass) == label_role(&mark.truth)
        }
        "cadence-full" | "full" | "sixfour" => matches_but_inversion(reading, &mark.truth),
        "sixfour-numeral" => {
            let label = Label::new(function.key, function.tonicized, chord, chord.root);
            (label.degree, label.secondary, label.quality)
                == (mark.truth.degree, mark.truth.secondary, mark.truth.quality)
        }
        _ => function.key == mark.truth.key,
    };
    if is_right { 1.0 } else { 0.0 }
}

/// Reports whether a reading names the analyst's key and Roman numeral, whatever its inversion,
/// which a slice cannot tell: the segment's bass decides it.
fn matches_but_inversion(reading: &Reading, truth: &Label) -> bool {
    let label = Label::new(reading.function.key, reading.function.tonicized, reading.chord, truth.bass());
    Label { inversion: truth.inversion, ..label } == *truth
}

/// Takes back, once a segment's bass is known, the reward of each marked slice of the segment
/// whose inversion is not the analyst's, so that the modes that reward the whole reading reward full readings.
/// The `full` mode leaves it out: a charge that waits for a segment to close, at the oracle's weight,
/// lets a hypothesis that never closes its segment outrun every other by hundreds and keep one chord to the end.
fn inversion_correction(context: &KeyCloseContext, _: &[f64]) -> f32 {
    if !rewards_whole_reading() || mode() == "full" {
        return 0.0;
    }
    let label = context.segment.label();
    let reading = context.segment.reading();
    let is_wrong_inversion =
        |mark: Mark| matches_but_inversion(&reading, &mark.truth) && label.inversion != mark.truth.inversion;
    let marks = (0..context.slices.len()).filter_map(|i| mark_at(context.slices, i));
    -(marks.filter(|&m| is_wrong_inversion(m)).count() as f32)
}
