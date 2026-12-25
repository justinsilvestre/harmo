//! Whether a new reading opens after a held interpretation. The tests are made in one order, each giving its reason
//! either way: whether the music may enter the reading's key at all, what lets the key in, whether the chord is a new
//! one, and whether the chord before gives way. The first two read only the keys held and the last reading, so they
//! are made once for each class of exits (`KeyClasses`).

use crate::engine::decision::{Decided, Kept, Passed, Reason, fails, found, stops};
use crate::engine::key::hooks::Admitted;
use crate::engine::model::{ChordSegment, KeySegment};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::exits::{Exits, begins_again, restates};
use crate::engine::search::listener::fires;
use crate::engine::search::proposals::Opening;
use crate::memory::key::play::KeyPlay;
use crate::rules::chord::condition::unresolved::{NoteOutside, owed, pedal_left};
use crate::rules::key::opening::note_outside;
use crate::rules::key::sign::{Sign, SignTest, sign_found, sign_of_heard};
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Why a new reading opens after a held interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opens {
    /// Why the music may enter the reading's key from the keys held.
    pub admitted: Admitted,
    pub key: KeyLetIn,
    pub before: GivesWay,
}

/// What lets the key of a new reading in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyLetIn {
    /// It is the first chord, and the key's scale holds its notes.
    FirstChord,
    /// The interpretation holds the key.
    Held,
    /// The key is in play beside the key held, as a local tonic.
    InPlay,
    /// A sign in the notes brings the key in.
    Sign(Sign),
    /// A unit test switched off the test that kept the key out.
    #[cfg(test)]
    SwitchedOff,
}

impl Passed for KeyLetIn {
    #[cfg(test)]
    const SWITCHED_OFF: KeyLetIn = KeyLetIn::SwitchedOff;
}

/// How the chord before a new one gives way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GivesWay {
    /// There is no chord before.
    FirstChord,
    /// No note outside it owes a resolution within it any longer.
    Resolved,
    /// The notes rule it out, so that the interpretation hears its chord anew (`listener::rehear`).
    Reheard,
}

/// Why a new reading does not open after a held interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptOut {
    /// No admission hook lets the reading's key be entered from the keys held.
    NotAdmitted,
    /// It would be the first chord, and the note at the place given among those sounding lies outside the key's scale.
    OutsideFirstScale(u32),
    /// No sign in the notes brings the key into play.
    NoSign,
    /// It would begin again the chord that goes on.
    BeginsAgain,
    /// The chord before is a seventh chord whose root has not sounded, so that no chord has been heard yet.
    Rootless,
    /// A pedal point under the chord before is left there, and the new chord does not agree with it.
    PedalLeft(NoteOutside),
    /// A note outside the chord before owes a resolution within it.
    Unresolved(NoteOutside),
}

impl Reason for KeptOut {
    fn rule(&self) -> &'static str {
        match self {
            KeptOut::NotAdmitted => "key.admits",
            KeptOut::OutsideFirstScale(_) => "key.opening_scale",
            KeptOut::NoSign => "key.sign",
            KeptOut::BeginsAgain => "chord.begins_again",
            KeptOut::Rootless => "chord.ends_rooted",
            KeptOut::PedalLeft(_) => "chord.ends_pedals",
            KeptOut::Unresolved(_) => "chord.ends_resolved",
        }
    }
}

/// After which exits, by their positions in `Exits::keys`, a new reading opens.
pub type OpensAfter = Decided<usize, Opens, KeptOut>;
/// The exits after which a new reading opens.
pub type OpenExits = Kept<usize, Opens>;

/// The exits grouped by all that the tests of a new reading's key read of them, so that each test is made once for a
/// class rather than once for each exit: by every key read as held, all that admission reads, then by the last reading,
/// which `sign_of` reads too, then by the keys in play.
pub struct KeyClasses {
    /// For each exit, its class. The classes are numbered in the order of `groups`.
    of: Vec<u32>,
    groups: Vec<KeyGroup>,
    /// For each set of keys read as held, the first exit that reads it.
    key_sets: Vec<usize>,
}

/// The exits that share the keys read as held and the last reading.
struct KeyGroup {
    /// The place of the keys read as held in `KeyClasses::key_sets`.
    key_set: usize,
    /// The first exit of each class.
    exits: Vec<usize>,
}

