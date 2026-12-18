//! The keys a listener holds in play, told apart from how one interpretation names its chords: the key held, and
//! another key in play as a local tonic while no cadence has confirmed it (docs/design/listener-state.md, "Another
//! key in play").
//!
//! A history that hears a span as a modulation to X and one that hears it as a tonicization of X within K name its
//! chords differently, but both hold "a local tonic X, heard within K" (Kostka, Payne and Almén 2023, p. 298:
//! whether such a span modulates or tonicizes is left to the listener). So the keys in play are derived from the
//! chords and notes alone, by the events of `rules::key::in_play`: a sign brings X in, a cadence in X confirms it
//! and drops K once a new group is heard to begin after its arrival, and X's span ends where the music goes on in
//! K. A sign of a third key replaces X. Histories that differ only in their local tonic may hold the local tonics
//! possible as one set (`Locals`, decision 18), each possibility following these events on its own. Nothing else
//! ends a key in play: no source gives a time after which it lapses (decision 3).
//!
//! Before any key is established, the key a history holds is its opening reading, one of the keys whose scale holds
//! the notes so far (Temperley 2001, pp. 169, 181), until a sign of it settles it: its tonic after its dominant.

use crate::engine::model::KeySegment;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::listener::trace::{self, Settle};
use crate::rules::key::group_boundary::begins_group;
use crate::rules::key::in_play::{
    Heard, Lead, Sign, cadence, goes_on_in, is_local_tonic, is_tonic_triad, lead_of, picardy_over,
    settle_mode, sign_of_new_key, triad_mode,
};
use crate::rules::key::opening::{holds_notes_so_far, states_tonic};
use crate::rules::key::sign::{has_accidental_ahead, sounds_foreign_members};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, Mode};

/// The keys in play for a listener at a moment: the key established, and the local tonics held possible beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyPlay {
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
    /// Whether the opening reading is the key of the piece's first chord, its tonic triad, held as a key held
    /// beside the other opening readings (`Alternative::FirstChordKey`, on trial).
    pub first: bool,
}

/// The local tonics a listener holds possible within the key established (docs/design/listener-state.md, decision
/// 18): each a key with how far the music has gone past the applied chord that brought it in, or no local tonic.
/// One history holds one of them; with `Config::listener_key_set`, histories that otherwise leave the same state
/// hold them as one set (`search::listener::merge`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Locals {
    /// Whether no local tonic is one of the possibilities.
    none: bool,
    /// The keys possible, one bit per key (`bit`), for each stage of `Tonicized`, in `STAGES` order.
    keys: [u128; 6],
}

const STAGES: [Tonicized; 6] = [
    Tonicized::No,
    Tonicized::AtApplied,
    Tonicized::AtResolution,
    Tonicized::AtSixFour,
    Tonicized::AtTonic,
    Tonicized::AtPreDominant,
];

/// The lowest tonic a local key may have on the line of fifths; the keys reach 64 fifths above it.
const LOWEST_TONIC: i32 = -32;

fn bit(key: Key) -> u128 {
    let offset = key.tonic - LOWEST_TONIC;
    assert!((0..64).contains(&offset), "local tonic {} out of range", key.name());
    1 << (offset * 2 + i32::from(key.mode == Mode::Minor))
}

fn key_of(index: u32) -> Key {
    let mode = if index % 2 == 1 { Mode::Minor } else { Mode::Major };
    Key::new(index as i32 / 2 + LOWEST_TONIC, mode)
}

/// The indices of the bits set in a mask, lowest first.
fn set_bits(mut mask: u128) -> impl Iterator<Item = u32> {
    std::iter::from_fn(move || {
        let index = (mask != 0).then(|| mask.trailing_zeros())?;
        mask &= mask - 1;
        Some(index)
    })
}

impl Locals {
    /// No local tonic.
    pub fn none() -> Locals {
        Locals { none: true, keys: [0; 6] }
    }

    /// One possibility: the local tonic, or none, and how far the music has gone past its applied chord.
    pub fn one(local: Option<Key>, tonicized: Tonicized) -> Locals {
        let Some(key) = local else { return Locals::none() };
        let mut keys = [0; 6];
        keys[tonicized as usize] = bit(key);
        Locals { none: false, keys }
    }

