//! The keys a listener holds in play, told apart from how one interpretation names its chords: the key held, and
//! another key in play as a local tonic while no cadence has confirmed it (docs/design/listener-state.md, "Another
//! key in play").
//!
//! A history that hears a span as a modulation to X and one that hears it as a tonicization of X within K name its
//! chords differently, but both hold "a local tonic X, heard within K" (Kostka, Payne and Almén 2023, p. 298:
//! whether such a span modulates or tonicizes is left to the listener). So the keys in play are derived from the
//! chords and notes alone, by the events of `rules::key::in_play`: a sign brings X in, a cadence in X confirms it
//! and drops K once a new group is heard to begin after its arrival, and X's span ends where the music goes on in
//! K, or, where an applied chord brought X in, at a chord after its resolution that is not X's own. A sign of a third
//! key replaces X. Histories that differ only in their local tonic may hold the local tonics
//! possible as one set (`Locals`, decision 18), each possibility following these events on its own. Nothing else
//! ends a key in play: no source gives a time after which it lapses (decision 3).
//!
//! Before any key is established, the key a history holds is its opening reading, one of the keys whose scale holds
//! the notes so far (Temperley 2001, pp. 169, 181), until a sign of it settles it: its tonic after its dominant.

pub mod by_all;
pub mod change;
pub mod one;

use super::key_set::KeySet;
use crate::engine::model::KeySegment;
use crate::rules::key::given_up::KeysLeft;
use crate::rules::key::in_play::{GoesOn, Heard, Lead, Signed, goes_on_in};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::Key;
use change::{Change, Changes};
use one::One;
use std::ops::Deref;

/// The keys in play for a listener at a moment. They can be read as `Keys` everywhere, and changed only here: by what a
/// slice does to them (`KeysNow::hear`), by what every history hears at once (`by_all::HeardByAll`), and where histories
/// are held as one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyPlay(Keys);

impl Deref for KeyPlay {
    type Target = Keys;

    fn deref(&self) -> &Keys {
        &self.0
    }
}

/// What `KeyPlay` holds: the key established, and the local tonics held possible beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Keys {
    /// The key established, or the opening reading while `opening` holds.
    pub established: Key,
    /// The other keys possibly in play as a local tonic, unconfirmed, each with how far the music has gone past the
    /// applied chord that brought it in; or no local tonic.
    pub locals: Locals,
    /// Whether the key established is still an opening reading that no sign has settled.
    pub opening: bool,
    /// Whether a cadence in the key in play has arrived and whether it ends a group is not yet heard: the
    /// question of "I–V–I as a cadence or a prolonged tonic" held open (docs/design/listener-state.md,
    /// decision 15), with the key established still held as the key a return goes back to. Only one local tonic
    /// is held while it is open.
    pub cadence_open: bool,
    /// What the chord heard last leads to as a dominant. It follows from the chord, so it keeps no two
    /// listeners apart who hear the same chord.
    pub lead: Option<Lead>,
    /// The keys that no history holds any longer and that may come back, the same for every history
    /// (`search::listener::given_up`): a chord of one of them that the key established lacks brings it back as a local
    /// tonic.
    pub given_up: KeySet,
}

/// The local tonics a listener holds possible within the key established (docs/design/listener-state.md, decision
/// 18): each a key with how far the music has gone past the applied chord that brought it in, or no local tonic.
/// One history holds one of them; histories that otherwise leave the same state hold them as one set (`search::listener::merge`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Locals {
    /// Whether no local tonic is one of the possibilities.
    none: bool,
    /// The keys possible, for each stage of `Tonicized`, in `STAGES` order.
    keys: [KeySet; 4],
}

const STAGES: [Tonicized; 4] =
    [Tonicized::No, Tonicized::AtApplied, Tonicized::AtResolution, Tonicized::AtSixFour];

impl Locals {
    /// No local tonic.
    pub fn none() -> Locals {
        Locals { none: true, keys: Default::default() }
    }

    /// One possibility: the local tonic, or none, and how far the music has gone past its applied chord.
    pub fn one(local: Option<Key>, tonicized: Tonicized) -> Locals {
        let Some(key) = local else { return Locals::none() };
        let mut keys = [KeySet::default(); 4];
        keys[tonicized as usize] = KeySet::one(key);
        Locals { none: false, keys }
    }

