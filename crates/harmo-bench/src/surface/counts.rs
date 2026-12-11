//! Counts the first-ranked reading's accuracy, and the agreement of a piece's two analysts,
//! separately in each class of the surface split.

use crate::surface::fit::{HardShape, SurfaceClass};
use harmo::theory::label::Label;
use harmo::theory::label::matching::feature_matches;
use serde::{Deserialize, Serialize};

/// The indices of the root, full and chord features in `metrics::FEATURES`.
const ROOT: usize = 4;
const FULL: usize = 5;
const CHORD: usize = 6;

/// Counts of the frames of one class.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClassCounts {
    pub frames: u64,
    /// Frames where the reading ranked first at the end has the main analyst's root, chord and full numeral.
    pub root: u64,
    pub chord: u64,
    pub full: u64,
    /// Frames that a second analysis also labels.
    pub paired: u64,
    /// Those frames where the two analysts agree on the root and on the chord.
    pub agree_root: u64,
    pub agree_chord: u64,
    /// Frames where the analysts agree on the root, or the chord, and the reading ranked first at the end has it too.
    pub consensus_root: u64,
    pub consensus_chord: u64,
}

/// Counts for each class of the surface split, with the hard class broken into its shapes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SurfaceCounts {
    pub clear: ClassCounts,
    pub thin: ClassCounts,
    pub foreign: ClassCounts,
    pub third: ClassCounts,
    pub other: ClassCounts,
    pub silent: ClassCounts,
}

impl ClassCounts {
    /// Adds a frame, given the reading ranked first at the end, the main analyst's label and a second analyst's, if any.
    pub fn add_frame(&mut self, top: Option<&Label>, main: &Label, second: Option<&Label>) {
        let none = [false; 7];
        let top_matches = top.map_or(none, |t| feature_matches(t, main));
        self.frames += 1;
        self.root += top_matches[ROOT] as u64;
        self.chord += top_matches[CHORD] as u64;
        self.full += top_matches[FULL] as u64;
        let Some(second) = second else {
            return;
        };
        let agree = feature_matches(main, second);
        self.paired += 1;
        self.agree_root += agree[ROOT] as u64;
        self.agree_chord += agree[CHORD] as u64;
        self.consensus_root += (agree[ROOT] && top_matches[ROOT]) as u64;
        self.consensus_chord += (agree[CHORD] && top_matches[CHORD]) as u64;
    }

    pub fn merge(&mut self, other: &ClassCounts) {
        let pairs = [
            (&mut self.frames, other.frames),
            (&mut self.root, other.root),
            (&mut self.chord, other.chord),
            (&mut self.full, other.full),
            (&mut self.paired, other.paired),
            (&mut self.agree_root, other.agree_root),
            (&mut self.agree_chord, other.agree_chord),
            (&mut self.consensus_root, other.consensus_root),
            (&mut self.consensus_chord, other.consensus_chord),
        ];
        for (mine, theirs) in pairs {
            *mine += theirs;
        }
    }
}

impl SurfaceCounts {
    /// Returns the counts of a class.
    pub fn class(&self, class: SurfaceClass) -> &ClassCounts {
        match class {
            SurfaceClass::Silent => &self.silent,
            SurfaceClass::Clear => &self.clear,
            SurfaceClass::Hard(HardShape::Thin) => &self.thin,
            SurfaceClass::Hard(HardShape::Foreign) => &self.foreign,
            SurfaceClass::Hard(HardShape::Third) => &self.third,
            SurfaceClass::Hard(HardShape::Other) => &self.other,
        }
    }

    fn class_mut(&mut self, class: SurfaceClass) -> &mut ClassCounts {
        match class {
            SurfaceClass::Silent => &mut self.silent,
            SurfaceClass::Clear => &mut self.clear,
            SurfaceClass::Hard(HardShape::Thin) => &mut self.thin,
            SurfaceClass::Hard(HardShape::Foreign) => &mut self.foreign,
            SurfaceClass::Hard(HardShape::Third) => &mut self.third,
            SurfaceClass::Hard(HardShape::Other) => &mut self.other,
        }
    }

    /// Returns the counts of the hard class: its four shapes together.
    pub fn hard(&self) -> ClassCounts {
        let mut hard = ClassCounts::default();
        [&self.thin, &self.foreign, &self.third, &self.other].iter().for_each(|shape| hard.merge(shape));
        hard
    }

    /// Returns every labelled frame, silent ones included.
    pub fn labelled(&self) -> u64 {
        self.clear.frames + self.hard().frames + self.silent.frames
    }

    pub fn merge(&mut self, other: &SurfaceCounts) {
        self.clear.merge(&other.clear);
        self.thin.merge(&other.thin);
        self.foreign.merge(&other.foreign);
        self.third.merge(&other.third);
        self.other.merge(&other.other);
        self.silent.merge(&other.silent);
    }
}

/// The labels a piece's frames are judged by: the main analysis's, and a second analysis's if any.
pub type AnalysisFrames<'a> = (&'a [Option<Label>], Option<&'a [Option<Label>]>);

/// Counts every labelled frame of a piece in its class, given the reading ranked first at the end at each frame.
pub fn count_surface(
    classes: &[Option<SurfaceClass>],
    top: &[Option<Label>],
    (main, second): AnalysisFrames,
) -> SurfaceCounts {
    let mut counts = SurfaceCounts::default();
    for (frame, class) in classes.iter().enumerate() {
        let (Some(class), Some(label)) = (class, &main[frame]) else {
            continue;
        };
        let second = second.and_then(|labels| labels[frame].as_ref());
        counts.class_mut(*class).add_frame(top[frame].as_ref(), label, second);
    }
    counts
}

/// The classes in the order they are reported, with their names. The hard class comes between
/// the clear class and its four shapes.
pub const REPORTED_CLASSES: [(Option<SurfaceClass>, &str); 7] = [
    (Some(SurfaceClass::Clear), "clear"),
    (None, "hard"),
    (Some(SurfaceClass::Hard(HardShape::Thin)), "  thin"),
    (Some(SurfaceClass::Hard(HardShape::Foreign)), "  foreign"),
    (Some(SurfaceClass::Hard(HardShape::Third)), "  third"),
    (Some(SurfaceClass::Hard(HardShape::Other)), "  other"),
    (Some(SurfaceClass::Silent), "silent"),
];

impl SurfaceCounts {
    /// Returns the counts of one of `REPORTED_CLASSES`, where `None` stands for the hard class.
    pub fn reported(&self, class: Option<SurfaceClass>) -> ClassCounts {
        class.map_or_else(|| self.hard(), |c| *self.class(c))
    }
}