    /// Every possibility, a local tonic or none, with how far the music has gone past its applied chord.
    pub fn each(self) -> impl Iterator<Item = (Option<Key>, Tonicized)> {
        let none = self.none.then_some((None, Tonicized::No));
        let keys = STAGES.into_iter().flat_map(move |stage| {
            let mask = self.keys[stage as usize];
            set_bits(mask).map(move |i| (Some(key_of(i)), stage))
        });
        none.into_iter().chain(keys)
    }

    /// The keys possible, each once.
    pub fn keys(self) -> impl Iterator<Item = Key> {
        let mask = self.keys.iter().fold(0, |mask, keys| mask | keys);
        set_bits(mask).map(key_of)
    }

    /// The possibilities of either.
    pub fn union(self, other: Locals) -> Locals {
        let keys = [0, 1, 2, 3, 4, 5].map(|i| self.keys[i] | other.keys[i]);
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

/// The keys in play for a listener who holds one local tonic possible, or none: what the events of
/// `rules::key::in_play` read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct One {
    /// The key established, or the opening reading while `opening` holds.
    established: Key,
    /// Another key in play as a local tonic, unconfirmed.
    in_play: Option<Key>,
    /// Whether the key established is still an opening reading that no sign has settled.
    opening: bool,
    /// Whether a cadence in the key in play has arrived and whether it ends a group is not yet heard: the
    /// question of "I–V–I as a cadence or a prolonged tonic" held open (docs/design/listener-state.md,
    /// decision 15), with the key established still held as the key a return goes back to.
    cadence_open: bool,
    /// What the chord heard last leads to as a dominant. It follows from the chord, so it keeps no two
    /// listeners apart who hear the same chord.
    lead: Option<Lead>,
    /// Where an applied chord brought the key in play in, how far the music has gone past it.
    tonicized: Tonicized,
}

/// How far the music has gone past the applied chord that brought the key in play in. An applied chord
/// tonicizes "the chord being tonicized" (Kostka, Payne and Almén 2023, p. 256), which is still "heard in relation
/// to the home tonic" (Caplin 2024, p. 121, note 198): its local tonic lasts through the applied chord and the chord
/// it resolves to, its goal or, in a deceptive resolution, a chord named in relation to the goal (KPA p. 286). A
/// dominant foreign to the key held whose goal the key held does not name alone is an applied chord too, and its
/// goal, heard after it, brings the goal's key in at its resolution.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tonicized {
    /// The key in play came in by another sign, or no key is in play.
    No,
    /// The applied chord, or the dominant after a tonic six-four, still sounds.
    AtApplied,
    /// The chord after the applied chord sounds.
    AtResolution,
    /// The tonic six-four that brought the key in still sounds; the dominant it delays comes next and stands, with
    /// it, as the key's applied dominant: "the cadential I64 stands for the V that it is delaying" (Kostka, Payne
    /// and Almén 2023, p. 286).
    AtSixFour,
    /// The key's tonic triad sounds as the chord after its applied chord, so that a pre-dominant of the key after it
    /// opens a cadential progression in the key (`Alternative::LocalCadenceUnderWay`); otherwise as `AtResolution`.
    AtTonic,
    /// A pre-dominant of the key sounds after its tonic triad: a cadential progression in the key is under way, and
    /// the key stays in play through its dominant (`Alternative::LocalCadenceUnderWay`).
    AtPreDominant,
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
        let keep_all = is_on(Alternative::AwaitedWhole);
        let awaited = awaited.map(|lead| match keep_all {
            true => Lead { diatonic: lead.awaited(play.established, play.opening).diatonic, ..lead },
            false => lead.awaited(play.established, play.opening),
        });
        KeysNow { play, awaited }
    }

    /// Returns the keys in play once `segment` is heard as far as it has reached, after these at the slice before,
    /// within the same chord or as it opens.
    pub fn after(self, segment: &KeySegment, slices: &[Slice]) -> KeysNow {
        let play = KeyPlay { lead: self.awaited, ..self.play }.after(segment, slices);
        KeysNow { play, awaited: self.awaited }
    }
}

