//! How each key that an interpretation holds in force came to be so, as that interpretation and those combined into
//! it heard it.
//!
//! The events that bring a key in, settle it or confirm it are told by the code that decides them
//! (`memory::key::play`) as the listener's state is formed for each interpretation proposed. They are kept with that
//! interpretation, and pass to those that grow from it for as long as the key stands as it did. So what a trace says
//! of a key was heard by an interpretation that leads to the one it speaks of, and not by some other.

use super::record::{GivenUp, Settle};
use crate::engine::model::KeyHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::search::listener::keys::Named;
use crate::engine::search::listener::merge::{Held, MergedInto, opening_merged};
use crate::engine::search::listener::opening::Stated;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::memory::key::play::KeyPlay;
use crate::pitch::Tpc;
use crate::rules::key::in_play::Sign;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use std::cmp::Reverse;
use std::collections::HashMap;

/// What an interpretation heard of a key in the chord it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyEvent {
    /// A sign brings the key in beside the key held.
    Sign(Sign),
    /// The key, one of those possible from the start, is settled.
    Settle(Settle),
    /// A cadence in the key arrives, and whether it ends a group is not heard yet.
    Cadence,
    /// A new group begins after a cadence in the key, which confirms it.
    Confirmed,
}

/// An event with the chords in which an interpretation heard it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyHeard {
    pub event: KeyEvent,
    pub key: Key,
    /// The key established before it.
    pub held: Key,
    /// The slice at which it was heard.
    pub slice: usize,
    pub chord: Chord,
    /// The slice where that chord began.
    pub start: usize,
    /// The chord before it, with the slice where that began.
    pub before: Option<(Chord, usize)>,
    /// How many notes of the two chords do not sound while they are heard.
    pub silent: usize,
}

impl KeyHeard {
    /// Places the events by which a key may have come to stand as it does, the one to tell last: one whose chords sound in
    /// full, or the fullest; of those the latest; and of those the one whose chords began last.
    fn place(&self) -> (Reverse<usize>, usize, usize) {
        (Reverse(self.silent), self.slice, self.start + self.before.map_or(0, |(_, from)| from))
    }
}

/// How a key came to stand as it does in an interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Came {
    /// It is one of the keys possible from the start, and no sign has settled it.
    FromStart,
    /// A sign brought it in as a local key.
    Signed(KeyHeard),
    /// A sign settled it, one of the keys possible from the start, at the slice given; with what was heard there, where
    /// that was an event of its own.
    Settled(usize, Settle, Option<KeyHeard>),
    /// A cadence in it arrived, a local key, and whether it ends a group is not heard yet.
    AtCadence(KeyHeard),
    /// A new group began at the slice given after a cadence in it.
    Confirmed(usize, Option<KeyHeard>),
    /// Every interpretation gave up another key for it.
    TookOver(GivenUp),
}

impl Came {
    fn place(&self) -> (Reverse<usize>, usize, usize) {
        match self {
            Came::Signed(heard) | Came::AtCadence(heard) => heard.place(),
            Came::Settled(_, _, Some(heard)) | Came::Confirmed(_, Some(heard)) => heard.place(),
            Came::Settled(at, _, None) | Came::Confirmed(at, None) => (Reverse(usize::MAX), *at, 0),
            Came::TookOver(given_up) => (Reverse(0), given_up.at, 0),
            Came::FromStart => (Reverse(0), 0, 0),
        }
    }

    /// The one to tell of several ways in which a key came to stand as it does.
    pub fn told(came: impl Iterator<Item = Came>) -> Option<Came> {
        came.reduce(|best, one| if one.place() > best.place() { one } else { best })
    }
}

/// How a key stands in an interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// Possible from the start, and settled by no sign.
    Opening,
    /// The key held.
    Established,
    /// A local key beside the key held.
    Local,
    /// A local key in which a cadence has arrived, whether it ends a group not heard yet.
    AtCadence,
}

/// How a key stands in an interpretation, and how it came to stand so there: of several ways, as where interpretations were
/// combined, the one to tell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyStands {
    pub key: Key,
    pub stands: Stands,
    pub came: Option<Came>,
}

/// What tells a proposed interpretation's chord apart, which with the notes decides what is heard of the keys.
type Proposed = (KeyHypothesisId, KeyHypothesisId, u32);

fn proposed(h: &PendingKeyHypothesis) -> Proposed {
    (h.parent, h.previous, h.reads.0)
}

