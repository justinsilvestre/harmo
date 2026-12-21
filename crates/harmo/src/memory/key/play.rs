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
use crate::engine::search::listener::trace::{self, Settle};
use crate::rules::key::group_boundary::begins_group;
use crate::rules::key::in_play::{
    Heard, Lead, Sign, cadence, goes_on_in, is_local_tonic, is_tonic_triad, lead_of, picardy_over,
    settle_mode, sign_of_new_key, triad_mode,
};
use crate::rules::key::opening::{holds_notes_so_far, states_tonic};
use crate::rules::key::sign::has_accidental_ahead;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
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
}

/// The local tonics a listener holds possible within the key established (docs/design/listener-state.md, decision
/// 18), at two levels: a region, a key the music has turned to, and a chord tonicized, the goal of an applied
/// chord, heard within the region where there is one and otherwise within the key established, with how far the
/// music has gone past the applied chord. Each level may also be empty. One history holds one region and one chord
/// tonicized; histories that otherwise leave the same state hold them as one set (`search::listener::merge`), each
/// region possible with each chord tonicized possible.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Locals {
    /// Whether no region is one of the possibilities.
    none: bool,
    /// The regions possible, one bit per key (`bit`).
    regions: u128,
    /// Whether no chord tonicized is one of the possibilities.
    no_goal: bool,
    /// The chords tonicized possible, one bit per key, for each stage of `Tonicized` past `No`, in `STAGES` order.
    goals: [u128; 3],
}

const STAGES: [Tonicized; 3] = [Tonicized::AtApplied, Tonicized::AtResolution, Tonicized::AtSixFour];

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

/// The index of a stage past `No` in `STAGES`.
fn stage_index(stage: Tonicized) -> usize {
    STAGES.iter().position(|&s| s == stage).expect("a chord tonicized is past its applied chord's start")
}

impl Locals {
    /// No local tonic.
    pub fn none() -> Locals {
        Locals { none: true, regions: 0, no_goal: true, goals: [0; 3] }
    }

    /// One possibility: the region or none, and the chord tonicized or none with how far the music has gone past
    /// its applied chord.
    pub fn one(region: Option<Key>, goal: Option<Key>, tonicized: Tonicized) -> Locals {
        let mut goals = [0; 3];
        if let Some(goal) = goal {
            goals[stage_index(tonicized)] = bit(goal);
        }
        Locals { none: region.is_none(), regions: region.map_or(0, bit), no_goal: goal.is_none(), goals }
    }

    /// The regions possible, or none.
    fn regions(self) -> impl Iterator<Item = Option<Key>> {
        self.none.then_some(None).into_iter().chain(set_bits(self.regions).map(|i| Some(key_of(i))))
    }

    /// The chords tonicized possible, or none, each with how far the music has gone past its applied chord.
    fn goals(self) -> impl Iterator<Item = (Option<Key>, Tonicized)> {
        let none = self.no_goal.then_some((None, Tonicized::No));
        let goals = STAGES
            .into_iter()
            .enumerate()
            .flat_map(move |(i, stage)| set_bits(self.goals[i]).map(move |bit| (Some(key_of(bit)), stage)));
        none.into_iter().chain(goals)
    }

    /// Every possibility as one history holds it: a region or none, with a chord tonicized or none.
    fn pairs(self) -> impl Iterator<Item = (Option<Key>, Option<Key>, Tonicized)> {
        self.regions().flat_map(move |region| self.goals().map(move |(goal, stage)| (region, goal, stage)))
    }

    /// Every local tonic possible, with how far the music has gone past its applied chord: each region, held with
    /// `Tonicized::No`, then each chord tonicized; and `None` where neither level need hold a key.
    pub fn each(self) -> impl Iterator<Item = (Option<Key>, Tonicized)> {
        let none = (self.none && self.no_goal).then_some((None, Tonicized::No));
        let regions = set_bits(self.regions).map(|i| (Some(key_of(i)), Tonicized::No));
        let goals = self.goals().filter(|(goal, _)| goal.is_some());
        none.into_iter().chain(regions).chain(goals)
    }

    /// The keys possible at either level, each once.
    pub fn keys(self) -> impl Iterator<Item = Key> {
        let mask = self.goals.iter().fold(self.regions, |mask, keys| mask | keys);
        set_bits(mask).map(key_of)
    }