/// Reports whether the chord may be the goal of the dominant before it: a major or minor triad on the tonic the
/// dominant leads to. Only such a chord completes the events that read a dominant (`rules::key::in_play`).
fn may_be_goal(lead: &Lead, chord: Chord) -> bool {
    lead.goal == chord.root && matches!(chord.quality, Quality::Major | Quality::Minor)
}

impl KeyPlay {
    /// The keys in play before the first chord of a history whose opening reading is `key`.
    pub fn opening(key: Key) -> KeyPlay {
        KeyPlay {
            established: key,
            locals: Locals::none(),
            opening: true,
            cadence_open: false,
            lead: None,
            first: false,
        }
    }

    /// The keys in play before the first chord of a history whose opening reading is `key`, where the trial of
    /// decision 4's revision holds the key of the first chord, `chord`, beside the other opening readings: "a piece
    /// usually begins on its tonic" (Caplin 2024, p. 7), and "A I–V6 progression, though perhaps favoring the first
    /// chord as tonic because of its primacy, can also be interpreted as IV–I6" (Temperley 2007, p. 127).
    pub fn opening_on(key: Key, chord: Chord) -> KeyPlay {
        let mode = match chord.quality {
            Quality::Major => Some(Mode::Major),
            Quality::Minor => Some(Mode::Minor),
            _ => None,
        };
        let first = is_on(Alternative::FirstChordKey) && chord.root == key.tonic && mode == Some(key.mode);
        KeyPlay { first, ..KeyPlay::opening(key) }
    }

    /// The local tonic where it is the only possibility, as a single history holds it.
    pub fn in_play(&self) -> Option<Key> {
        self.locals.only()
    }

    /// Returns the keys in play once `segment` is heard: those each possibility leaves (`One::after`), held as one
    /// set. A cadence in one of the local tonics settles it, and only that one is held on: for a listener who held
    /// another, the cadence in a third key ends the other's span (docs/design/listener-state.md, "Another key in
    /// play").
    pub fn after(self, segment: &KeySegment, slices: &[Slice]) -> KeyPlay {
        let KeyPlay { established, opening, cadence_open, lead, first, .. } = self;
        let one = |(in_play, tonicized), within| {
            One { established, in_play, opening, cadence_open, lead, tonicized }
                .after(segment, slices, within)
        };
        let within_relative = is_on(Alternative::LocalWithinRelative);
        let within = is_on(Alternative::LocalWithin) || within_relative;
        let after: Vec<One> = self
            .locals
            .each()
            .flat_map(|possible| {
                let replaced = one(possible, false);
                // Only a key area holds a chord tonicized within it: a local tonic that is itself an applied
                // chord's goal is a chord tonicized, not a key (KPA p. 256). With `LocalWithinRelative`, only the
                // relative major of the minor key held, which no accidental brings back once it has gone
                // (decision 8).
                let area = possible.1 == Tonicized::No
                    && possible
                        .0
                        .is_some_and(|local| !within_relative || is_relative_major(local, established));
                let kept = (within && area).then(|| one(possible, true)).filter(|kept| *kept != replaced);
                std::iter::once(replaced).chain(kept)
            })
            .collect();
        let settles = |one: &&One| (one.cadence_open && !cadence_open) || one.established != established;
        if let Some(settled) = after.iter().find(settles) {
            return KeyPlay { first: first && settled.opening, ..settled.play() };
        }
        let mut play = after[0].play();
        for one in &after[1..] {
            play.locals = play.locals.union(one.play().locals);
            play.opening &= one.opening;
            play.cadence_open &= one.cadence_open;
        }
        KeyPlay { first: first && play.opening, ..play }
    }

    /// Returns the keys in play once slice `at` of the chord that begins on `chord_start` is heard, for each
    /// possibility (`One::settle`).
    pub fn settle(self, slices: &[Slice], at: usize, chord_start: usize) -> KeyPlay {
        let KeyPlay { established, opening, cadence_open, lead, first, .. } = self;
        let settled = |(in_play, tonicized)| {
            let one = One { established, in_play, opening, cadence_open, lead, tonicized };
            KeyPlay { first, ..one.settle(slices, at, chord_start).play() }
        };
        let mut each = self.locals.each().map(settled);
        let first = each.next().unwrap_or(self);
        each.fold(first, |play, other| KeyPlay { locals: play.locals.union(other.locals), ..play })
    }

