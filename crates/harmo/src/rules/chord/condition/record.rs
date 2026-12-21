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
    /// The kind its line shows, with how the note it moves to was judged.
    Kind(crate::rules::chord::nonchord_tone::NonchordKind, Resolved),
    /// The kind its implied voice shows, read across the notes of another voice its line leaps to and from
    /// (`NoteLine::in_implied_voice`), with how the note that voice moves to was judged.
    ImpliedVoice(crate::rules::chord::nonchord_tone::NonchordKind, Resolved),
    /// Approached and left by leap: a free anticipation, awaiting the next chord.
    FreeAnticipation,
    /// Entered after silence and left by step: an appoggiatura after a rest, with how the note it moves to was judged.
    AfterRest(Resolved),
    /// Its line stops on it while other voices sound on, so it is not left at all.
    LineStops,
    /// Its line is not heard leaving it by the look-ahead, or it sounds to the last slice heard.
    NotShown,
    /// Its tone, struck at the slice given within the chord and not yet judged, struck again at its own pitch in
    /// its line: the same tone held on, judged with that striking (`NoteLine::held_on`).
    StruckAgain(usize),
    /// The ninth above a seventh chord's root (`is_ninth`).
    Ninth,
    /// It fits no kind.
    NoKind,
}

/// How the note a nonchord tone moves to was judged (`unresolved::resolution`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolved {
    /// No next note is judged: the kind needs none, or the line moves on after the chord.
    Unjudged,
    /// A member of the chord, or its ninth.
    Member,
    /// A note outside the chord that is a nonchord tone of a kind its own line shows.
    ToNonchord,
    /// A note outside the chord reached by leap, the line coming back by step on the note after.
    LeapBack,
    /// Not yet heard.
    Pending,
    /// Of no kind: the chord is ruled out.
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
