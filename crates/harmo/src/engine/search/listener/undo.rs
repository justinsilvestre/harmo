//! Undoing a slice that would end every history (docs/design/listener-state.md, "A slice no chord fits"): where the
//! conditions on where a kind of nonchord tone may come, and on when a chord may give way, rule out every chord
//! proposed at a slice after every history held, the listener does not stop hearing. As Temperley's elimination
//! model "undoes" a step "that would eliminate every key" (2001, p. 169), the slice is heard again with those
//! conditions set aside, and the histories go on as the notes alone allow.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

static LEVEL: AtomicU8 = AtomicU8::new(0);

thread_local! {
    /// Whether the slice being searched on this thread is heard again with the conditions set aside.
    static UNDONE: Cell<bool> = const { Cell::new(false) };
}

/// Sets whether a slice that would end every history is heard again (`Config::listener_undo`).
pub fn set(level: u8) {
    LEVEL.store(level, Ordering::Relaxed);
}

/// Whether a slice that would end every history is heard again: 0, not; 1, with the conditions set aside.
pub fn level() -> u8 {
    LEVEL.load(Ordering::Relaxed)
}

/// Reports whether the slice being searched is heard again with the conditions set aside.
pub fn is_undone() -> bool {
    UNDONE.with(Cell::get)
}

/// Runs `hear` with the conditions set aside, as the slice is heard again.
pub fn heard_again<T>(hear: impl FnOnce() -> T) -> T {
    UNDONE.with(|undone| undone.set(true));
    let result = hear();
    UNDONE.with(|undone| undone.set(false));
    result
}

/// Prints, with `HARMO_LISTENER_FIRES` set, each slice heard again, and whether any history goes on there.
pub fn report(moment: &crate::engine::moment::Moment, goes_on: bool) {
    super::trace::heard_again(moment.index);
    if super::fires::is_on() {
        let at = moment.slices[moment.index].start;
        super::fires::print(if goes_on { "undo" } else { "undo_empty" }, at, at, None);
    }
}