    /// Reports whether the key's tonic is the tonic of a key in play.
    pub fn holds(&self, key: Key) -> bool {
        self.established.tonic == key.tonic || self.locals.has_tonic(key.tonic)
    }
}

impl One {
    fn play(&self) -> KeyPlay {
        let One { established, in_play, opening, cadence_open, lead, tonicized } = *self;
        KeyPlay {
            established,
            locals: Locals::one(in_play, tonicized),
            opening,
            cadence_open,
            lead,
            first: false,
        }
    }
}

impl One {
    /// Returns the keys in play once `segment` is heard.
    ///
    /// The tonic triad of the key in play, in either mode, keeps that key in play and settles its mode: a change
    /// of mode "is no modulation" (Kostka, Payne and Almén 2023, p. 300). A cadence in the key in play counts only
    /// where that key was in play before its tonic arrived: the cadential progression is one "in the key held"
    /// (docs/design/listener-state.md, "A cadence under way"), and the applied dominant that brings a key in with
    /// its tonic tonicizes it, and "a tonicized region does not receive cadential confirmation" (Caplin 2024,
    /// p. 591).
    ///
    /// Such a cadence confirms the key in play only once a new group is heard to begin after its arrival, while
    /// its tonic still sounds or as the next chord begins (`settle`): a cadence "would usually be the final event
    /// in the group" (Caplin 2024, p. 16), and "subphrases frequently end with progressions that could be
    /// cadences" (Kostka, Payne and Almén 2023, p. 151). Until then the key held stays, so that a return to it
    /// may still be heard.
    ///
    /// The events are tested at the slice heard now, with the members of the chord heard so far: where the chord
    /// began is no part of the state (docs/design/listener-state.md, "What a state needs to hold"), so two
    /// listeners who hold the same state hear the next slice alike.
    ///
    /// With `within`, a sign of a key whose tonic triad is diatonic in the local tonic in play leaves that local
    /// tonic in play, the chord it tonicizes heard within it (`Alternative::LocalWithin`); the caller holds this
    /// possibility beside the one in which the sign's key takes its place.
    fn after(self, segment: &KeySegment, slices: &[Slice], within: bool) -> One {
        let (chord, bass, members) =
            (segment.heard.chord, segment.heard.bass_tpc(), segment.heard.members_heard);
        let (start, at) = (segment.heard.start as usize, slice_reached(segment, slices));
        let heard = Heard { chord, members, bass, slices, index: at };
        let before = self.settle(slices, at, start).past_applied(at == start, slices, at, &heard);
        let mut play = One { lead: lead_of(chord, bass, members), ..before };
        let settled = settles(before.lead, &heard, before.established);
        if settled && before.opening {
            trace::settle_way(at, before.established, Settle::TonicAfterDominant);
        }
        play.opening &= !settled;
        let (held, local) = (before.established, before.in_play);
        let own_tonic = local.is_some_and(|local| is_local_tonic(&heard, local));
        // The key on a minor key's lowered seventh is a sign against a minor key heard as a key; an opening reading
        // is only a scale that holds the notes, both forms of its sixth and seventh degrees among them.
        let opening_subtonic = |sign: &(Key, Sign)| before.opening && sign.1 == Sign::Subtonic;
        let sign = sign_of_new_key(held, local, before.lead, &heard)
            .filter(|sign| !own_tonic && !opening_subtonic(sign));
        let sign = match (sign, local) {
            (Some((goal, Sign::Applied)), Some(local)) if keeps_dominant_key(held, local, goal) => {
                Some((local, Sign::Applied))
            }
            _ => sign,
        };
        let sign =
            sign.filter(|&(key, _)| !(within && local.is_some_and(|local| is_within(key, local, held))));
        if let Some((key, sign)) = sign {
            trace::sign((start, at), key, sign, chord);
        }
        if let Some((key, kind @ (Sign::AugmentedSixth | Sign::LoweredSeventh))) = sign
            && crate::engine::search::listener::fires::is_on()
        {
            let name = if kind == Sign::AugmentedSixth { "aug_sixth" } else { "lowered_seventh" };
            crate::engine::search::listener::fires::print(
                name,
                slices[start].start,
                slices[at].start,
                Some(key),
            );
        }
        let kept = local.filter(|&local| own_tonic || !goes_on_in(held, local, before.lead, &heard));
        let local_now = sign.map(|(key, _)| key).or(kept);
        play.in_play = local_now.map(|local| picardy_over(settle_mode(local, &heard), &heard));
        let fired = local_now.map(|local| triad_mode(local, &heard)).filter(|&old| Some(old) != play.in_play);
        print_picardy(fired, play.in_play, (slices, start, at));
        let lapses = !is_on(Alternative::LocalUntilReturn);
        play.tonicized = match sign {
            Some((_, Sign::Applied)) if lapses => Tonicized::AtApplied,
            Some((_, Sign::TonicSixFour)) if lapses && !is_on(Alternative::SixFourLasts) => {
                Tonicized::AtSixFour
            }
            Some((key, Sign::TonicAfterDominant)) if lapses && !is_relative_major(key, held) => {
                Tonicized::AtResolution
            }
            Some((_, Sign::Subtonic)) if lapses => Tonicized::AtResolution,
            Some((_, Sign::AugmentedSixth)) if lapses => Tonicized::AtApplied,
            Some((_, Sign::LoweredSeventh)) if lapses => Tonicized::AtApplied,
            Some(_) => Tonicized::No,
            None if kept.is_some() => before.tonicized,
            None => Tonicized::No,
        };
        let at_tonic = play.tonicized == Tonicized::AtResolution
            && is_on(Alternative::LocalCadenceUnderWay)
            && play.in_play.is_some_and(|local| is_local_tonic(&heard, local));
        if at_tonic {
            play.tonicized = Tonicized::AtTonic;
        }
        play.cadence_open &=
            play.in_play.is_some_and(|now| local.is_some_and(|local| local.tonic == now.tonic));
        let cadence = cadence(before.lead, &heard).filter(|&key| {
            let stated = !before.opening || states_tonic(chord, &slices[at], true);
            print_unstated(!stated, key, (slices, start, at));
            stated
        });
        match cadence {
            Some(key)
                if let Some(local) = local.filter(|local| local.tonic == key.tonic)
                    && before.opening =>
            {
                print_settled_on_local((held, local), (slices, start, at));
                trace::settle_way(at, local, Settle::CadenceInLocal);
                One {
                    established: settle_mode(local, &heard),
                    in_play: None,
                    cadence_open: false,
                    opening: false,
                    tonicized: Tonicized::No,
                    ..play
                }
            }
            Some(key) if let Some(local) = local.filter(|local| local.tonic == key.tonic) => {
                let open = One {
                    in_play: Some(settle_mode(local, &heard)).inspect(|&now| {
                        print_picardy(Some(key).filter(|&old| old != now), Some(now), (slices, start, at))
                    }),
                    cadence_open: true,
                    opening: false,
                    ..play
                };
                match is_on(Alternative::ConfirmAtArrival) {
                    true => open.confirmed(),
                    false => open,
                }
            }
            Some(key) if key.tonic == held.tonic && before.opening && is_ambiguous(before.lead, &heard) => {
                print_ambiguous(key, (slices, start, at));
                play
            }
            Some(key) if key.tonic == held.tonic => {
                if before.opening {
                    trace::settle_way(at, held, Settle::Cadence);
                }
                One { in_play: None, cadence_open: false, opening: false, tonicized: Tonicized::No, ..play }
            }
            _ => play,
        }
    }

