//! What a slice of music does to the keys in play, with what each change was made from. A listener's keys are changed
//! only by such a change (`One::made`), so that none happens without its reason, and the reason told is the one that made
//! it (docs/design/explanations.md).

use super::Tonicized;
use crate::rules::grounds::HeardNote;
use crate::rules::key::in_play::{GoesOn, Lead, Signed};
use crate::theory::key::Key;

/// A change in the keys in play for a listener who holds one local tonic possible, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Change {
    /// A sign brings a key in as a local tonic beside the key established, in place of another where one was in play.
    ComesIn { key: Key, by: Signed, beside: Key, instead_of: Option<Key> },
    /// A chord applied to the dominant of the local tonic keeps that key in play.
    GoesOnToDominant { key: Key },
    /// A sign settles the opening reading on a key.
    Settled { key: Key, by: SettledBy },
    /// A cadence in the local tonic arrives after this dominant, beside the key established, and whether it ends a group is not heard yet.
    CadenceArrives { key: Key, dominant: Lead, beside: Key },
    /// A new group begins after a cadence in the local tonic, which becomes the key established in place of another.
    Confirmed { key: Key, instead_of: Key },
    /// A cadence in the local tonic is heard to confirm nothing.
    CadenceEndsNothing { key: Key, why: NoEnd },
    /// The music goes past the applied chord or six-four that brought the local tonic in.
    GoesPastSign(Tonicized),
    /// The local tonic is no longer in play.
    Leaves { key: Key, why: Leaves },
    /// The local tonic's mode is the other one now.
    TurnsMode { to: Key },
}

/// The sign that settles the opening reading, with the dominant that it reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettledBy {
    /// The key's tonic triad after its dominant.
    TonicAfterDominant(Lead),
    /// A cadence in a local tonic heard beside the opening reading.
    CadenceInLocal(Lead),
    /// A cadence in the opening reading's own key.
    Cadence(Lead),
}

impl SettledBy {
    pub fn dominant(&self) -> Lead {
        match *self {
            SettledBy::TonicAfterDominant(lead)
            | SettledBy::CadenceInLocal(lead)
            | SettledBy::Cadence(lead) => lead,
        }
    }
}

/// Why a cadence in the local tonic confirms nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NoEnd {
    /// A new group begins, but this note of the key established, foreign to the local tonic's, sounds.
    ReturnsToHeld(HeardNote),
    /// The next chord begins and no new group with it.
    NoGroupBegins,
}

/// Why a local tonic is no longer in play.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Leaves {
    /// A chord begins, after the resolution of the applied chord that brought it in, that is not one of its own.
    AtForeignChord,
    /// The music goes on in the key established.
    GoesOn(GoesOn),
    /// A cadence in the key established, after this dominant.
    CadenceInHeld(Lead),
}

/// What hears the changes that a step makes, as it makes them: nothing in the search (`()`), and a list in an account of
/// them.
pub trait Changes: Default {
    fn made(&mut self, change: Change);
}

impl Changes for () {
    fn made(&mut self, _: Change) {}
}

impl Changes for Vec<Change> {
    fn made(&mut self, change: Change) {
        self.push(change);
    }
}
