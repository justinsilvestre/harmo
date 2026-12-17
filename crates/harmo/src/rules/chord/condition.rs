//! The chord conditions of the search that holds a listener state (docs/design/listener-state.md, "Chords"):
//! the events in the notes that rule a chord out as it goes on, each read from what the state holds (the chord,
//! the members heard, the held bass, the notes outside the chord whose kind is not yet shown and a change in
//! play) and from the notes from the slice on, never from where the chord began.
//!
//! A chord is ruled out where:
//! - a seventh chord's root or seventh, or an augmented triad's fifth, has not sounded while the chord itself is stated,
//!   or a member is missing while its letter sounds altered (`stated`);
//! - a note outside it is left in a way that fits no kind of nonchord tone (`unresolved`), the ninth above a
//!   seventh chord's root aside (`is_ninth`);
//! - the notes state another chord while it goes on, and the bass is no passing or neighbor tone and no
//!   pedal point, a held bass that is not the root of the chord stated over it where `listener_pedal_root` is on,
//!   or from its first slice, and the bass moves before they stop stating it (`change`).

pub mod change;
pub mod stated;
pub mod unresolved;

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChordListening;
use crate::pitch::{Tpc, pitch_class};
use crate::theory::chord::{Chord, Quality};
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
    /// The notes state another chord over a held bass that is its root, which is no pedal of the chord.
    ChangeOverRoot,
    /// The bass moves on from under another chord the notes state while the chord goes on, and the chord does
    /// not return.
    ChangeNotReturned,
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
            Ruled::ChangeOverRoot => "another chord over its own root held",
            Ruled::ChangeNotReturned => "another chord not between two statements of the chord",
        }
    }
}

/// Returns what the listener holds of the context's chord after its slice, given what it held before (empty
/// where the slice opens the segment), or why the notes rule the chord out. The context's members heard must
/// include the slice's.
pub fn hear(context: &ChordSliceContext, before: ChordListening) -> Result<ChordListening, Ruled> {
    hear_by(context, before, change::Pedal::switched())
}

/// Returns what the listener holds of the context's chord after its slice, as `hear` does, with the test of which
/// held basses are pedals given.
pub fn hear_by(
    context: &ChordSliceContext,
    before: ChordListening,
    pedal: change::Pedal,
) -> Result<ChordListening, Ruled> {
    let change = match context.is_opening {
        true => Ok(change::enter(context)),
        false => change::follow_by(context, before.change, pedal),
    };
    if let Some(missing) = stated::missing(context, change.unwrap_or(None)) {
        return Err(Ruled::Unstated(missing));
    }
    let mut notes = match context.is_opening {
        true => Vec::new(),
        false => unresolved::carried(context, &before)?,
    };
    notes.extend(unresolved::struck(context)?);
    Ok(ChordListening { change: change?, ..ChordListening::default() }.with_unresolved(&notes))
}

/// Reports whether a pitch lies a ninth above the root of a dominant seventh chord, major or minor, or a major
/// ninth above the root of a minor seventh chord. Such a note is heard as a member or as a nonchord tone, both
/// ways: "the 9th of the chord often can be analyzed as an NCT", and may be arpeggiated "down to the 7th or to
/// some other chord member", while some ninth chords "maintain the quality of a ninth chord right up to the
/// resolution" (Kostka, Payne and Almén 2023, pp. 426–427, where dominant ninths and a iv9 are the chords
/// shown). So, like a seventh heard for part of the chord (p. 219), it is no note outside the chord, and its
/// leaving rules nothing out.
pub fn is_ninth(chord: Chord, tpc: Tpc) -> bool {
    let interval = (pitch_class(tpc) as i32 - pitch_class(chord.root) as i32).rem_euclid(12);
    match chord.quality {
        Quality::DominantSeventh => interval == 1 || interval == 2,
        Quality::MinorSeventh => interval == 2,
        _ => false,
    }
}