    /// Returns the keys in play once slice `at` of the chord that begins on `chord_start` is heard, where a cadence
    /// is open: the key in play confirmed where a new group begins at `at`, unless a note of the key held that the
    /// key in play lacks sounds within the look-ahead; and the cadence no longer open where the next chord begins
    /// without a new group, its arrival heard as no group's end.
    ///
    /// Upon hearing the immediate return to the home key after a cadence in the dominant's key, "we can readily
    /// reinterpret" its tonic as the home key's dominant (Caplin 2024, p. 121), the return marked by "the seventh
    /// added to the B♭ harmony": the cadence then confirms nothing, and the chord of the key held ends the span.
    fn settle(self, slices: &[Slice], at: usize, chord_start: usize) -> One {
        match self.in_play {
            Some(local) if self.cadence_open && begins_group(slices, at) => {
                if has_accidental_ahead(local, self.established, slices, at) {
                    One { cadence_open: false, ..self }
                } else {
                    trace::confirmed(at, local);
                    self.confirmed()
                }
            }
            _ if at == chord_start => One { cadence_open: false, ..self },
            _ => self,
        }
    }

    /// Returns the keys in play as a chord begins, where `begins`, after an applied chord: the chord after it is
    /// its resolution, and the local tonic it brought in lapses as the chord after that begins, unless a cadence in
    /// that key is open. After a tonic six-four the chord after it is the dominant it delays, heard as the applied
    /// chord. A further sign of the key brings it in again (`rules::key::in_play`).
    ///
    /// The dominant's key stays in play past that point while the last form of the key held's fourth degree heard is
    /// the raised one: "the consistent use of accidentals that distinguish the second key from the first key" is
    /// among what may convince a listener of a modulation (Kostka, Payne and Almén 2023, p. 299). The trial of
    /// decision 17's alternative (`Alternative::DominantKeyLapses`) lets it lapse as any local tonic does.
    ///
    /// With `Alternative::LocalCadenceUnderWay`, a pre-dominant of the local tonic after its tonic triad keeps it in
    /// play: a cadential progression in it is under way, which goes on through further pre-dominants, its cadential
    /// six-four and its dominant, heard as the applied chord again.
    fn past_applied(self, begins: bool, slices: &[Slice], at: usize, heard: &Heard) -> One {
        if !begins || self.cadence_open {
            return self;
        }
        let stays = self.tonicized == Tonicized::AtResolution
            && self.in_play.is_some_and(|local| is_dominant_key(local, self.established))
            && raised_fourth_last(self.established, slices, at);
        if stays {
            return self;
        }
        match self.tonicized {
            Tonicized::No => self,
            Tonicized::AtSixFour => One { tonicized: Tonicized::AtApplied, ..self },
            Tonicized::AtApplied => One { tonicized: Tonicized::AtResolution, ..self },
            Tonicized::AtResolution => One { in_play: None, tonicized: Tonicized::No, ..self },
            Tonicized::AtTonic | Tonicized::AtPreDominant => {
                let under_way = is_on(Alternative::LocalCadenceUnderWay);
                let step = self
                    .in_play
                    .filter(|_| under_way)
                    .and_then(|local| cadence_step(self.tonicized, local, self.established, heard));
                match step {
                    Some(tonicized) => One { tonicized, ..self },
                    None => One { in_play: None, tonicized: Tonicized::No, ..self },
                }
            }
        }
    }