    /// Every possibility, a local tonic or none, with how far the music has gone past its applied chord.
    pub fn each(self) -> impl Iterator<Item = (Option<Key>, Tonicized)> {
        let none = self.none.then_some((None, Tonicized::No));
        let keys = STAGES
            .into_iter()
            .flat_map(move |stage| self.keys[stage as usize].iter().map(move |key| (Some(key), stage)));
        none.into_iter().chain(keys)
    }

    /// The keys possible, each once.
    pub fn keys(self) -> impl Iterator<Item = Key> {
        self.keys.into_iter().fold(KeySet::default(), KeySet::union).iter()
    }

    /// The possibilities of either.
    pub fn union(self, other: Locals) -> Locals {
        let keys = [0, 1, 2, 3].map(|i| self.keys[i].union(other.keys[i]));
        Locals { none: self.none || other.none, keys }
    }

    /// Whether a key on the tonic is possible.
    pub fn has_tonic(self, tonic: crate::pitch::Tpc) -> bool {
        self.keys().any(|key| key.tonic == tonic)
    }

    /// Whether no local tonic is possible.
    pub fn may_be_none(self) -> bool {
        self.none
    }

    /// The local tonic where it is the only possibility; none where there are several or no local tonic is one.
    pub fn only(self) -> Option<Key> {
        let mut keys = self.keys();
        let first = keys.next()?;
        (keys.next().is_none() && !self.none).then_some(first)
    }
}

/// How far the music has gone past the applied chord that brought the key in play in. An applied chord
/// tonicizes "the chord being tonicized" (Kostka, Payne and Almén 2023, p. 256), which is still "heard in relation
/// to the home tonic" (Caplin 2024, p. 121, note 198): its local tonic lasts through the applied chord and the chord
/// it resolves to, its goal or, in a deceptive resolution, a chord named in relation to the goal (KPA p. 286), and past
/// them while the chords are its own, an extended tonicization (`rules::key::in_play::is_own_chord`). A
/// dominant foreign to the key held whose goal the key held does not name alone is an applied chord too, and its
/// goal, heard after it, brings the goal's key in at its resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Tonicized {
    /// The key in play came in by another sign, or no key is in play.
    No,
    /// The applied chord, or the dominant after a tonic six-four, still sounds.
    AtApplied,
    /// The chord after the applied chord sounds, or a later one, each of the key's own.
    AtResolution,
    /// The tonic six-four that brought the key in still sounds; the dominant it delays comes next and stands, with
    /// it, as the key's applied dominant: "the cadential I64 stands for the V that it is delaying" (Kostka, Payne
    /// and Almén 2023, p. 286).
    AtSixFour,
}

/// The keys in play at a slice of a chord, with the dominant heard before the chord while the chord may still be
/// its goal: an expectation open, "a dominant whose goal has not yet been heard" (docs/design/listener-state.md).
/// The keys in play at the next slice of the same chord follow from these and the notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeysNow {
    pub play: KeyPlay,
    pub awaited: Option<Lead>,
}

impl KeysNow {
    /// The keys in play as a chord opens after a chord heard with `play`: the dominant awaited is what that chord
    /// leads to, where the new chord may be its goal.
    pub fn opening(play: KeyPlay, chord: Chord) -> KeysNow {
        let awaited = play.lead.filter(|lead| may_be_goal(lead, chord));
        let awaited = awaited.map(|lead| lead.awaited(play.established, play.opening));
        KeysNow { play, awaited }
    }

    /// Returns the keys in play once `segment` is heard as far as it has reached, after these at the slice before,
    /// within the same chord or as it opens.
    pub fn after(self, segment: &KeySegment, slices: &[Slice]) -> KeysNow {
        self.hear::<()>(segment, slices).0
    }

    /// Returns what `after` returns, with what the slice did to each possibility and why. The search calls it without
    /// keeping the changes, and an account of the search calls it again to read them (`engine::key::account`).
    pub fn hear<C: Changes>(self, segment: &KeySegment, slices: &[Slice]) -> (KeysNow, Heeded<C>) {
        let (play, heeded) = KeyPlay(Keys { lead: self.awaited, ..*self.play }).hear(segment, slices);
        (KeysNow { play, awaited: self.awaited }, heeded)
    }
}

/// What a slice did to the keys in play: the changes of each possibility, and those of the possibilities together.
#[derive(Clone, Debug)]
pub struct Heeded<C> {
    /// Each possibility before the slice, as the slice leaves it, with its changes; only the one that a sign settles, where
    /// one does.
    pub each: Vec<(One, One, C)>,
    /// The local tonics that stay possible in major where their tonic triad turned them to minor, each as the possibility
    /// at the place given among `each` held it.
    pub kept_major: Vec<(usize, Key, Tonicized)>,
    /// The keys brought back (`KeyPlay::brought_back`), each by a change that brings it in.
    pub brought_back: Vec<Change>,
}

