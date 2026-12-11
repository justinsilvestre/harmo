//! Tallies, for each texture of music where one pitch class sounds, how the reading ranked first at the end fares
//! against the main analyst, how the analyst and the reading ranked first at the end label it against the label held
//! before it began, and how much of the key split's error and of the chord error falls there.
//! It is report-only: no check uses it.

use crate::differences::error_kind::ErrorKind;
use crate::differences::key::split::is_identical_chord;
use crate::differences::key::split::tally::key_error_frames;
use crate::differences::line::texture::{LineStretch, find_line_stretches};
use crate::differences::piece::context::PieceContext;
use crate::differences::piece::errors::describe;
use crate::equivalence::detail::JudgedReading;
use crate::runner::{EvalConfig, now_frames};
use harmo::pitch::Tpc;
use harmo::score::frames::FRAME;
use harmo::theory::label::Label;
use harmo::theory::label::matching::is_exact_match;
use serde::Serialize;
use std::collections::BTreeMap;

/// How many stretches with key error each texture keeps.
const STRETCH_LIMIT: usize = 12;

/// How a reading labels a frame against its own last label before the stretch began.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Labelling {
    /// The same key, root and quality as before; the inversion may differ.
    pub held: u64,
    /// Another chord, one that contains the pitch class sounding.
    pub implied: u64,
    /// Another chord, one that does not contain it.
    pub other: u64,
    /// No label before the stretch.
    pub no_previous: u64,
    /// The same key as before.
    pub key_kept: u64,
}

/// A stretch where the first-ranked reading's key is error, for inspection in the viewer.
#[derive(Clone, Debug, Serialize)]
pub struct LineExample {
    pub piece: String,
    pub measure: String,
    /// The start of the stretch's first error frame, in quarter notes.
    pub time: f64,
    pub frames: u64,
    pub expert: String,
    pub engine: String,
}

/// Frames of one texture: accuracy of the reading ranked first at the end, labelling, and error.
#[derive(Clone, Debug, Default, Serialize)]
pub struct TextureCounts {
    pub frames: u64,
    pub key: u64,
    pub chord: u64,
    pub right: u64,
    pub rewritten: u64,
    pub key_rewritten: u64,
    pub key_right_at_time: u64,
    pub right_at_time: u64,
    pub expert: Labelling,
    pub engine: Labelling,
    /// Frames that the key split counts as error.
    pub key_error: u64,
    /// Frames where the analysts agree, the key is right, the chord differs and the label is not written differently.
    pub chord_error: u64,
    /// The stretches with the most key error, most first.
    pub examples: Vec<LineExample>,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct LineTally {
    /// Frames by texture, keyed by the texture's name.
    pub textures: BTreeMap<String, TextureCounts>,
    /// Chord error frames over the whole set, as `TextureCounts::chord_error` defines them.
    pub chord_error: u64,
}

pub fn tally_lines(context: &PieceContext, kinds: &[Option<ErrorKind>], config: &EvalConfig) -> LineTally {
    let main = context.main_frames();
    let view = context.piece.expert_view(0, context.judging);
    let reading = JudgedReading::new(&context.top);
    let facts = FrameFacts {
        context,
        now: now_frames(&context.analysis, context.piece, main.len(), config),
        rewritten: (0..main.len()).map(|f| view.credit_in(&reading, f).is_some()).collect(),
        key_rewritten: (0..main.len()).map(|f| view.is_key_credited_in(&reading, f)).collect(),
        key_errors: key_error_frames(context, kinds),
    };
    let chord_error = (0..main.len()).filter(|&f| facts.is_chord_error(f)).count() as u64;
    let mut tally = LineTally { chord_error, ..LineTally::default() };
    for stretch in find_line_stretches(&context.piece.slices) {
        let counts = tally.textures.entry(stretch.texture.name().to_string()).or_default();
        facts.add_stretch(counts, &stretch);
    }
    tally
}

/// What is known about each frame of a piece, judged once for every stretch.
struct FrameFacts<'a> {
    context: &'a PieceContext<'a>,
    /// The reading held at the moment.
    now: Vec<Option<Label>>,
    rewritten: Vec<bool>,
    key_rewritten: Vec<bool>,
    key_errors: Vec<bool>,
}