impl KeyClasses {
    fn of(exits: &Exits) -> KeyClasses {
        let (mut groups, mut key_sets): (Vec<KeyGroup>, Vec<usize>) = (Vec::new(), Vec::new());
        let mut set_of: HashMap<Vec<Option<Key>>, usize> = HashMap::new();
        let mut group_of: HashMap<_, usize> = HashMap::new();
        let mut place_of: HashMap<_, (usize, usize)> = HashMap::new();
        let mut places: Vec<(usize, usize)> = Vec::with_capacity(exits.keys.len());
        for (position, exit) in exits.keys.iter().enumerate() {
            let key_set = *set_of.entry(exit.keys_read().collect()).or_insert_with(|| {
                key_sets.push(position);
                key_sets.len() - 1
            });
            let group = *group_of.entry((key_set, exit.segment.map(|s| s.reading()))).or_insert_with(|| {
                groups.push(KeyGroup { key_set, exits: Vec::new() });
                groups.len() - 1
            });
            places.push(*place_of.entry((group, exit.memory.map(|memory| memory.play))).or_insert_with(
                || {
                    groups[group].exits.push(position);
                    (group, groups[group].exits.len() - 1)
                },
            ));
        }
        let mut before = 0;
        let mut first_class = Vec::with_capacity(groups.len());
        for group in &groups {
            first_class.push(before);
            before += group.exits.len();
        }
        let of = places.into_iter().map(|(group, member)| (first_class[group] + member) as u32).collect();
        KeyClasses { of, groups, key_sets }
    }
}

/// What the history of an exit alone settles of whether a key is let in, `None` where the notes must be searched for a
/// sign.
type Settled = Option<Result<KeyLetIn, KeptOut>>;

/// What `Exits::settled_key` found at this slice for each class of exits, for the key last asked about. The openings of a
/// slice come in the order of their keys, so most are answered here.
#[derive(Default)]
pub struct SettledKeys {
    last: Mutex<Option<(Key, Arc<[Settled]>)>>,
}

impl SettledKeys {
    /// Returns what was found for a key, found by `find` where another key was asked about last.
    fn get(&self, key: Key, find: impl FnOnce() -> Arc<[Settled]>) -> Arc<[Settled]> {
        let mut last = self.last.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        match last.as_ref() {
            Some((found_for, settled)) if *found_for == key => Arc::clone(settled),
            _ => {
                let settled = find();
                *last = Some((key, Arc::clone(&settled)));
                settled
            }
        }
    }
}

impl Exits {
    /// Decides after which exits a new reading opens. This assumes that one `Exits` is read at one moment only.
    pub fn opens_after(&self, opening: &Opening, moment: &Moment, rules: &RuleSet) -> OpensAfter {
        let classes = self.key_classes.get_or_init(|| KeyClasses::of(self));
        let keys = self.keys_let_in(classes, opening, moment, rules);
        Decided::each(0..self.keys.len(), |&position| {
            let (admitted, key) = keys[classes.of[position] as usize]?;
            self.begins_anew(position, opening, moment)?;
            let before = self.gives_way(position, opening, moment)?;
            Ok(Opens { admitted, key, before })
        })
    }

    /// Returns every reason that keeps a new reading from opening after an exit, in the order in which `opens_after`
    /// tests for them, for the trace.
    pub fn stops(
        &self,
        position: usize,
        opening: &Opening,
        moment: &Moment,
        rules: &RuleSet,
    ) -> Vec<KeptOut> {
        let settled = self.settled_key(position, opening.reading.function.key, moment);
        let key = [
            self.admission(position, opening, rules).err(),
            self.key_let_in(position, opening, moment, (settled, &mut None)).err(),
            self.begins_anew(position, opening, moment).err(),
        ];
        let next = opening.reading.chord;
        let before = match self.rehears(position) {
            true => [None, None],
            false => [self.pedal_left(position, next, moment), self.unresolved(position, next, moment)],
        };
        let rootless = self.keys[position].segment.is_some_and(|before| is_rootless(&before.heard));
        let rootless = rootless.then_some(KeptOut::Rootless);
        key.into_iter().chain([rootless]).chain(before).flatten().collect()
    }

    /// Returns what the tests of the opening's key find for each class of exits.
    fn keys_let_in(
        &self,
        classes: &KeyClasses,
        opening: &Opening,
        moment: &Moment,
        rules: &RuleSet,
    ) -> Vec<Result<(Admitted, KeyLetIn), KeptOut>> {
        let admission: Vec<Result<Admitted, KeptOut>> =
            classes.key_sets.iter().map(|&exit| self.admission(exit, opening, rules)).collect();
        let key = opening.reading.function.key;
        let exits = || classes.groups.iter().flat_map(|group| &group.exits);
        let settle = || exits().map(|&exit| self.settled_key(exit, key, moment)).collect();
        let settled = self.settled_keys.get(key, settle);
        let mut keys = Vec::with_capacity(settled.len());
        for group in &classes.groups {
            let mut sign = None;
            let settled = &settled[keys.len()..];
            let let_in = |(&exit, &settled): (&usize, &Settled)| {
                let admitted = admission[group.key_set]?;
                Ok((admitted, self.key_let_in(exit, opening, moment, (settled, &mut sign))?))
            };
            keys.extend(group.exits.iter().zip(settled).map(let_in));
        }
        keys
    }