/// What the interpretations have heard of the keys, up to the slice being recorded.
#[derive(Default)]
pub struct KeysCame {
    /// What the code has told since the last call of `listen`.
    told: Vec<(KeyEvent, Key, Key)>,
    /// The events heard at the slice by each interpretation proposed.
    heard: HashMap<Proposed, Vec<KeyHeard>>,
    /// How each key stands in each interpretation stored after the slice before.
    stored: HashMap<KeyHypothesisId, Vec<KeyStands>>,
    /// The same for each interpretation held at the slice, until it is stored.
    held: Vec<Vec<KeyStands>>,
    settled: Vec<(usize, Key, Settle, Option<KeyHeard>)>,
    given_up: Vec<GivenUp>,
}

impl KeysCame {
    /// Forgets what the code told that belongs to no interpretation proposed.
    pub fn listen(&mut self) {
        self.told.clear();
    }

    pub fn tell(&mut self, event: KeyEvent, key: Key, held: Key) {
        if !self.told.contains(&(event, key, held)) {
            self.told.push((event, key, held));
        }
    }

    /// Keeps what the code has told since `listen` as heard by an interpretation proposed.
    pub fn heard_by(&mut self, pending: &Pending, moment: &Moment, h: &PendingKeyHypothesis) {
        let segment = pending.segment(h).heard;
        let before = (h.previous != KeyHypothesisId::NONE).then(|| moment.layers.segment(h.previous).heard);
        let silent = |chord: Chord, (from, until): (usize, usize)| {
            let slices = &moment.slices[from..=until];
            let sounds = |member: Tpc| slices.iter().any(|s| s.notes.iter().any(|note| note.tpc == member));
            chord.members().filter(|&member| !sounds(member)).count()
        };
        if self.told.is_empty() {
            return;
        }
        let start = segment.start as usize;
        let before = before.map(|before| (before.chord, before.start as usize));
        let silent = silent(segment.chord, (start, moment.index))
            + before.map_or(0, |(chord, from)| silent(chord, (from, start - 1)));
        let heard = self.told.drain(..).map(|(event, key, held)| KeyHeard {
            event,
            key,
            held,
            slice: moment.index,
            chord: segment.chord,
            start,
            before,
            silent,
        });
        let heard: Vec<KeyHeard> = heard.collect();
        for event in &heard {
            if let KeyEvent::Settle(way) = event.event {
                self.settle(moment.index, event.key, way, Some(*event));
            }
        }
        self.heard.insert(proposed(h), heard);
    }

    /// Keeps that a sign settled the key at a slice, which every interpretation hears.
    pub fn settle(&mut self, at: usize, key: Key, way: Settle, heard: Option<KeyHeard>) {
        if !self.settled.iter().any(|(slice, settled, ..)| (*slice, *settled) == (at, key)) {
            self.settled.push((at, key, way, heard));
        }
    }

    /// How a sign settled the key at a slice, if one did there.
    pub fn settled(&self, at: usize, key: Key) -> Option<Came> {
        let found = self.settled.iter().find(|(slice, settled, ..)| (*slice, *settled) == (at, key));
        found.map(|&(at, _, way, heard)| Came::Settled(at, way, heard))
    }

    pub fn give_up(&mut self, given_up: impl Iterator<Item = GivenUp>) {
        self.given_up.extend(given_up);
    }

    /// How the key on a tonic stands after the slice in an interpretation stated, if it is in force there.
    pub fn stands(
        &self,
        (pending, slice): (&Pending, usize),
        (h, (state, before)): &Stated,
        tonic: Tpc,
    ) -> Option<KeyStands> {
        let (key, stands) = standing(&state.play).find(|(key, _)| key.tonic == tonic)?;
        Some(KeyStands { key, stands, came: self.came(pending, slice, (h, before), (key, stands)) })
    }

    /// The events that an interpretation proposed heard at the slice.
    pub fn events(&self, h: &PendingKeyHypothesis) -> &[KeyHeard] {
        self.heard.get(&proposed(h)).map_or(&[], Vec::as_slice)
    }

    /// Finds how each key stands in each interpretation held at the slice, given with those merged into others, by the
    /// ways in which it came to stand so in the interpretations stated that are held as one.
    pub fn hold(
        &mut self,
        (pending, slice): (&Pending, usize),
        stated: &Named,
        (held, merged): (&[&Held], &[(usize, MergedInto)]),
    ) {
        // A merge names the interpretation held by its place in the order proposed.
        let mut order: Vec<usize> = (0..held.len()).collect();
        order.sort_unstable_by_key(|&at| held[at].stated);
        let mut all: Vec<Vec<KeyStands>> = vec![Vec::new(); held.len()];
        let own = held.iter().enumerate().map(|(at, h)| (at, h.stated));
        for (at, position) in own.chain(merged.iter().map(|&(position, into)| (order[into.0], position))) {
            let ((h, (state, before)), _) = &stated.as_slice()[position];
            for (key, stands) in standing(&state.play) {
                let came = self.came(pending, slice, (h, before), (key, stands));
                match all[at].iter_mut().find(|s| s.key == key && s.stands == stands) {
                    Some(found) => found.came = Came::told(found.came.into_iter().chain(came)),
                    None => all[at].push(KeyStands { key, stands, came }),
                }
            }
        }
        self.held = all;
    }