    /// Returns the keys in play once a cadence confirms the key in play: the key before is dropped, unless the
    /// trial of decision 7's alternative keeps it until the key in play's span ends.
    fn confirmed(self) -> One {
        match (self.in_play, is_on(Alternative::KeepKeyBefore)) {
            (Some(local), false) => One {
                established: local,
                in_play: None,
                cadence_open: false,
                tonicized: Tonicized::No,
                ..self
            },
            _ => One { cadence_open: false, ..self },
        }
    }
}

/// Prints where a minor key in play is kept minor at its major tonic triad, or turned major after it
/// (`rules::key::in_play::picardy_over`), against the mode its tonic triad alone would settle: both keys, the one
/// the alternative holds and the one held now (`engine::search::listener::fires`).
fn print_picardy(old: Option<Key>, now: Option<Key>, (slices, start, at): (&[Slice], usize, usize)) {
    use crate::engine::search::listener::fires;
    let (Some(old), Some(now)) = (old, now) else { return };
    if fires::is_on() {
        let (start, at) = (slices[start].start, slices[at].start);
        fires::print("picardy", start, at, Some(old));
        fires::print("picardy", start, at, Some(now));
    }
}

/// Reports whether the key in play is the dominant's key of the key held and an applied chord's goal is its
/// dominant: "a cadential I64–V or V/V in the new key" is among the signs of a modulation (Kostka, Payne and
/// Almén 2023, p. 299), so V/V in the dominant's key keeps that key in play, not only its dominant chord.
fn keeps_dominant_key(held: Key, local: Key, goal: Key) -> bool {
    is_dominant_key(local, held) && goal.tonic == local.tonic + 1
}

