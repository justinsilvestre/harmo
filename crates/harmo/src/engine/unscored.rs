//! A guard showing that the search holding a listener state, and what it offers, compute no score
//! (docs/design/listener-state.md, "What the model leaves to score"). Every function that computes or compares a
//! score or a fit (rule scores and costs, chord-template fits, key profiles, deficits, standings) calls `touched`;
//! while the listener settings have forbidden scores on the thread (`forbid`), a call panics, naming the function.
//!
//! With `HARMO_SCORE_GUARD=list:<path>` a call is counted instead, and the counts by function and caller are
//! written to `<path>` whenever a forbidding guard ends, so that one run can list every place still reached.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::panic::Location;
use std::sync::{LazyLock, Mutex};

thread_local! {
    static FORBIDDEN: Cell<bool> = const { Cell::new(false) };
}

/// Where calls are counted instead of failing, from `HARMO_SCORE_GUARD`.
static LIST_PATH: LazyLock<Option<String>> = LazyLock::new(|| {
    let setting = std::env::var("HARMO_SCORE_GUARD").ok()?;
    setting.strip_prefix("list:").map(str::to_string)
});

/// The calls counted so far, by function and caller.
static COUNTS: Mutex<BTreeMap<(&'static str, String), u64>> = Mutex::new(BTreeMap::new());

/// Forbids scores on the current thread until dropped, where `on`; the state before comes back on drop.
#[must_use]
pub struct Forbidden {
    before: bool,
    on: bool,
}

/// Forbids scores on the current thread while the returned guard lives, where `on` (the listener settings).
pub fn forbid(on: bool) -> Forbidden {
    let before = FORBIDDEN.with(|f| f.replace(f.get() || on));
    Forbidden { before, on }
}

impl Drop for Forbidden {
    fn drop(&mut self) {
        FORBIDDEN.with(|f| f.set(self.before));
        if self.on {
            write_counts();
        }
    }
}

/// Reports whether scores are forbidden on the current thread.
pub fn is_forbidden() -> bool {
    FORBIDDEN.with(Cell::get)
}

/// Marks a call to a function that computes or compares a score or a fit, named by `what`: fails where scores are
/// forbidden, or counts the call with `HARMO_SCORE_GUARD=list:<path>`.
#[track_caller]
#[inline]
pub fn touched(what: &'static str) {
    if is_forbidden() {
        hit(what, Location::caller());
    }
}

/// Marks a call that runs the scoring hooks given, named by `what`, as `touched` does, where there are any: a sum
/// over no hooks computes nothing.
#[track_caller]
#[inline]
pub fn touched_by<T>(hooks: &[T], what: &'static str) {
    if !hooks.is_empty() {
        touched(what);
    }
}

#[cold]
fn hit(what: &'static str, caller: &Location) {
    if LIST_PATH.is_none() {
        panic!("a score is computed in the listener path: {what} at {caller}");
    }
    let mut counts = COUNTS.lock().unwrap_or_else(|e| e.into_inner());
    *counts.entry((what, caller.to_string())).or_default() += 1;
}

fn write_counts() {
    let Some(path) = LIST_PATH.as_ref() else { return };
    let counts = COUNTS.lock().unwrap_or_else(|e| e.into_inner());
    let lines: Vec<String> = counts.iter().map(|((what, at), n)| format!("{n}\t{what}\t{at}")).collect();
    let _ = std::fs::write(path, lines.join("\n") + "\n");
}
