//! The chord conditions of the search that holds a listener state (docs/design/listener-state.md, "Chords"):
//! the events in the notes that rule a chord out as it goes on, each read from what the state holds (the chord,
//! the members heard, the held bass, the notes outside the chord whose kind is not yet shown and a change in
//! play) and from the notes from the slice on, never from where the chord began.
//!
//! A chord is ruled out where:
//! - a seventh chord's root or seventh, or an augmented triad's fifth, has not sounded, or a member is missing while its letter sounds
//!   altered (`stated`);
//! - a note outside it is left in a way that fits no kind of nonchord tone (`unresolved`);
//! - the notes state another chord while it goes on, and the bass is no passing or neighbor tone and no
//!   pedal point, or from its first slice, and the bass moves before they stop stating it (`change`).

pub mod change;
pub mod stated;
pub mod unresolved;

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChordListening;
use stated::Missing;

/// Why the notes rule a chord out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Ruled {
    /// A member the chord needs has not sounded, or sounds altered.
    Unstated(Missing),
    /// A note outside the chord is left in a way that fits no kind of nonchord tone.
    NoKind,
    /// A note taken as a free anticipation moves on while the chord goes on, so it anticipated nothing.
    UnansweredAnticipation,
    /// The notes state another chord while the chord goes on, over a bass that came or left by leap.
    ChangeByLeap,
    /// The bass moves on from under another chord the notes state while the chord goes on, and the chord does
    /// not return.
    ChangeNotReturned,
    /// The notes state another chord over the held bass that the chord itself came in over.
    ChangeOverHeldBass,
    /// The notes state another chord at the chord's first slice, over a bass that is not the chord's root.
    ChangeAtStart,
}

/// Trial switches of this round, read once from `HARMO_CARRIED_TRIAL` (bits): 1 silence, 2 pedal's own chord,
/// 4 delayed arrival over the root.
pub fn trial(bit: u32) -> bool {
    static BITS: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *BITS.get_or_init(|| std::env::var("HARMO_CARRIED_TRIAL").ok().and_then(|v| v.parse().ok()).unwrap_or(0))
        & bit
        != 0
}

impl Ruled {
    pub fn name(self) -> &'static str {
        match self {
            Ruled::Unstated(Missing::Root) => "seventh chord without its root",
            Ruled::Unstated(Missing::Seventh) => "seventh chord without its seventh",
            Ruled::Unstated(Missing::Fifth) => "augmented triad without its fifth",
            Ruled::Unstated(Missing::Altered) => "member sounds altered",
            Ruled::NoKind => "no kind",
            Ruled::UnansweredAnticipation => "anticipates no chord",
            Ruled::ChangeByLeap => "another chord over a leaping bass",
            Ruled::ChangeNotReturned => "another chord not between two statements of the chord",
            Ruled::ChangeOverHeldBass => "another chord over the held bass the chord came in over",
            Ruled::ChangeAtStart => {
                "another chord stated where the chord would begin, its root not in the bass"
            }
        }
    }
}

/// Returns what the listener holds of the context's chord after its slice, given what it held before (empty
/// where the slice opens the segment), or why the notes rule the chord out. The context's members heard must
/// include the slice's.
pub fn hear(context: &ChordSliceContext, before: ChordListening) -> Result<ChordListening, Ruled> {
    if let Some(missing) = stated::missing(context) {
        return Err(Ruled::Unstated(missing));
    }
    let mut notes = match context.is_opening {
        true => Vec::new(),
        false => unresolved::carried(context, &before)?,
    };
    notes.extend(unresolved::struck(context)?);
    let change = match context.is_opening {
        true => change::enter(context)?,
        false => change::follow(context, before.change)?,
    };
    Ok(ChordListening { change, ..ChordListening::default() }.with_unresolved(&notes))
}
