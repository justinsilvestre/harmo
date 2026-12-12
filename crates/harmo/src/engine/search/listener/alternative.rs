//! Trial settings that each put back the alternative to one decision of docs/design/listener-state.md, so that
//! the decision can be judged against it by a blind sample. All are off by default. The rules that read them
//! are reached without the search's configuration, so the search sets them for the whole process as it starts
//! (`set`); every piece of a run is analysed with the same configuration.

use std::sync::atomic::{AtomicU8, Ordering};

/// The alternative to a decision, as a bit of `Config::listener_alternatives`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Alternative {
    /// Decision 9: the chord before stays held through another chord the notes state wherever that chord shares
    /// two notes with it.
    ChangeShared = 1,
    /// Decision 10: a note whose leaving fits no kind rules no chord out.
    NoKindRulesNothing = 2,
    /// Decision 10: the test by figure's grounds that the design names none for rule a chord out as well: a
    /// note outside the chord that follows another within its segment, and a chord the notes leave without
    /// support.
    FigureGrounds = 4,
    /// Decision 11: the leading-tone triad stated over the dominant is another chord.
    DominantChange = 8,
    /// Decision 13: where the notes state no chord, a new chord enters only where the notes over the next two
    /// quarter notes fit it better than the chord before.
    ImpliedBefore = 16,
    /// Decision 14: a tonic six-four is cadential only on a stronger beat, or a stronger part of the beat, than
    /// the dominant it resolves to.
    SixFourMetre = 32,
}

static ON: AtomicU8 = AtomicU8::new(0);

/// Sets the alternatives switched on, one bit for each.
pub fn set(bits: u8) {
    ON.store(bits, Ordering::Relaxed);
}

/// Reports whether an alternative is switched on.
pub fn is_on(alternative: Alternative) -> bool {
    ON.load(Ordering::Relaxed) & alternative as u8 != 0
}
