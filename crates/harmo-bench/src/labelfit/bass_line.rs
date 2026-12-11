//! The lowest sounding pitch class at every moment of a score, over all parts and in the bottom part alone.

use super::sounding::PitchClassSet;
use harmo::pitch::pitch_class;
use harmo::score::model::{Offset, Score};
use harmo::score::slicing::{Slice, slice_score};

const EPSILON: f64 = 1e-6;
/// The longest stretch, in quarter notes, of a rest or another lowest note that a held bass passes over,
/// as when a pedal is restruck after an eighth rest.
const INTERRUPTION: Offset = 0.5;

/// The score cut into runs of one lowest pitch class (or `None` where nothing sounds).
pub struct LowestLine {
    starts: Vec<Offset>,
    ends: Vec<Offset>,
    lowest: Vec<Option<u8>>,
    /// Whether the run sounds one pitch class at a time, as a single line or in octaves.
    is_single_line: Vec<bool>,
}

impl LowestLine {
    pub fn new(slices: &[Slice]) -> LowestLine {
        let mut line = LowestLine {
            starts: Vec::new(),
            ends: Vec::new(),
            lowest: Vec::new(),
            is_single_line: Vec::new(),
        };
        for slice in slices {
            let lowest = slice.bass().map(|n| pitch_class(n.tpc));
            let is_single_line = slice.is_single_line() || lowest.is_none();
            let continues =
                line.lowest.last() == Some(&lowest) && line.is_single_line.last() == Some(&is_single_line);
            if let (true, Some(end)) = (continues, line.ends.last_mut()) {
                *end = slice.start + slice.duration;
                continue;
            }
            line.starts.push(slice.start);
            line.ends.push(slice.start + slice.duration);
            line.lowest.push(lowest);
            line.is_single_line.push(is_single_line);
        }
        line
    }

    /// Returns every pitch class that sounds lowest at some moment from `start` to `end`.
    pub fn classes(&self, start: Offset, end: Offset) -> PitchClassSet {
        let lowest = &self.lowest[self.range(start, end)];
        lowest.iter().flatten().fold(0, |set, pc| set | 1 << pc)
    }

    /// Reports whether one pitch class at a time sounds from `start` to `end`, wherever anything sounds.
    pub fn is_single_line(&self, start: Offset, end: Offset) -> bool {
        self.is_single_line[self.range(start, end)].iter().all(|single| *single)
    }

    /// Returns the lowest pitch class sounding at a time.
    pub fn at(&self, time: Offset) -> Option<u8> {
        let index = self.ends.partition_point(|&e| e <= time + EPSILON);
        let starts_by = self.starts.get(index).is_some_and(|&s| s <= time + EPSILON);
        if starts_by { self.lowest[index] } else { None }
    }

    /// Returns the pitch class that is lowest from `start` to `end` apart from brief interruptions,
    /// if there is one.
    pub fn sustained(&self, start: Offset, end: Offset) -> Option<u8> {
        let mut held = None;
        for index in self.range(start, end) {
            match self.lowest[index] {
                _ if self.is_brief(index) => {}
                Some(pc) if held.is_none_or(|h| h == pc) => held = Some(pc),
                Some(_) => return None,
                None => {}
            }
        }
        held
    }

    /// Returns the stretch around the span from `start` to `end` through which the pitch class stays lowest,
    /// passing over brief interruptions.
    pub fn held_extent(&self, start: Offset, end: Offset, pc: u8) -> (Offset, Offset) {
        let range = self.range(start, end);
        if range.is_empty() {
            return (start, end);
        }
        let continues = |index: &usize| self.lowest[*index] == Some(pc) || self.is_brief(*index);
        let is_held = |index: &usize| self.lowest[*index] == Some(pc);
        let first = (0..=range.start).rev().take_while(continues).filter(is_held).last();
        let last =
            (range.end.saturating_sub(1)..self.lowest.len()).take_while(continues).filter(is_held).last();
        (first.map_or(start, |i| self.starts[i]), last.map_or(end, |i| self.ends[i]))
    }

    fn is_brief(&self, index: usize) -> bool {
        self.ends[index] - self.starts[index] <= INTERRUPTION + EPSILON
    }

    /// Returns the indices of the runs that overlap the span from `start` to `end`.
    fn range(&self, start: Offset, end: Offset) -> std::ops::Range<usize> {
        let first = self.ends.partition_point(|&e| e <= start + EPSILON);
        let last = self.starts.partition_point(|&s| s < end - EPSILON);
        first..last.max(first)
    }
}

/// What sounds lowest in a score: over all its parts, and in its last part in score order,
/// which is the bass part of a quartet, a chorale or a song with piano.
pub struct BassLine {
    pub all_parts: LowestLine,
    pub bottom_part: LowestLine,
}

impl BassLine {
    pub fn new(score: &Score, slices: &[Slice]) -> BassLine {
        let bottom = score.notes.iter().map(|n| n.part).max();
        let notes = score.notes.iter().filter(|n| Some(n.part) == bottom).cloned().collect();
        let bottom_score = Score { notes, measures: score.measures.clone(), ..Score::default() };
        BassLine {
            all_parts: LowestLine::new(slices),
            bottom_part: LowestLine::new(&slice_score(&bottom_score)),
        }
    }
}