    /// Tests whether the admission hooks let the reading open after the key, or another key, that an exit holds.
    fn admission(&self, position: usize, opening: &Opening, rules: &RuleSet) -> Result<Admitted, KeptOut> {
        let admits = |held| rules.key.admits(held, &opening.reading);
        found(self.keys[position].keys_read().find_map(admits), || KeptOut::NotAdmitted)
    }

    /// Tests whether the opening's key is let in after an exit: at the first chord, by a key whose scale holds the
    /// notes (`rules::key::opening`); after it, by a key in play, which needs no sign (`memory::key::play`), or by a
    /// sign in the notes. `settled` is what the history alone settles (`settled_key`), and `sign` holds what the search for
    /// a sign found for the exit's group, once it was made.
    fn key_let_in(
        &self,
        position: usize,
        opening: &Opening,
        moment: &Moment,
        (settled, sign): (Settled, &mut Settled),
    ) -> Result<KeyLetIn, KeptOut> {
        settled.unwrap_or_else(|| {
            *sign.get_or_insert_with(|| {
                let sign = self.sign_in_notes(position, opening, moment);
                found(sign.map(KeyLetIn::Sign), || KeptOut::NoSign)
            })
        })
    }

    /// Returns what `key_let_in` finds where the history alone settles it, or `None` where the notes must be
    /// searched for a sign.
    fn settled_key(&self, position: usize, key: Key, moment: &Moment) -> Settled {
        let Some(memory) = &self.keys[position].memory else {
            let outside = note_outside(key, moment.slices, moment.index).map(KeptOut::OutsideFirstScale);
            return Some(stops(outside).map(|()| KeyLetIn::FirstChord));
        };
        let KeyPlay { established, .. } = memory.play;
        memory.play.holds(key).then_some(Ok(match established.tonic == key.tonic {
            true => KeyLetIn::Held,
            false => KeyLetIn::InPlay,
        }))
    }

    /// Returns the sign in the notes that brings the opening's key into play after the history of one exit, from the
    /// key it holds or another key read as held (`Exits::read_keys_in_play`).
    fn sign_in_notes(&self, position: usize, opening: &Opening, moment: &Moment) -> Option<Sign> {
        let exit = &self.keys[position];
        let previous = exit.segment.map(|s| s.reading());
        let heard = (moment.slices, moment.index, &self.notes_ahead);
        let next = (&opening.reading, opening.bass);
        exit.keys_read().find_map(|held| sign_of_heard(held, previous, next, heard))
    }

    /// Returns, for each key that the history of one exit holds or reads as held, the tests that `sign_in_notes` makes
    /// for a sign of the opening's key from it, each with whether it passed, for the trace of `harmo explain`.
    pub(crate) fn sign_tests(
        &self,
        position: usize,
        opening: &Opening,
        moment: &Moment,
    ) -> Vec<(Key, Vec<(SignTest, bool)>)> {
        let exit = &self.keys[position];
        let previous = exit.segment.map(|s| s.reading());
        let mut tests: Vec<(Key, Vec<(SignTest, bool)>)> = Vec::new();
        for held in exit.keys_read().flatten() {
            if tests.iter().any(|(key, _)| *key == held) {
                continue;
            }
            let mut checks = Vec::new();
            let next = (&opening.reading, opening.bass);
            sign_found(Some(held), previous, next, (moment.slices, moment.index), &mut checks);
            tests.push((held, checks));
        }
        tests
    }

    /// Tests whether the opening begins a new chord after an exit rather than the chord it holds again
    /// (`exits::begins_again`).
    fn begins_anew(&self, position: usize, opening: &Opening, moment: &Moment) -> Result<(), KeptOut> {
        let last = self.keys[position].segment.as_ref();
        let again = begins_again(last, opening);
        if again && fires::is_on() && !restates(last, opening) {
            print_begin(last, opening, moment);
        }
        fails(again, || KeptOut::BeginsAgain)
    }

