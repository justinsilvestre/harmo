//! The chord conditions of the search (docs/design/listener-state.md, "Chords"):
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
//!   pedal point, or from its first slice, and the bass moves before they stop stating it (`change`);
//! - with `Alternative::TonicBass` on, the bass leaves the root of a major triad or dominant seventh chord for the
//!   note a fifth below it, the tonic of a cadence, and does not move on by step (`arrival`).

pub mod arrival;
pub mod change;
pub mod record;
pub mod stated;
pub mod unresolved;

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChordListening;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::listener::fires;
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
    /// The notes state another chord while the chord goes on, over a bass that enters after a rest in its line, so
    /// that no note approaches it.
    ChangeAfterRest,
    /// The bass moves on from under another chord the notes state while the chord goes on, and the chord does
    /// not return.
    ChangeNotReturned,
    /// Another chord the notes state over a bass struck by step has lasted longer than the chord before it.
    ChangeOutlasts,
    /// The notes state another chord while the chord goes on, over a held bass that is that chord's root, so no
    /// pedal of the chord.
    ChangeOverRoot,
    /// The bass leaves the root of a dominant for the note a fifth below it, where the tonic begins.
    TonicBass,
    /// A new chord opens after the chord while another chord the notes state over it is still in play, so that
    /// it never returned and no bass passed on from under the other chord.
    ChangeUnsettled,
    /// The chord was not heard at the slice before, where no chord fitted the notes, so it is not held to go on.
    NotHeard,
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
            Ruled::ChangeAfterRest => "another chord over a bass entering after a rest",
            Ruled::ChangeNotReturned => "another chord not between two statements of the chord",
            Ruled::ChangeOutlasts => "another chord lasting longer than the chord before it",
            Ruled::ChangeOverRoot => "another chord over its own root held in the bass",
            Ruled::TonicBass => "the bass reaches the tonic",
            Ruled::ChangeUnsettled => "another chord never settled before the next chord",
            Ruled::NotHeard => "not heard at the slice before",
        }
    }
}

/// Returns what the listener holds of the context's chord after its slice, given what it held before (empty
/// where the slice opens the segment), or why the notes rule the chord out. The context's members heard must
/// include the slice's.
pub fn hear(context: &ChordSliceContext, before: ChordListening) -> Result<ChordListening, Ruled> {
    let heard = hear_by_notes(context, before)?;
    let wide = is_on(Alternative::TonicBassEntry);
    match is_on(Alternative::TonicBass) && arrival::reaches_tonic(context, wide) {
        true => {
            if fires::is_on() {
                let kind =
                    if arrival::reaches_tonic(context, false) { "tonic_bass" } else { "tonic_bass_entry" };
                fires::print_chord(kind, context.slice.start, context.chord);
            }
            Err(Ruled::TonicBass)
        }
        false => Ok(heard),
    }
}

/// Returns what the listener holds of the context's chord after its slice, or why the notes rule it out, by every
/// condition but the bass reaching the tonic.
fn hear_by_notes(context: &ChordSliceContext, before: ChordListening) -> Result<ChordListening, Ruled> {
    let change = match context.is_opening {
        true => Ok(change::enter(context)),
        false => change::follow(context, before.change),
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