impl FrameFacts<'_> {
    fn add_stretch(&self, counts: &mut TextureCounts, stretch: &LineStretch) {
        let context = self.context;
        let (main, top) = (context.main_frames(), &context.top);
        let frames = self.frames_of(stretch);
        let before = |labels: &[Option<Label>]| labels[..frames.start].iter().rev().flatten().next().copied();
        let (expert_before, engine_before) = (before(main), before(top));
        let mut errors = Vec::new();
        for frame in frames.clone() {
            let Some(expert) = main[frame] else { continue };
            let sounding = self.sounding_at(frame, stretch);
            let is = |labels: &[Option<Label>], test: fn(&Label, &Label) -> bool| {
                labels[frame].is_some_and(|l| test(&l, &expert)) as u64
            };
            counts.frames += 1;
            counts.key += is(top, |a, b| a.key == b.key);
            counts.chord += is(top, is_identical_chord);
            counts.right += is(top, is_exact_match);
            counts.rewritten += self.rewritten[frame] as u64;
            counts.key_rewritten += self.key_rewritten[frame] as u64;
            counts.key_right_at_time += is(&self.now, |a, b| a.key == b.key);
            counts.right_at_time += is(&self.now, is_exact_match);
            add_labelling(&mut counts.expert, Some(expert), expert_before, sounding);
            add_labelling(&mut counts.engine, top[frame], engine_before, sounding);
            counts.key_error += self.key_errors[frame] as u64;
            counts.chord_error += self.is_chord_error(frame) as u64;
            if self.key_errors[frame] {
                errors.push(frame);
            }
        }
        if let Some(example) = self.example(&errors) {
            counts.examples.push(example);
            keep_most(&mut counts.examples);
        }
    }

    fn is_chord_error(&self, frame: usize) -> bool {
        let context = self.context;
        let (Some(expert), Some(engine)) = (context.main_frames()[frame], context.top[frame]) else {
            return false;
        };
        let is_chord_wrong = expert.key == engine.key && !is_identical_chord(&expert, &engine);
        is_chord_wrong && !self.rewritten[frame] && !context.is_disagreement(frame)
    }

    /// Returns the frames whose slice lies in the stretch.
    fn frames_of(&self, stretch: &LineStretch) -> std::ops::Range<usize> {
        let slice_of = &self.context.frame_slices;
        let first = slice_of.partition_point(|&s| s < stretch.slices.start);
        first..slice_of.partition_point(|&s| s < stretch.slices.end)
    }

    /// Returns the pitch class sounding at the frame, or the last one sounded in the stretch over a rest.
    fn sounding_at(&self, frame: usize, stretch: &LineStretch) -> Tpc {
        let slices = &self.context.piece.slices;
        let back = stretch.slices.start..=self.context.frame_slices[frame];
        back.rev().find_map(|i| slices[i].notes.first().map(|n| n.tpc)).unwrap_or_default()
    }

    fn example(&self, errors: &[usize]) -> Option<LineExample> {
        let context = self.context;
        let first = *errors.first()?;
        let names = |labels: &[Option<Label>]| {
            let mut names: Vec<String> = Vec::new();
            for name in errors.iter().map(|&f| describe(labels[f].as_ref())) {
                if names.last() != Some(&name) && names.len() < 4 {
                    names.push(name);
                }
            }
            names.join(", ")
        };
        Some(LineExample {
            piece: context.piece.id.clone(),
            measure: context.measure_of(first),
            time: first as f64 * FRAME,
            frames: errors.len() as u64,
            expert: names(context.main_frames()),
            engine: names(&context.top),
        })
    }
}

fn add_labelling(labelling: &mut Labelling, label: Option<Label>, before: Option<Label>, sounding: Tpc) {
    let Some(before) = before else {
        labelling.no_previous += 1;
        return;
    };
    let Some(label) = label else {
        labelling.other += 1;
        return;
    };
    labelling.key_kept += (label.key == before.key) as u64;
    *if label.key == before.key && label.root == before.root && label.quality == before.quality {
        &mut labelling.held
    } else if label.chord().member_index_enharmonic(sounding).is_some() {
        &mut labelling.implied
    } else {
        &mut labelling.other
    } += 1;
}

fn keep_most(examples: &mut Vec<LineExample>) {
    examples.sort_by_key(|e| std::cmp::Reverse(e.frames));
    examples.truncate(STRETCH_LIMIT);
}

impl LineTally {
    pub fn merge(&mut self, other: &LineTally) {
        self.chord_error += other.chord_error;
        for (name, theirs) in &other.textures {
            self.textures.entry(name.clone()).or_default().merge(theirs);
        }
    }
}

impl TextureCounts {
    pub fn merge(&mut self, other: &TextureCounts) {
        for (mine, theirs) in self.figures_mut().into_iter().zip(other.figures()) {
            *mine += theirs;
        }
        self.expert.merge(&other.expert);
        self.engine.merge(&other.engine);
        self.examples.extend_from_slice(&other.examples);
        keep_most(&mut self.examples);
    }

    fn figures(&self) -> [u64; 10] {
        let c = self;
        [
            c.frames,
            c.key,
            c.chord,
            c.right,
            c.rewritten,
            c.key_rewritten,
            c.key_right_at_time,
            c.right_at_time,
            c.key_error,
            c.chord_error,
        ]
    }

    fn figures_mut(&mut self) -> [&mut u64; 10] {
        let c = self;
        [
            &mut c.frames,
            &mut c.key,
            &mut c.chord,
            &mut c.right,
            &mut c.rewritten,
            &mut c.key_rewritten,
            &mut c.key_right_at_time,
            &mut c.right_at_time,
            &mut c.key_error,
            &mut c.chord_error,
        ]
    }
}

impl Labelling {
    fn merge(&mut self, other: &Labelling) {
        self.held += other.held;
        self.implied += other.implied;
        self.other += other.other;
        self.no_previous += other.no_previous;
        self.key_kept += other.key_kept;
    }
}
