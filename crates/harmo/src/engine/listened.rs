//! How far into the music the rules listened when the search formed the states held after each slice.
//!
//! A rule may look past the slice it judges, so the states held after a slice can depend on later music.
//! The readings read from those states can be given only once that music has been heard (`Heard::given_through`).

use crate::heard::lagged_slice;
use crate::score::slicing::Slice;
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

thread_local! {
    /// The last slice that a rule has examined on this thread since `Listened::take_examined` read it.
    static EXAMINED: Cell<usize> = const { Cell::new(0) };
}

/// Notes that a rule has examined the music through `slice`, where the rule holds no `Layers` to record it in. The
/// search, which runs on one thread, adds it to its own record once the slice it is at has been searched.
pub fn examined(slice: usize) {
    EXAMINED.with(|last| last.set(last.get().max(slice)));
}

/// Returns what `f` returns, leaving out of the record what the rules examine in it, as where a trace asks them again.
pub fn unrecorded<T>(f: impl FnOnce() -> T) -> T {
    let before = EXAMINED.with(Cell::get);
    let found = f();
    EXAMINED.with(|last| last.set(before));
    found
}

/// For each slice searched, the last slice that any rule had listened to once the states after it were formed.
#[derive(Debug, Default)]
pub struct Listened {
    through: Vec<AtomicU32>,
}

impl Listened {
    pub const fn new() -> Listened {
        Listened { through: Vec::new() }
    }

    /// Begins the next slice, whose states depend on what formed the states before it.
    pub fn begin_slice(&mut self) {
        let slice = self.through.len() as u32;
        let before = self.through.last().map_or(0, |through| through.load(Ordering::Relaxed));
        self.through.push(AtomicU32::new(before.max(slice)));
    }

    /// Records that a rule judging the slice begun last listened to the music through `slice`.
    /// A rule records the last slice it examined, also where it found nothing there.
    pub fn extend(&self, slice: usize) {
        if let Some(through) = self.through.last() {
            through.fetch_max(slice as u32, Ordering::Relaxed);
        }
    }

    /// Records what the rules have examined on this thread since this was last called (`examined`), for the slice begun
    /// last; before the first slice is begun, it only forgets it.
    pub fn take_examined(&self) {
        self.extend(EXAMINED.with(Cell::take));
    }

    /// Records that a rule judging the slice begun last listened for `look_ahead` quarter notes after its start.
    pub fn extend_by(&self, slices: &[Slice], look_ahead: f64) {
        if let Some(now) = self.through.len().checked_sub(1) {
            self.extend(lagged_slice(slices, now, look_ahead));
        }
    }

    /// Returns the last slice listened to when the states held after slice `at` were formed, never before `at`.
    pub fn through(&self, at: usize) -> usize {
        self.through.get(at).map_or(at, |through| through.load(Ordering::Relaxed) as usize)
    }

    /// Returns the record of the first `count` slices.
    pub fn of_first(&self, count: usize) -> Listened {
        let copied = |through: &AtomicU32| AtomicU32::new(through.load(Ordering::Relaxed));
        Listened { through: self.through.iter().take(count).map(copied).collect() }
    }
}

impl Clone for Listened {
    fn clone(&self) -> Listened {
        self.of_first(self.through.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn begun(count: usize) -> Listened {
        let mut listened = Listened::new();
        (0..count).for_each(|_| listened.begin_slice());
        listened
    }

    #[test]
    fn a_slice_that_no_rule_looks_past_is_listened_to_itself() {
        assert_eq!(begun(3).through(2), 2);
    }

    #[test]
    fn the_farthest_slice_that_a_rule_listened_to_counts() {
        let listened = begun(1);
        [5, 3].into_iter().for_each(|slice| listened.extend(slice));
        assert_eq!(listened.through(0), 5);
    }

    #[test]
    fn later_states_depend_on_all_that_formed_the_states_before_them() {
        let mut listened = begun(1);
        listened.extend(5);
        listened.begin_slice();
        assert_eq!(listened.through(1), 5);
    }
}
