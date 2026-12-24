//! Whether a new reading opens after a held interpretation. The tests are made in one order, each giving its reason
//! either way: whether the music may enter the reading's key at all, what lets the key in, whether the chord is a new
//! one, and whether the chord before gives way. The first two read only the keys held and the last reading, so they
//! are made once for each class of exits (`KeyClasses`).

use crate::engine::decision::{Decided, Kept, LetIn, Reason, fails, found, stops};
use crate::engine::fast_hash::FastHashMap;
use crate::engine::key::hooks::Admitted;
use crate::engine::model::KeySegment;
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::exits::{Exits, begins_again, restates};
use crate::engine::search::listener::fires;
use crate::engine::search::proposals::Opening;
use crate::memory::key::play::KeyPlay;
use crate::rules::chord::condition::unresolved::{NoteOutside, owed, pedal_left};
use crate::rules::key::opening::rules_out_at;
use crate::rules::key::sign::{Sign, SignTest, sign_found, sign_of_heard};
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use std::collections::HashMap;
use std::sync::Mutex;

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

impl LetIn for KeyLetIn {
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
    /// It would be the first chord, and one of its notes lies outside the key's scale.
    OutsideFirstScale,
    /// No sign in the notes brings the key into play.
    NoSign,
    /// It would begin again the chord that goes on.
    BeginsAgain,
    /// A pedal point under the chord before is left there, and the new chord does not agree with it.
    PedalLeft(NoteOutside),
    /// A note outside the chord before owes a resolution within it.
    Unresolved(NoteOutside),
}

impl Reason for KeptOut {
    fn rule(&self) -> &'static str {
        match self {
            KeptOut::NotAdmitted => "key.admits",
            KeptOut::OutsideFirstScale => "key.opening_scale",
            KeptOut::NoSign => "key.sign",
            KeptOut::BeginsAgain => "chord.begins_again",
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
/// class rather than once for each exit: first by every key read as held and the last reading, all that admission and
/// `sign_of` read, then within those by the keys in play.
pub struct KeyClasses {
    /// For each exit, its class. The classes are numbered in the order of `groups`.
    of: Vec<u32>,
    /// For each set of keys read as held and last reading, the first exit of each class.
    groups: Vec<Vec<usize>>,
}

impl KeyClasses {
    fn of(exits: &Exits) -> KeyClasses {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut outer: HashMap<_, usize> = HashMap::new();
        let mut inner: HashMap<_, (usize, usize)> = HashMap::new();
        let mut class_of = |(position, exit): (usize, &crate::engine::search::exits::KeyExit)| {
            let held: Vec<Option<Key>> = exit.keys_read().collect();
            let read_by_sign = (held, exit.segment.map(|s| s.reading()));
            let read_before = exit.memory.map(|memory| memory.play);
            *inner.entry((read_by_sign.clone(), read_before)).or_insert_with(|| {
                let group = *outer.entry(read_by_sign).or_insert_with(|| {
                    groups.push(Vec::new());
                    groups.len() - 1
                });
                groups[group].push(position);
                (group, groups[group].len() - 1)
            })
        };
        let places: Vec<(usize, usize)> = exits.keys.iter().enumerate().map(&mut class_of).collect();
        let before = |group: usize| groups[..group].iter().map(Vec::len).sum::<usize>();
        let first_class: Vec<usize> = (0..groups.len()).map(before).collect();
        let of = places.into_iter().map(|(group, member)| (first_class[group] + member) as u32).collect();
        KeyClasses { of, groups }
    }
}

/// What the history of an exit alone settles of whether a key is let in, `None` where the notes must be searched for a
/// sign.
type Settled = Option<Result<KeyLetIn, KeptOut>>;

/// What `Exits::settled_key` has found at this slice, for each exit asked about and the key it was asked about.
/// The openings of a slice share keys far more often than readings, so most are answered here.
#[derive(Default)]
pub struct SettledKeys {
    found: Mutex<FastHashMap<(usize, Key), Settled>>,
}

impl SettledKeys {
    /// Returns what was found for an exit and a key, found by `find` the first time.
    fn get(&self, read: (usize, Key), find: impl FnOnce() -> Settled) -> Settled {
        let lock = || self.found.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(&settled) = lock().get(&read) {
            return settled;
        }
        let settled = find();
        lock().insert(read, settled);
        settled
    }
}

impl Exits {
    /// Decides after which exits a new reading opens. This assumes that one `Exits` is read at one moment only.
    pub fn opens_after(&self, opening: &Opening, moment: &Moment, rules: &RuleSet) -> OpensAfter {
        let classes = self.key_classes.get_or_init(|| KeyClasses::of(self));
        let keys = self.keys_let_in(&classes.groups, opening, moment, rules);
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
        let key = [
            self.admission(position, opening, rules).err(),
            self.key_let_in(position, opening, moment, &mut None).err(),
            self.begins_anew(position, opening, moment).err(),
        ];
        let next = opening.reading.chord;
        let before = match self.rehears(position) {
            true => [None, None],
            false => [self.pedal_left(position, next, moment), self.unresolved(position, next, moment)],
        };
        key.into_iter().chain(before).flatten().collect()
    }

    /// Returns what the tests of the opening's key find for each class of exits.
    fn keys_let_in(
        &self,
        groups: &[Vec<usize>],
        opening: &Opening,
        moment: &Moment,
        rules: &RuleSet,
    ) -> Vec<Result<(Admitted, KeyLetIn), KeptOut>> {
        let mut keys = Vec::with_capacity(groups.iter().map(Vec::len).sum());
        for group in groups {
            let admission = self.admission(group[0], opening, rules);
            let mut sign = None;
            let let_in = |&exit: &usize| {
                let admitted = admission?;
                Ok((admitted, self.key_let_in(exit, opening, moment, &mut sign)?))
            };
            keys.extend(group.iter().map(let_in));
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
    /// sign in the notes. `sign` holds what the search for a sign found for the exit's group, once it was made.
    fn key_let_in(
        &self,
        position: usize,
        opening: &Opening,
        moment: &Moment,
        sign: &mut Option<Result<KeyLetIn, KeptOut>>,
    ) -> Result<KeyLetIn, KeptOut> {
        let key = opening.reading.function.key;
        let settled = self.settled_keys.get((position, key), || self.settled_key(position, key, moment));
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
            let is_out = rules_out_at(key, moment.slices, moment.index);
            return Some(fails(is_out, || KeptOut::OutsideFirstScale).map(|()| KeyLetIn::FirstChord));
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
        if self.keys[position].segment.is_none() {
            return Ok(GivesWay::FirstChord);
        }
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