    /// How the keys stand in the interpretation held at the place given, once `hold` has found it.
    pub fn held(&self, place: usize) -> &[KeyStands] {
        self.held.get(place).map_or(&[], Vec::as_slice)
    }

    /// Keeps what `hold` found for the interpretations as they are stored, in the order they were held.
    pub fn store(&mut self, stored: &[KeyHypothesisId]) {
        self.stored = stored.iter().copied().zip(std::mem::take(&mut self.held)).collect();
        self.heard.clear();
    }

    /// How the keys stand in an interpretation stored after the slice before.
    pub fn stored(&self, hypothesis: KeyHypothesisId) -> &[KeyStands] {
        self.stored.get(&hypothesis).map_or(&[], Vec::as_slice)
    }

    /// The ways in which a key came to stand as it does after the slice in an interpretation stated, which held the keys
    /// `before`: those of the interpretations it grew from, where the key stood so there; else what it heard at the slice.
    fn came(
        &self,
        pending: &Pending,
        slice: usize,
        (h, before): (&PendingKeyHypothesis, &KeyPlay),
        (key, stands): (Key, Stands),
    ) -> Option<Came> {
        if stands == Stands::Opening {
            return Some(Came::FromStart);
        }
        let stood = standing(before).any(|(k, s)| k.tonic == key.tonic && s == stands);
        let kept = stood.then(|| self.inherited(pending, h, (key.tonic, stands))).flatten();
        if kept.is_some() {
            return kept;
        }
        let confirmed = || match self.inherited(pending, h, (key.tonic, Stands::AtCadence)) {
            Some(Came::AtCadence(cadence)) => Came::Confirmed(slice, Some(cadence)),
            _ => Came::Confirmed(slice, None),
        };
        let of_event = |heard: &KeyHeard| match (heard.event, stands) {
            (KeyEvent::Sign(_), Stands::Local) => Some(Came::Signed(*heard)),
            (KeyEvent::Cadence, Stands::AtCadence) => Some(Came::AtCadence(*heard)),
            (KeyEvent::Settle(way), Stands::Established) => Some(Came::Settled(slice, way, Some(*heard))),
            (KeyEvent::Confirmed, Stands::Established) => Some(confirmed()),
            _ => None,
        };
        let events = self.events(h).iter().filter(|heard| heard.key.tonic == key.tonic);
        let came = Came::told(events.filter_map(of_event));
        let is_held = stands == Stands::Established;
        came.or_else(|| is_held.then(|| self.heard_by_every(slice, key.tonic)).flatten())
    }

    /// The last event up to a slice by which every interpretation holds the key on a tonic: another key given up for it, or a
    /// sign that settled it.
    fn heard_by_every(&self, slice: usize, tonic: Tpc) -> Option<Came> {
        let given_up = (self.given_up.iter()).filter(|g| g.at <= slice && g.to.tonic == tonic);
        let settled = (self.settled.iter()).filter(|s| s.0 <= slice && s.1.tonic == tonic);
        let (given_up, settled) = (given_up.max_by_key(|g| g.at), settled.max_by_key(|s| s.0));
        match (given_up, settled) {
            (Some(given_up), settled) if settled.is_none_or(|s| s.0 <= given_up.at) => {
                Some(Came::TookOver(*given_up))
            }
            (_, settled) => settled.map(|&(at, _, way, heard)| Came::Settled(at, way, heard)),
        }
    }

    fn inherited(
        &self,
        pending: &Pending,
        h: &PendingKeyHypothesis,
        (tonic, stands): (Tpc, Stands),
    ) -> Option<Came> {
        let from = std::iter::once(h.parent).chain(opening_merged(pending, h).iter().copied());
        let stood = from.flat_map(|id| self.stored(id));
        Came::told(stood.filter(|s| s.key.tonic == tonic && s.stands == stands).filter_map(|s| s.came))
    }
}

/// Each key in force with how it stands.
pub fn standing(play: &KeyPlay) -> impl Iterator<Item = (Key, Stands)> + '_ {
    let established = if play.opening { Stands::Opening } else { Stands::Established };
    let at_cadence = play.in_play().filter(|_| play.cadence_open).map(|key| (key, Stands::AtCadence));
    std::iter::once((play.established, established))
        .chain(play.locals.keys().map(|key| (key, Stands::Local)))
        .chain(at_cadence)
}