/// Reports whether the key is the dominant's key of the key held, unless the trial of decision 17's alternative
/// lets the dominant's key lapse as any local tonic does.
fn is_dominant_key(key: Key, held: Key) -> bool {
    !is_on(Alternative::DominantKeyLapses) && key.tonic == held.tonic + 1
}

/// Reports whether the last form of the key's fourth degree heard up to slice `at` is the raised one, the
/// accidental that distinguishes its dominant's key from it.
fn raised_fourth_last(key: Key, slices: &[Slice], at: usize) -> bool {
    let (raised, own) = (key.tonic + 6, key.tonic - 1);
    let form = slices[..=at.min(slices.len().saturating_sub(1))].iter().rev().find_map(|slice| {
        let has = |tpc| slice.notes.iter().any(|note| note.tpc == tpc);
        match (has(own), has(raised)) {
            (true, _) => Some(false),
            (false, true) => Some(true),
            _ => None,
        }
    });
    form == Some(true)
}

/// Returns how far a cadential progression in the local tonic has gone as the chord `heard` begins, after the
/// stage `stage` (`AtTonic` or `AtPreDominant`): a pre-dominant of it that the key held `held` lacks, its notes
/// foreign to the key held sounding, keeps it under way, and after a pre-dominant the key's cadential six-four or
/// dominant stands as its applied chord; any other chord ends it. A pre-dominant the key held has too is as well
/// heard going on in the key held: IV of the dominant's key is the key held's tonic. "The cadential
/// progression ... begins with an initial tonic, ... moves to a pre-dominant, and then to the dominant" (Caplin
/// 2024, p. 23).
fn cadence_step(stage: Tonicized, local: Key, held: Key, heard: &Heard) -> Option<Tonicized> {
    let (chord, bass) = (heard.chord, heard.bass);
    let foreign = !is_diatonic(chord, held) && sounds_foreign_members(chord, held, heard.slices, heard.index);
    if is_pre_dominant(chord, local) && foreign {
        return Some(Tonicized::AtPreDominant);
    }
    if stage != Tonicized::AtPreDominant {
        return None;
    }
    let dominant =
        chord.root == local.tonic + 1 && matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    let six_four = is_local_tonic(heard, local) && bass == local.tonic + 1;
    match (dominant, six_four) {
        (true, _) => Some(Tonicized::AtApplied),
        (_, true) => Some(Tonicized::AtSixFour),
        _ => None,
    }
}

/// Reports whether the chord is a pre-dominant of the key: a chord on its second or fourth degree, in either mode,
/// the leading-tone chord of its dominant on its raised fourth degree, the Neapolitan on its lowered second degree,
/// or an augmented sixth chord whose raised fourth leads to its dominant. "The main cadential pre-dominant ... is
/// II6, though IV is often used as well. Other pre-dominants include a group of applied (or secondary) dominants to
/// the dominant built over the raised fourth degree (typically VII7/V), the various 'nationalities' of
/// augmented-sixth harmonies, and the Neapolitan in first inversion" (Caplin 2024, p. 23, note 72).
fn is_pre_dominant(chord: Chord, key: Key) -> bool {
    use Quality::*;
    let degree = chord.root - key.tonic;
    match chord.quality {
        Minor | MinorSeventh => degree == 2 || degree == -1,
        Diminished | HalfDiminishedSeventh => degree == 2 || degree == -1 || degree == 6,
        DiminishedSeventh => degree == 6,
        Major | MajorSeventh => degree == -1 || degree == -5,
        ItalianSixth | GermanSixth => degree == 6,
        FrenchSixth => degree == 2,
        _ => false,
    }
}

