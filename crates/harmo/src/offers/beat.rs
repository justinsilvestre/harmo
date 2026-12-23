//! The beat of a moment, and the other metrical units it falls in: which slices sound in them.

use crate::score::slicing::Slice;

/// The metric level from which a slice's onset counts as a beat.
pub const BEAT_LEVEL: u8 = 2;

/// The slices that sound in a metrical unit, among the slices heard.
#[derive(Clone, Copy)]
pub struct Unit {
    /// The first slice that sounds in it, which is held into it from before where no slice starts at its onset.
    pub onset: usize,
    /// One past the last slice that sounds in it, which may be held past its end.
    pub end: usize,
    /// Whether the first slice is held into it.
    pub is_held_into: bool,
    /// The metric level of its onset.
    pub level: u8,
}

impl Unit {
    pub fn window(self) -> (usize, usize) {
        (self.onset, self.end)
    }
}

/// The metrical unit of `level` in which slice `now` starts. A unit starts where a slice does, or inside a slice that is
/// held over its onset (`Slice::crossed`).
pub fn unit(slices: &[Slice], now: usize, level: u8) -> Unit {
    let starts = |at: usize| slices[at].metric_level >= level;
    let last_crossed = |at: usize| slices[at].crossed.iter().copied().rfind(|&crossed| crossed >= level);
    let begins = |at: usize| match last_crossed(at).filter(|_| at < now) {
        Some(crossed) => Some((at, true, crossed)),
        None => starts(at).then_some((at, false, slices[at].metric_level)),
    };
    let (onset, is_held_into, level_at) =
        (0..=now).rev().find_map(begins).unwrap_or((now, false, slices[now].metric_level));
    let end = if slices[now].is_held_over(level) { now + 1 } else { end_after(slices, now, level) };
    Unit { onset, end, is_held_into, level: level_at }
}

/// One past the last slice that sounds in the metrical unit of `level` in which slice `now` ends: a later unit than the
/// one it starts in, where it is held over the onset of one.
pub fn end_after(slices: &[Slice], now: usize, level: u8) -> usize {
    let ends = |at: usize| match slices[at].metric_level >= level {
        true => Some(at),
        false => slices[at].is_held_over(level).then_some(at + 1),
    };
    (now + 1..slices.len()).find_map(ends).unwrap_or(slices.len())
}
