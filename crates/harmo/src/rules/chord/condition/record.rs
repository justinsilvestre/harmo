//! Records, for diagnosis only, which allowances of the chord conditions a chord was heard through: the kind given
//! to each note outside it and how the bass came to another chord kept beside it. Nothing is recorded unless a
//! caller on the same thread asks for it (`recording`), which only the offer-sources trace does, after the search;
//! the search itself never records, and what it holds does not depend on this.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether any thread has ever recorded: a quick test that spares the search the thread-local look-up.
static EVER: AtomicBool = AtomicBool::new(false);

thread_local! {
    static LOG: RefCell<Option<Vec<Event>>> = const { RefCell::new(None) };
}

/// Why a note outside the chord is let stand, as the conditions judged it at a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// A held bass that began as a member of the chord before: a pedal point however it is struck.
    PedalBass,
    /// A bass, or a note above it, heard as a pedal because its pitch class sounded in a whole triad earlier in
    /// its line (`is_upper_pedal`).
    UpperPedal,
    /// The kind its line shows, and whether its line had yet to move on.
    Kind { kind: crate::rules::chord::nonchord_tone::NonchordKind, is_pending: bool },
    /// Approached and left by leap: a free anticipation, awaiting the next chord.
    FreeAnticipation,
    /// Approached and left by leap, and resolved by step in the voice its line implies.
    ImpliedVoice,
    /// Entered after silence and left by step: an appoggiatura after a rest, and whether its line had yet to move on.
    AfterRest { is_pending: bool },
    /// Its line stops on it while other voices sound on, so it is not left at all.
    LineStops,
    /// Its line is not heard leaving it by the look-ahead, or it sounds to the last slice heard.
    NotShown,
    /// The ninth above a seventh chord's root (`is_ninth`).
    Ninth,
    /// It fits no kind.
    NoKind,
}

/// What the conditions record.
#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// A note outside the chord, struck at slice `onset` at MIDI pitch `midi` in the part and voice given, judged at
    /// slice `at`.
    Note { at: usize, onset: usize, midi: i32, line: (u16, u16), why: Why },
    /// The bass under another chord the notes state, at slice `at`, read as come by step (`by_step`) or held or
    /// struck again at its pitch, from the note `before`, with its line resting just before it (`rests`).
    Approach { at: usize, by_step: bool, rests: bool, before: Option<i32> },
}

/// Reports whether the conditions record on this thread.
pub fn is_on() -> bool {
    EVER.load(Ordering::Relaxed) && LOG.with(|log| log.borrow().is_some())
}

/// Records an event where the conditions record on this thread.
pub fn note(event: impl FnOnce() -> Event) {
    if !EVER.load(Ordering::Relaxed) {
        return;
    }
    LOG.with(|log| {
        if let Some(events) = log.borrow_mut().as_mut() {
            events.push(event());
        }
    });
}

/// Runs `f` with the conditions recording on this thread, and returns its result with what they recorded.
pub fn recording<T>(f: impl FnOnce() -> T) -> (T, Vec<Event>) {
    EVER.store(true, Ordering::Relaxed);
    let outer = LOG.with(|log| log.replace(Some(Vec::new())));
    let result = f();
    let events = LOG.with(|log| log.replace(outer)).unwrap_or_default();
    (result, events)
}