/// Reports whether the chord may be the goal of the dominant before it: a major or minor triad on the tonic the
/// dominant leads to. Only such a chord completes the events that read a dominant (`rules::key::in_play`).
fn may_be_goal(lead: &Lead, chord: Chord) -> bool {
    lead.goal == chord.root && matches!(chord.quality, Quality::Major | Quality::Minor)
}

impl KeyPlay {
    /// The keys in play before the first chord of a history whose opening reading is `key`.
    pub fn opening(key: Key) -> KeyPlay {
        KeyPlay(Keys {
            established: key,
            locals: Locals::none(),
            opening: true,
            cadence_open: false,
            lead: None,
            given_up: KeySet::default(),
        })
    }

    /// The keys in play for a listener taken to hold a key established and no other.
    pub fn established(key: Key) -> KeyPlay {
        KeyPlay(Keys { opening: false, ..*KeyPlay::opening(key) })
    }

    /// The same keys with other local tonics: those of histories held as one, or none, to compare the rest.
    pub fn with_locals(self, locals: Locals) -> KeyPlay {
        KeyPlay(Keys { locals, ..self.0 })
    }

    /// The same keys with no cadence open, to compare the rest.
    pub fn without_open_cadence(self) -> KeyPlay {
        KeyPlay(Keys { cadence_open: false, ..self.0 })
    }

    /// The local tonic where it is the only possibility, as a single history holds it.
    pub fn in_play(&self) -> Option<Key> {
        self.locals.only()
    }

    /// Returns the keys in play once `segment` is heard: those its events leave (`after_events`), and those given up
    /// before that it brings back (`brought_back`).
    pub fn after(self, segment: &KeySegment, slices: &[Slice]) -> KeyPlay {
        self.hear::<()>(segment, slices).0
    }

    fn hear<C: Changes>(self, segment: &KeySegment, slices: &[Slice]) -> (KeyPlay, Heeded<C>) {
        let (play, mut heeded) = self.after_events(segment, slices);
        let play = KeyPlay(Keys { given_up: self.given_up, ..play.0 });
        heeded.brought_back = play.brought_back(self.lead, segment, slices);
        let bring = |locals: Locals, change: &Change| match change {
            Change::ComesIn { key, .. } => locals.union(Locals::one(Some(*key), Tonicized::AtApplied)),
            _ => locals,
        };
        let locals = heeded.brought_back.iter().fold(play.locals, bring);
        (play.with_locals(locals), heeded)
    }

    /// Returns the changes that bring in the keys given up, where the chord heard after the dominant `lead` brings one back,
    /// each as an applied chord's goal is held: a chord that such a key has and the key established lacks, its foreign notes
    /// sounding, as "the seventh added to the B♭ harmony" marks the return to E♭ (Caplin 2024, p. 121). None is brought back
    /// at the opening, or while a cadence in the local tonic is open, which is then the only one held.
    fn brought_back(&self, lead: Option<Lead>, segment: &KeySegment, slices: &[Slice]) -> Vec<Change> {
        if self.given_up.is_empty() || self.opening || self.cadence_open {
            return Vec::new();
        }
        let heard = heard_of(segment, slices);
        let is_in_play = |key: Key| key.tonic == self.established.tonic || self.locals.has_tonic(key.tonic);
        let returns = |key: Key| -> Option<GoesOn> { goes_on_in(key, self.established, lead, &heard) };
        let away = self.given_up.iter().filter(|&key| !is_in_play(key));
        let back = away.filter_map(|key| Some((key, Signed::Return(returns(key)?))));
        back.map(|(key, by)| Change::ComesIn { key, by, beside: self.established, instead_of: None })
            .collect()
    }

    /// Returns the keys in play once every history has given up the keys that the music left: the key it went on in is
    /// established where one of them was.
    pub fn giving_up(self, given_up: &KeysLeft) -> KeyPlay {
        let (keys, to) = (given_up.keys(), given_up.to());
        if self.opening || !keys.iter().any(|key| key == self.established) {
            return self;
        }
        let locals = if self.locals.has_tonic(to.tonic) { Locals::none() } else { self.locals };
        KeyPlay(Keys { established: to, locals, cadence_open: false, ..self.0 })
    }

