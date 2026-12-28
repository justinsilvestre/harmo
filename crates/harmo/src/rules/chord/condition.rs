//! The chord conditions of the search (docs/design/listener-state.md, "Chords"):
//! the events in the notes that rule a chord out as it goes on, each read from what the state holds (the chord,
//! the members heard, the held bass, the notes outside the chord whose kind is not yet shown and a change in
//! play) and from the notes from the slice on, never from where the chord began.
//!
//! A chord is ruled out where:
//! - a seventh chord's root or seventh, or an augmented triad's fifth, has not sounded,
//!   or a member is missing while its letter sounds altered (`stated`);
//! - a note outside it is left in a way that fits no kind of nonchord tone (`unresolved`), the ninth above a
//!   seventh chord's root aside (`is_ninth`);
//! - the notes state another chord while it goes on, and the bass is no passing or neighbor tone and no
//!   pedal point, or from its first slice, and the bass moves before they stop stating it (`change`).

pub mod change;
pub mod record;
pub mod stated;
pub mod stray;
pub mod unresolved;

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::{ChangeInPlay, ChordListening};
use crate::engine::decision::{Reason, stops};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::grounds::HeardNote;
use crate::theory::chord::{Chord, Quality};
use change::{ChangeOver, NotReturned};
use stated::{Missing, Unstated};
use unresolved::NoteOutside;

/// The rule by which the notes rule a chord out.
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
        }
    }
}

/// Why the notes rule a chord out: the rule (`ruled`) with what it found. Each rule reads besides the chord, the members
/// heard of it and the bass held under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuledBy {
    Unstated(Unstated),
    NoKind(NoteOutside),
    UnansweredAnticipation(NoteOutside),
    ChangeByLeap(ChangeOver),
    ChangeAfterRest(ChangeOver),
    ChangeNotReturned(NotReturned),
}

impl RuledBy {
    pub fn ruled(&self) -> Ruled {
        match self {
            RuledBy::Unstated(unstated) => Ruled::Unstated(unstated.missing()),
            RuledBy::NoKind(_) => Ruled::NoKind,
            RuledBy::UnansweredAnticipation(_) => Ruled::UnansweredAnticipation,
            RuledBy::ChangeByLeap(_) => Ruled::ChangeByLeap,
            RuledBy::ChangeAfterRest(_) => Ruled::ChangeAfterRest,
            RuledBy::ChangeNotReturned(_) => Ruled::ChangeNotReturned,
        }
    }

    /// The note outside the chord that rules it out, where one does by its own line.
    pub fn note(&self) -> Option<NoteOutside> {
        match *self {
            RuledBy::NoKind(note) | RuledBy::UnansweredAnticipation(note) => Some(note),
            _ => None,
        }
    }

    /// The notes heard that the rule reads.
    pub fn notes(&self) -> Vec<HeardNote> {
        match self {
            RuledBy::Unstated(unstated) => unstated.notes(),
            RuledBy::NoKind(note) | RuledBy::UnansweredAnticipation(note) => note.notes(),
            RuledBy::ChangeByLeap(change) | RuledBy::ChangeAfterRest(change) => change.notes(),
            RuledBy::ChangeNotReturned(change) => change.notes(),
        }
    }
}

impl Reason for RuledBy {
    fn rule(&self) -> &'static str {
        self.ruled().name()
    }
}

/// Returns what the listener holds of the context's chord after its slice, given what it held before (empty
/// where the slice opens the segment), or why the notes rule the chord out. The context's members heard must
/// include the slice's.
pub fn hear(context: &ChordSliceContext, before: ChordListening) -> Result<ChordListening, RuledBy> {
    let change = change_in_play(context, before);
    states_members(context)?;
    let mut notes = Vec::new();
    for pending in before.unresolved() {
        notes.extend(unresolved::carried(context, pending)?);
    }
    for struck in unresolved::struck_outside(context) {
        notes.extend(unresolved::struck(context, struck)?);
    }
    let change = match change {
        Ok(change) => change,
        Err(ruled) => stops(Some(ruled)).map(|()| None)?,
    };
    Ok(ChordListening { change, ..ChordListening::default() }.with_unresolved(&notes))
}

/// Returns every reason for which the notes rule the context's chord out, in the order in which `hear` tests for them.
pub fn all_ruling(context: &ChordSliceContext, before: ChordListening) -> Vec<RuledBy> {
    let change = change_in_play(context, before);
    let carried = before.unresolved().filter_map(|n| unresolved::carried(context, n).err());
    let struck = unresolved::struck_outside(context).filter_map(|n| unresolved::struck(context, n).err());
    let members = states_members(context).err();
    members.into_iter().chain(carried).chain(struck).chain(change.err()).collect()
}

/// Returns the change in play after the context's slice, or why another chord that the notes state rules the chord out.
fn change_in_play(
    context: &ChordSliceContext,
    before: ChordListening,
) -> Result<Option<ChangeInPlay>, RuledBy> {
    match context.is_opening {
        true => Ok(change::enter(context)),
        false => change::follow(context, before.change),
    }
}

/// Tests whether the members that the context's chord needs have sounded (`stated::missing`).
fn states_members(context: &ChordSliceContext) -> Result<(), RuledBy> {
    stops(stated::missing(context).map(RuledBy::Unstated))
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
