//! Finds the stretches of a score where one pitch class sounds at a time, and names their texture,
//! so that a report can show how the engine and the experts read a single line or a unison.
//! It looks at the whole score and is for reports only: no rule uses it.

use harmo::score::slicing::Slice;
use std::ops::Range;

/// A stretch shorter than this, in quarter notes, is a brief note or two rather than a passage.
pub const BRIEF_QUARTERS: f64 = 1.0;

/// A passage is in unison when at least this share of its sounding time has two or more notes.
const UNISON_SHARE: f64 = 0.5;

/// The texture of a stretch where every sounding note has one pitch class.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum LineTexture {
    /// A passage of one line, one note at a time, lasting at least a quarter note.
    Line,
    /// A passage of two or more parts on one pitch class, in unison or octaves, lasting at least a quarter note.
    Unison,
    /// A brief line, shorter than a quarter note, with chords on both sides.
    BetweenChords,
    /// A brief line next to a rest or the edge of the piece.
    Brief,
}

pub const LINE_TEXTURES: [LineTexture; 4] =
    [LineTexture::Line, LineTexture::Unison, LineTexture::BetweenChords, LineTexture::Brief];

impl LineTexture {
    pub fn name(self) -> &'static str {
        match self {
            LineTexture::Line => "single line",
            LineTexture::Unison => "unison",
            LineTexture::BetweenChords => "between chords",
            LineTexture::Brief => "brief, other",
        }
    }
}

/// A run of slices in which each slice sounds one pitch class or none,
/// beginning and ending with a sounding slice.
#[derive(Clone, PartialEq, Debug)]
pub struct LineStretch {
    pub slices: Range<usize>,
    pub texture: LineTexture,
}

/// Returns every stretch of the slices where one pitch class sounds at a time, rests inside it included.
pub fn find_line_stretches(slices: &[Slice]) -> Vec<LineStretch> {
    let mut stretches = Vec::new();
    let mut start = 0;
    while start < slices.len() {
        if !slices[start].is_single_line() {
            start += 1;
            continue;
        }
        let is_inside = |i: &usize| slices[*i].is_single_line() || slices[*i].notes.is_empty();
        let run_end = (start..slices.len()).find(|i| !is_inside(i)).unwrap_or(slices.len());
        let end = (start..run_end).rev().find(|&i| slices[i].is_single_line()).unwrap() + 1;
        stretches.push(LineStretch { slices: start..end, texture: texture_of(slices, start..end) });
        start = end;
    }
    stretches
}

fn texture_of(slices: &[Slice], range: Range<usize>) -> LineTexture {
    let (first, last) = (&slices[range.start], &slices[range.end - 1]);
    let duration = last.start + last.duration - first.start;
    if duration < BRIEF_QUARTERS - 1e-6 {
        let is_chord_at = |i: Option<usize>| i.and_then(|i| slices.get(i)).is_some_and(is_chord);
        let is_between = is_chord_at(range.start.checked_sub(1)) && is_chord_at(Some(range.end));
        return if is_between { LineTexture::BetweenChords } else { LineTexture::Brief };
    }
    let stretch = &slices[range];
    let sounding: f64 = stretch.iter().filter(|s| !s.notes.is_empty()).map(|s| s.duration).sum();
    let doubled: f64 = stretch.iter().filter(|s| s.notes.len() >= 2).map(|s| s.duration).sum();
    if doubled >= UNISON_SHARE * sounding { LineTexture::Unison } else { LineTexture::Line }
}

/// Reports whether a slice sounds two or more spelled pitch classes.
fn is_chord(slice: &Slice) -> bool {
    slice.notes.iter().any(|n| n.tpc != slice.notes[0].tpc)
}
