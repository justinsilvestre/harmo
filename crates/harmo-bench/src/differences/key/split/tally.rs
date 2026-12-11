//! Tallies the split of key errors for a piece: frames of each kind of key difference,
//! how many of them are labelling practice, and the longest runs of the rest.

use crate::differences::error_kind::ErrorKind;
use crate::differences::key::footing::{FootingTally, areas_without_tonic, tally_footing};
use crate::differences::key::split::{
    KeySplitKind, KeySurroundings, classify_key_difference, is_identical_chord,
};
use crate::differences::piece::context::PieceContext;
use crate::differences::piece::errors::describe;
use crate::differences::tally::{Example, keep_longest};
use crate::equivalence::detail::JudgedReading;
use harmo::score::frames::FRAME;
use harmo::theory::label::Label;
use serde::Serialize;
use std::collections::BTreeMap;

/// How far, in quarter notes, the expert's change of key may lie from a frame for the difference
/// to count as a change of key placed earlier or later.
pub const PIVOT_REACH: f64 = 8.0;

/// The frames of one kind of key difference.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SplitCounts {
    pub frames: u64,
    /// Frames whose key the equivalences count as the expert's (including the frames an equivalence credits whole).
    pub key_credited: u64,
    /// Frames not so credited where the two readings name the identical chord.
    pub same_chord: u64,
    /// The frames that are neither: the part that is error.
    pub error: u64,
    /// Error frames where the two chords share a root, differing only in quality or inversion.
    pub error_same_root: u64,
    /// Error frames by how the engine's key relates to the expert's, such as "relative, sustained".
    pub error_relations: BTreeMap<String, u64>,
    /// The longest runs of error frames, longest first.
    pub examples: Vec<Example>,
}

impl SplitCounts {
    fn merge(&mut self, other: &SplitCounts) {
        self.frames += other.frames;
        self.key_credited += other.key_credited;
        self.same_chord += other.same_chord;
        self.error += other.error;
        self.error_same_root += other.error_same_root;
        for (relation, frames) in &other.error_relations {
            *self.error_relations.entry(relation.clone()).or_default() += frames;
        }
        keep_longest(&mut self.examples, &other.examples);
    }
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct KeySplitTally {
    /// Frames by kind of key difference, keyed by the kind's name.
    pub kinds: BTreeMap<String, SplitCounts>,
    pub footing: FootingTally,
}

impl KeySplitTally {
    pub fn merge(&mut self, other: &KeySplitTally) {
        for (name, counts) in &other.kinds {
            self.kinds.entry(name.clone()).or_default().merge(counts);
        }
        self.footing.merge(&other.footing);
    }

    /// Returns the counts of the kind with the given name, empty if it has no frames.
    pub fn kind(&self, name: &str) -> SplitCounts {
        self.kinds.get(name).cloned().unwrap_or_default()
    }

    /// Sums the counts of every kind, leaving out examples and relations.
    pub fn total(&self) -> SplitCounts {
        let mut total = SplitCounts::default();
        for c in self.kinds.values() {
            total.frames += c.frames;
            total.key_credited += c.key_credited;
            total.same_chord += c.same_chord;
            total.error += c.error;
            total.error_same_root += c.error_same_root;
        }
        total
    }
}

/// A key-wrong frame as the split sees it.
struct SplitFrame {
    kind: KeySplitKind,
    is_key_credited: bool,
    is_same_chord: bool,
    is_same_root: bool,
    relation: String,
}

pub fn tally_key_split(context: &PieceContext, kinds: &[Option<ErrorKind>]) -> KeySplitTally {
    let frames = split_frames(context, kinds);
    let mut tally =
        KeySplitTally { footing: tally_footing(context.main_frames(), &context.top), ..Default::default() };
    for item in frames.iter().flatten() {
        let counts = tally.kinds.entry(item.kind.name().to_string()).or_default();
        counts.frames += 1;
        counts.key_credited += item.is_key_credited as u64;
        counts.same_chord += (!item.is_key_credited && item.is_same_chord) as u64;
        if is_error(item) {
            counts.error += 1;
            counts.error_same_root += item.is_same_root as u64;
            *counts.error_relations.entry(item.relation.clone()).or_default() += 1;
        }
    }
    add_examples(&mut tally, context, &frames);
    tally
}

/// Marks the frames that the key split counts as error: key-wrong frames that are neither
/// credited in its key by an equivalence nor labelled with the identical chord.
pub fn key_error_frames(context: &PieceContext, kinds: &[Option<ErrorKind>]) -> Vec<bool> {
    split_frames(context, kinds).iter().map(|item| item.as_ref().is_some_and(is_error)).collect()
}

fn split_frames(context: &PieceContext, kinds: &[Option<ErrorKind>]) -> Vec<Option<SplitFrame>> {
    let main = context.main_frames();
    let without_tonic = areas_without_tonic(&context.top);
    let view = context.piece.expert_view(0, context.judging);
    let reading = JudgedReading::new(&context.top);
    let split_frame = |frame: usize| -> Option<SplitFrame> {
        let error_kind = kinds[frame]?;
        let ErrorKind::Key { .. } = error_kind else {
            return None;
        };
        let (expert, engine) = (main[frame]?, context.top[frame]?);
        let around = KeySurroundings {
            is_engine_key_near: is_key_near(main, frame, engine),
            is_area_without_tonic: without_tonic[frame],
        };
        Some(SplitFrame {
            kind: classify_key_difference(&expert, &engine, around),
            is_key_credited: view.is_key_credited_in(&reading, frame),
            is_same_chord: is_identical_chord(&expert, &engine),
            is_same_root: expert.root == engine.root,
            relation: error_kind.name().trim_start_matches("key: ").to_string(),
        })
    };
    (0..main.len()).map(split_frame).collect()
}

fn is_error(item: &SplitFrame) -> bool {
    !item.is_key_credited && !item.is_same_chord
}

/// Reports whether the expert has the engine's key at some frame within the pivot reach.
fn is_key_near(main: &[Option<Label>], frame: usize, engine: Label) -> bool {
    let reach = (PIVOT_REACH / FRAME).round() as usize;
    let near = frame.saturating_sub(reach)..(frame + reach + 1).min(main.len());
    main[near].iter().flatten().any(|label| label.key == engine.key)
}

/// Keeps the longest runs of error frames of each kind with the same two labels.
fn add_examples(tally: &mut KeySplitTally, context: &PieceContext, frames: &[Option<SplitFrame>]) {
    let main = context.main_frames();
    let run_key = |frame: usize| {
        let item = frames[frame].as_ref().filter(|item| is_error(item))?;
        Some((item.kind, main[frame]?, context.top[frame]?))
    };
    let mut start = 0;
    while start < frames.len() {
        let Some(key) = run_key(start) else {
            start += 1;
            continue;
        };
        let end = (start..frames.len()).find(|&f| run_key(f) != Some(key)).unwrap_or(frames.len());
        let example = Example {
            piece: context.piece.id.clone(),
            measure: context.measure_of(start),
            frames: (end - start) as u64,
            expert: describe(Some(&key.1)),
            engine: describe(Some(&key.2)),
        };
        keep_longest(&mut tally.kinds.entry(key.0.name().to_string()).or_default().examples, &[example]);
        start = end;
    }
}