/// Reports whether the key's tonic triad is diatonic in the local tonic, a chord of it other than its own tonic, and
/// the key is not the key held: the chord a sign of the key tonicizes is a degree of the local tonic.
fn is_within(key: Key, local: Key, held: Key) -> bool {
    let third = match key.mode {
        Mode::Major => key.tonic + 4,
        Mode::Minor => key.tonic - 3,
    };
    key.tonic != local.tonic
        && key.tonic != held.tonic
        && [key.tonic, third, key.tonic + 1].into_iter().all(|tpc| local.is_scale_tone(tpc))
}

/// Reports whether the key is the relative major of the minor key held, which its dominant and tonic bring in as a
/// key in play, not as a tonicized chord (decision 8).
fn is_relative_major(key: Key, held: Key) -> bool {
    held.mode == Mode::Minor && key == Key::new(held.tonic - 3, Mode::Major)
}

/// Returns the slice the segment has reached: the last slice that begins within it.
fn slice_reached(segment: &KeySegment, slices: &[Slice]) -> usize {
    let start = segment.heard.start as usize;
    let Some(first) = slices.get(start) else { return start };
    let end = first.start + segment.heard.duration;
    let reached = slices[start..].partition_point(|slice| slice.start < end - 1e-6);
    start + reached.saturating_sub(1)
}

/// Reports whether the chord settles the opening reading on `key`: its tonic triad after a dominant of it, where
/// the dominant is not a major triad whose own key's scale holds every note so far. A C major arpeggio "clearly
/// implies C major, yet all of these pitches are also present in G major and F major" (Temperley 2001, p. 182),
/// and a tonic followed by its subdominant is no sign of the subdominant's key, so G then C settles neither G nor C
/// while both scales hold the notes.
fn settles(lead: Option<Lead>, heard: &Heard, key: Key) -> bool {
    let Some(lead) = lead.filter(|lead| lead.goal == key.tonic) else { return false };
    let sign = is_tonic_triad(heard, key) && !is_ambiguous(Some(lead), heard);
    let stated = states_tonic(heard.chord, &heard.slices[heard.index], false);
    print_unstated(sign && !stated, key, (heard.slices, heard.index, heard.index));
    sign && stated
}

/// Whether the dominant `lead` names is a major triad whose own key's scale holds the notes so far, so that its
/// going to the tonic is as well heard as a tonic going to its subdominant: of a C major arpeggio, "also present in G
/// major and F major", the notes give "no basis for choosing between them" (Temperley 2001, p. 182). At the opening,
/// neither the tonic after it nor a cadence on it settles the opening reading.
fn is_ambiguous(lead: Option<Lead>, heard: &Heard) -> bool {
    lead.is_some_and(|lead| {
        lead.triad && holds_notes_so_far(Key::new(lead.root, Mode::Major), heard.slices, heard.index)
    })
}

/// Prints where a cadence in the opening reading's key does not settle it, its dominant ambiguous (`is_ambiguous`).
fn print_ambiguous(key: Key, (slices, start, at): (&[Slice], usize, usize)) {
    use crate::engine::search::listener::fires;
    if fires::is_on() {
        fires::print("opening_cadence_ambiguous", slices[start].start, slices[at].start, Some(key));
    }
}

/// Prints where a cadence in a local tonic settles the opening reading on that tonic, rather than on the opening
/// reading `held` it was heard beside: both keys.
fn print_settled_on_local((held, local): (Key, Key), (slices, start, at): (&[Slice], usize, usize)) {
    use crate::engine::search::listener::fires;
    if fires::is_on() {
        fires::print("opening_cadence_local", slices[start].start, slices[at].start, Some(held));
        fires::print("opening_cadence_local", slices[start].start, slices[at].start, Some(local));
    }
}

/// Prints where a sign would settle the opening reading on `key` but the notes do not state its tonic
/// (`rules::key::opening::states_tonic`).
fn print_unstated(fired: bool, key: Key, (slices, start, at): (&[Slice], usize, usize)) {
    use crate::engine::search::listener::fires;
    if fired && fires::is_on() {
        fires::print("opening_unstated", slices[start].start, slices[at].start, Some(key));
    }
}