    /// Tests whether the chord of an exit gives way where the chord `next` would begin: by the pedal points it held as
    /// not yet ended, then by the notes outside it that owe a resolution within it. A chord reheard gives way whatever
    /// these say.
    fn gives_way(&self, position: usize, opening: &Opening, moment: &Moment) -> Result<GivesWay, KeptOut> {
        let next = opening.reading.chord;
        let Some(before) = &self.keys[position].segment else { return Ok(GivesWay::FirstChord) };
        fails(is_rootless(&before.heard), || KeptOut::Rootless)?;
        let kept = || {
            stops(self.pedal_left(position, next, moment))?;
            stops(self.unresolved(position, next, moment))
        };
        if self.rehears(position) {
            if fires::is_on() && kept().is_err() {
                self.print_rehearing(position, opening, moment);
            }
            return Ok(GivesWay::Reheard);
        }
        kept().map(|()| GivesWay::Resolved)
    }

    fn pedal_left(&self, position: usize, next: Chord, moment: &Moment) -> Option<KeptOut> {
        let heard = &self.keys[position].segment.as_ref()?.heard;
        let at = (moment.slices, moment.index, &self.pending_lines);
        pedal_left(at, &heard.listening, next).map(KeptOut::PedalLeft)
    }

    fn unresolved(&self, position: usize, next: Chord, moment: &Moment) -> Option<KeptOut> {
        let heard = &self.keys[position].segment.as_ref()?.heard;
        let at = (moment.slices, moment.index, &self.pending_lines);
        owed(at, &heard.listening, (heard.chord, heard.start as usize), next).map(KeptOut::Unresolved)
    }

    /// Prints where a reading opens after an exit only because its history rehears its chord (`listener::rehear`).
    fn print_rehearing(&self, position: usize, opening: &Opening, moment: &Moment) {
        let start = self.keys[position].segment.map_or(moment.index, |segment| segment.heard.start as usize);
        let key = opening.reading.function.key;
        fires::print("rehear", moment.slices[start].start, moment.slice().start, Some(key));
    }
}

/// Prints, with `HARMO_LISTENER_FIRES` set, where the chord held would otherwise have begun again and goes on
/// instead, as `FIRE begin START AT KEY`: the chord began at START and would have begun again at AT, in quarter notes,
/// in the key KEY.
fn print_begin(last: Option<&KeySegment>, opening: &Opening, moment: &Moment) {
    let start = last.map_or(0.0, |last| moment.slices[last.heard.start as usize].start);
    fires::print("begin", start, moment.slice().start, Some(opening.reading.function.key));
}

/// Reports whether a chord awaits its root. A seventh chord left before its seventh sounds was heard as its triad, but
/// one left before its root sounds names no chord that was heard: the root cannot be omitted (Kostka, Payne and Almén 2023,
/// p. 224).
fn is_rootless(chord: &ChordSegment) -> bool {
    chord.listening.awaits_member && !chord.has_heard_member(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::decision::switch::without;
    use crate::engine::search::fixture::{at_each_slice, exits, proposals};
    use std::collections::BTreeSet;

    /// Runs `f` for each new reading proposed in the test scores that does not open after an exit, with the reason and
    /// a function that makes the decision again.
    fn at_each_left_out(mut f: impl FnMut(KeptOut, &[KeptOut], &dyn Fn() -> Result<Opens, KeptOut>)) {
        at_each_slice(|moment, held, rules| {
            let read = exits(moment, held, rules);
            for opening in &proposals(moment, &read, rules).openings {
                for (position, why) in read.opens_after(opening, moment, rules).left_out {
                    let again = || {
                        let decided = exits(moment, held, rules).opens_after(opening, moment, rules);
                        let kept = decided.kept.iter().find(|kept| kept.0 == position);
                        let left_out = decided.left_out.iter().find(|out| out.0 == position);
                        kept.map(|kept| Ok(kept.1)).or(left_out.map(|out| Err(out.1))).unwrap()
                    };
                    f(why, &read.stops(position, opening, moment, rules), &again);
                }
            }
        });
    }

    #[test]
    fn the_reason_given_is_the_first_test_that_fails() {
        at_each_left_out(|why, stops, _| assert_eq!(stops.first(), Some(&why)));
    }

    #[test]
    fn without_the_rule_named_the_reading_opens_or_another_reason_given_keeps_it_out() {
        let (mut seen, mut asked) = (BTreeSet::new(), 0);
        at_each_left_out(|why, stops, again| {
            asked += 1;
            if asked % 17 != 0 && !seen.insert(why.rule()) {
                return;
            }
            match without(why.rule(), again) {
                Ok(_) => assert_eq!(stops.len(), 1, "{why:?} alone kept it out: {stops:?}"),
                Err(next) => assert_eq!(stops.get(1), Some(&next)),
            }
        });
        assert!(seen.len() >= 4, "too few rules met: {seen:?}");
    }
}