    /// The regions possible, each once.
    pub fn region_keys(self) -> impl Iterator<Item = Key> {
        set_bits(self.regions).map(key_of)
    }

    /// The possibilities of either.
    pub fn union(self, other: Locals) -> Locals {
        let goals = [0, 1, 2].map(|i| self.goals[i] | other.goals[i]);
        Locals {
            none: self.none || other.none,
            regions: self.regions | other.regions,
            no_goal: self.no_goal || other.no_goal,
            goals,
        }
    }

    /// Whether a key on the tonic is possible at either level.
    pub fn has_tonic(self, tonic: crate::pitch::Tpc) -> bool {
        self.keys().any(|key| key.tonic == tonic)
    }

    /// Whether holding no local tonic at either level is possible.
    pub fn may_be_none(self) -> bool {
        self.none && self.no_goal
    }

    /// The local tonic where it is the only possibility; none where there are several or no local tonic is one.
    pub fn only(self) -> Option<Key> {
        let mut keys = self.keys();
        let first = keys.next()?;
        (keys.next().is_none() && !self.may_be_none()).then_some(first)
    }
}

/// The keys in play for a listener who holds one region and one chord tonicized possible, or none at either level:
/// what the events of `rules::key::in_play` read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct One {
    /// The key established, or the opening reading while `opening` holds.
    established: Key,
    /// A key the music has turned to, heard within the key established, unconfirmed: the region.
    in_play: Option<Key>,
    /// The goal of an applied chord, a chord tonicized within the region, or within the key established where no
    /// region is held. It replaces neither.
    goal: Option<Key>,
    /// Whether the key established is still an opening reading that no sign has settled.
    opening: bool,
    /// Whether a cadence in a local tonic has arrived and whether it ends a group is not yet heard: the
    /// question of "I–V–I as a cadence or a prolonged tonic" held open (docs/design/listener-state.md,
    /// decision 15), with the key established still held as the key a return goes back to. The cadence is in the
    /// chord tonicized where one is held, and otherwise in the region (`cadence_key`).
    cadence_open: bool,
    /// What the chord heard last leads to as a dominant. It follows from the chord, so it keeps no two
    /// listeners apart who hear the same chord.
    lead: Option<Lead>,
    /// How far the music has gone past the applied chord that brought the chord tonicized in.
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
        KeyPlay { established: key, locals: Locals::none(), opening: true, cadence_open: false, lead: None }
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
        let KeyPlay { established, opening, cadence_open, lead, .. } = self;
        let one = |(in_play, goal, tonicized)| {
            One { established, in_play, goal, opening, cadence_open, lead, tonicized }.after(segment, slices)
        };
        let after: Vec<One> = self.locals.pairs().map(one).collect();
        let settles = |one: &&One| (one.cadence_open && !cadence_open) || one.established != established;
        if let Some(settled) = after.iter().find(settles) {
            return settled.play();
        }
        let mut play = after[0].play();
        for one in &after[1..] {
            play.locals = play.locals.union(one.play().locals);
            play.opening &= one.opening;
            play.cadence_open &= one.cadence_open;
        }
        play
    }

    /// Returns the keys in play once slice `at` of the chord that begins on `chord_start` is heard, for each
    /// possibility (`One::settle`).
    pub fn settle(self, slices: &[Slice], at: usize, chord_start: usize) -> KeyPlay {
        let KeyPlay { established, opening, cadence_open, lead, .. } = self;
        let settled = |(in_play, goal, tonicized)| {
            let one = One { established, in_play, goal, opening, cadence_open, lead, tonicized };
            one.settle(slices, at, chord_start).play()
        };
        let mut each = self.locals.pairs().map(settled);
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
        let One { established, in_play, goal, opening, cadence_open, lead, tonicized } = *self;
        KeyPlay { established, locals: Locals::one(in_play, goal, tonicized), opening, cadence_open, lead }
    }

    /// The local tonic a cadence open is in: the chord tonicized where one is held, else the region.
    fn cadence_key(&self) -> Option<Key> {
        self.goal.or(self.in_play)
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
    fn after(self, segment: &KeySegment, slices: &[Slice]) -> One {
        let (chord, bass, members) =
            (segment.heard.chord, segment.heard.bass_tpc(), segment.heard.members_heard);
        let (start, at) = (segment.heard.start as usize, slice_reached(segment, slices));
        let heard = Heard { chord, members, bass, slices, index: at };
        let before = self.settle(slices, at, start).past_applied(at == start, slices, at);
        let mut play = One { lead: lead_of(chord, bass, members), ..before };
        let settled = settles(before.lead, &heard, before.established);
        if settled && before.opening {
            trace::settle_way(at, before.established, Settle::TonicAfterDominant);
        }
        play.opening &= !settled;
        let (held, region, goal) = (before.established, before.in_play, before.goal);
        let own = |key: Option<Key>| key.is_some_and(|key| is_local_tonic(&heard, key));
        let own_tonic = own(region) || own(goal);
        // The key on a minor key's lowered seventh is a sign against a minor key heard as a key; an opening reading
        // is only a scale that holds the notes, both forms of its sixth and seventh degrees among them.
        let opening_subtonic = |sign: &(Key, Sign)| before.opening && sign.1 == Sign::Subtonic;
        let locals: Vec<Key> = [region, goal].into_iter().flatten().collect();
        let sign = sign_of_new_key(held, &locals, before.lead, &heard)
            .filter(|sign| !own_tonic && !opening_subtonic(sign));
        let dominant_key =
            |key: Option<Key>, sign: Key| key.filter(|&key| keeps_dominant_key(held, key, sign));
        let sign = match sign {
            Some((sign, Sign::Applied)) if dominant_key(region, sign).is_some() => None,
            Some((sign, Sign::Applied)) if let Some(goal) = dominant_key(goal, sign) => {
                Some((goal, Sign::Applied))
            }
            _ => sign,
        };
        if let Some((key, sign)) = sign {
            trace::sign((start, at), key, sign, chord);
        }
        if let Some((key, Sign::AugmentedSixth)) = sign
            && crate::engine::search::listener::fires::is_on()
        {
            crate::engine::search::listener::fires::print(
                "aug_sixth",
                slices[start].start,
                slices[at].start,
                Some(key),
            );
        }
        let goes_on = |within: Key, local: Key| goes_on_in(within, local, before.lead, &heard);
        let region_kept = region.filter(|&region| own(Some(region)) || !goes_on(held, region));
        let goal_kept = goal.filter(|&goal| {
            own(Some(goal)) || !goes_on(held, goal) && region_kept.is_none_or(|region| !goes_on(region, goal))
        });
        if let (Some((key, sign)), Some(region)) = (sign, region_kept)
            && !brings_region(sign, key, held)
            && crate::engine::search::listener::fires::is_on()
        {
            crate::engine::search::listener::fires::print(
                "nest_region_kept",
                slices[start].start,
                slices[at].start,
                Some(region),
            );
        }
        let (region_now, goal_now) = match sign {
            Some((key, sign)) if brings_region(sign, key, held) => (Some(key), None),
            Some((key, _)) => (region_kept, Some(key)),
            None => (region_kept, goal_kept),
        };
        let mode = |local: Option<Key>| {
            let now = local.map(|local| picardy_over(settle_mode(local, &heard), &heard));
            let fired = local.map(|local| triad_mode(local, &heard)).filter(|&old| Some(old) != now);
            print_picardy(fired, now, (slices, start, at));
            now
        };
        (play.in_play, play.goal) = (mode(region_now), mode(goal_now));
        play.tonicized = match sign {
            Some((_, Sign::Applied)) => Tonicized::AtApplied,
            Some((_, Sign::TonicSixFour)) => Tonicized::AtSixFour,
            Some((key, sign)) if brings_region(sign, key, held) => Tonicized::No,
            Some((_, Sign::TonicAfterDominant | Sign::Subtonic)) => Tonicized::AtResolution,
            Some((_, Sign::AugmentedSixth)) => Tonicized::AtApplied,
            Some(_) => Tonicized::No,
            None if goal_kept.is_some() => before.tonicized,
            None => Tonicized::No,
        };
        let open_before = before.cadence_key().filter(|_| before.cadence_open);
        play.cadence_open &=
            play.cadence_key().is_some_and(|now| open_before.is_some_and(|k| k.tonic == now.tonic));
        let cadence = cadence(before.lead, &heard).filter(|&key| {
            let stated = !before.opening || states_tonic(chord, &slices[at], true);
            print_unstated(!stated, key, (slices, start, at));
            stated
        });
        let in_local = cadence.and_then(|key| locals.iter().copied().find(|local| local.tonic == key.tonic));
        match cadence {
            Some(_)
                if let Some(local) = in_local
                    && before.opening =>
            {
                print_settled_on_local((held, local), (slices, start, at));
                trace::settle_way(at, local, Settle::CadenceInLocal);
                One {
                    established: settle_mode(local, &heard),
                    in_play: None,
                    goal: None,
                    cadence_open: false,
                    opening: false,
                    tonicized: Tonicized::No,
                    ..play
                }
            }
            Some(key) if let Some(local) = in_local => {
                let now = Some(settle_mode(local, &heard)).inspect(|&now| {
                    print_picardy(Some(key).filter(|&old| old != now), Some(now), (slices, start, at))
                });
                // A cadence in the region ends the chord tonicized within it; a cadence in the chord tonicized
                // is held open in its own level.
                match Some(local) == goal {
                    true => One { goal: now, cadence_open: true, opening: false, ..play },
                    false => One { in_play: now, goal: None, cadence_open: true, opening: false, ..play },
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
                One {
                    in_play: None,
                    goal: None,
                    cadence_open: false,
                    opening: false,
                    tonicized: Tonicized::No,
                    ..play
                }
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
        match self.cadence_key() {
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
    /// its resolution, and the chord tonicized lapses as the chord after that begins, unless a cadence in that key
    /// is open. After a tonic six-four the chord after it is the dominant it delays, heard as the applied chord. A
    /// further sign of the key brings it in again (`rules::key::in_play`).
    ///
    /// The dominant's key is held as a region past that point while the last form of the key held's fourth degree
    /// heard is the raised one: "the consistent use of accidentals that distinguish the second key from the first
    /// key" is among what may convince a listener of a modulation (Kostka, Payne and Almén 2023, p. 299). Once that
    /// form gives way, the region lapses as the next chord begins.
    fn past_applied(self, begins: bool, slices: &[Slice], at: usize) -> One {
        if !begins || self.cadence_open {
            return self;
        }
        let established = self.established;
        let by_fourth =
            |key: Key| is_dominant_key(key, established) && raised_fourth_last(established, slices, at);
        let region =
            self.in_play.filter(|&region| !is_dominant_key(region, established) || by_fourth(region));
        let lapsed = One { in_play: region, goal: None, tonicized: Tonicized::No, ..self };
        match (self.goal, self.tonicized) {
            (None, _) => One { in_play: region, ..self },
            (Some(goal), Tonicized::AtResolution) if region.is_none() && by_fourth(goal) => {
                One { in_play: Some(goal), ..lapsed }
            }
            (Some(_), Tonicized::AtResolution | Tonicized::No) => lapsed,
            (Some(_), Tonicized::AtSixFour) => {
                One { in_play: region, tonicized: Tonicized::AtApplied, ..self }
            }
            (Some(_), Tonicized::AtApplied) => {
                One { in_play: region, tonicized: Tonicized::AtResolution, ..self }
            }
        }
    }

    /// Returns the keys in play once a cadence confirms the local tonic it is in: the key before is dropped, and
    /// with it every other local tonic.
    fn confirmed(self) -> One {
        match self.cadence_key() {
            Some(local) => One {
                established: local,
                in_play: None,
                goal: None,
                cadence_open: false,
                tonicized: Tonicized::No,
                ..self
            },
            None => One { cadence_open: false, ..self },
        }
    }
}

/// Reports whether a sign brings its key in as a region rather than as a chord tonicized: a direct modulation, or
/// the relative major of a minor key held after its own dominant (decision 8). The other signs tonicize a chord, as
/// an applied chord does, and their key lasts as an applied chord's goal does (decision 17).
fn brings_region(sign: Sign, key: Key, held: Key) -> bool {
    match sign {
        Sign::Direct => true,
        Sign::TonicAfterDominant => is_relative_major(key, held),
        _ => false,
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

/// Reports whether the key is the dominant's key of the key held.
fn is_dominant_key(key: Key, held: Key) -> bool {
    key.tonic == held.tonic + 1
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