    /// Returns the keys in play once every history has heard a sign settle the opening reading on the key established.
    pub fn settled_with_all(self) -> KeyPlay {
        KeyPlay(Keys { opening: false, ..self.0 })
    }

    /// Returns the keys in play with the keys that every history has given up and that may come back.
    pub fn may_return_to(self, given_up: KeySet) -> KeyPlay {
        KeyPlay(Keys { given_up, ..self.0 })
    }

    /// Returns the keys in play once the events of `segment` are heard: those each possibility leaves (`One::after`), held as
    /// one set. A cadence in one of the local tonics settles it, and only that one is held on: for a listener who held
    /// another, the cadence in a third key ends the other's span (docs/design/listener-state.md, "Another key in
    /// play"). A major local tonic whose tonic triad sounds in minor stays possible in major too (`kept_major`).
    fn after_events<C: Changes>(self, segment: &KeySegment, slices: &[Slice]) -> (KeyPlay, Heeded<C>) {
        let hear = |one: One| {
            let mut changes = C::default();
            let after = one.after(segment, slices, &mut changes);
            (one, after, changes)
        };
        let mut each: Vec<(One, One, C)> = One::each_of(&self).map(hear).collect();
        let settles = |(before, after, _): &(One, One, C)| {
            (after.is_cadence_open() && !before.is_cadence_open())
                || after.established() != before.established()
        };
        if let Some(settled) = each.iter().position(settles) {
            each = vec![each.swap_remove(settled)];
            let heeded = Heeded { each, kept_major: Vec::new(), brought_back: Vec::new() };
            return (KeyPlay::of(&heeded.each[0].1), heeded);
        }
        let mut play = KeyPlay::of(&each[0].1).0;
        for (_, one, _) in &each[1..] {
            let one = KeyPlay::of(one);
            play.locals = play.locals.union(one.locals);
            play.opening &= one.opening;
            play.cadence_open &= one.cadence_open;
        }
        let mut kept_major = Vec::new();
        if !play.cadence_open {
            for (place, (before, after, _)) in each.iter().enumerate() {
                if let Some((key, stage)) = after.kept_major(before.local().map(|(key, _)| key)) {
                    play.locals = play.locals.union(Locals::one(Some(key), stage));
                    kept_major.push((place, key, stage));
                }
            }
        }
        (KeyPlay(play), Heeded { each, kept_major, brought_back: Vec::new() })
    }

    /// The keys in play for a listener who holds one possibility.
    fn of(one: &One) -> KeyPlay {
        let (in_play, tonicized) =
            one.local().map_or((None, Tonicized::No), |(key, stage)| (Some(key), stage));
        KeyPlay(Keys {
            established: one.established(),
            locals: Locals::one(in_play, tonicized),
            opening: one.is_opening(),
            cadence_open: one.is_cadence_open(),
            lead: one.lead(),
            given_up: KeySet::default(),
        })
    }

    /// Returns the keys in play once slice `at` of the chord that begins on `chord_start` is heard, for each
    /// possibility (`One::settle`).
    pub fn settle(self, slices: &[Slice], at: usize, chord_start: usize) -> KeyPlay {
        let mut each =
            One::each_of(&self).map(|one| KeyPlay::of(&one.settle(slices, at, chord_start, &mut ())));
        let first = each.next().unwrap_or(self);
        let play = each.fold(first, |play, other| play.with_locals(play.locals.union(other.locals)));
        play.may_return_to(self.given_up)
    }

    /// Reports whether the key's tonic is the tonic of a key in play.
    pub fn holds(&self, key: Key) -> bool {
        self.established.tonic == key.tonic || self.locals.has_tonic(key.tonic)
    }
}

/// Returns the segment's chord as heard at the slice it has reached, with the members heard so far.
fn heard_of<'a>(segment: &KeySegment, slices: &'a [Slice]) -> Heard<'a> {
    let (chord, members, bass) = (segment.heard.chord, segment.heard.members_heard, segment.heard.bass_tpc());
    Heard { chord, members, bass, slices, index: slice_reached(segment, slices) }
}

/// Returns the slice the segment has reached: the last slice that begins within it.
fn slice_reached(segment: &KeySegment, slices: &[Slice]) -> usize {
    let start = segment.heard.start as usize;
    let Some(first) = slices.get(start) else { return start };
    let end = first.start + segment.heard.duration;
    let reached = slices[start..].partition_point(|slice| slice.start < end - 1e-6);
    start + reached.saturating_sub(1)
}
