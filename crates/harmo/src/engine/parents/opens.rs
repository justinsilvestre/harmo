//! Whether a new reading opens after a held interpretation. The tests are made in one order, each giving its reason
//! either way: whether the music may enter the reading's key at all, what lets the key in, whether the chord is a new
//! one, and whether the chord before gives way. The first two read only the keys held and the last reading, so they
//! are made once for each class of exits (`KeyClasses`).

use crate::engine::decision::{Decided, Kept, Passed, Reason, fails, found, found_or, stops};
use crate::engine::key::hooks::{Admitted, NotAdmitted};
use crate::engine::model::KeySegment;
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::exits::{Exits, KeyExit, begins_again, restates};
use crate::engine::search::listener::fires;
use crate::engine::search::proposals::{Opening, first_admitted};
use crate::rules::chord::condition::unresolved::pedal_left;
use crate::rules::grounds::{HeardNote, NoteInLine};
use crate::rules::key::opening::note_outside;
use crate::rules::key::sign::{NoSign, Sign, SignFound, is_dominant_of, sign_of_heard};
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
    /// No pedal point under it keeps it from ending.
    Ends,
    /// The notes rule it out, so that the interpretation hears its chord anew (`listener::rehear`).
    Reheard,
}

/// Why a new reading does not open after a held interpretation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeptOut {
    /// No admission hook lets the reading's key be entered from the keys held.
    NotAdmitted(NotAdmitted),
    /// It would be the first chord, and the note given, sounding there, lies outside the key's scale.
    OutsideFirstScale(HeardNote),
    /// No sign in the notes brings the key into play. What the search for one found from each key held is `OpensAfter::signs`.
    NoSign,
    /// It would begin again the chord that goes on.
    BeginsAgain,
    /// A pedal point under the chord before, held as not yet ended, moves on to the note after it in its line, and the new
    /// chord does not have its pitch class.
    PedalLeft(NoteInLine),
}

impl Reason for KeptOut {
    fn rule(&self) -> &'static str {
        match self {
            KeptOut::NotAdmitted(_) => "key.admits",
            KeptOut::OutsideFirstScale(_) => "key.opening_scale",
            KeptOut::NoSign => "key.sign",
            KeptOut::BeginsAgain => "chord.begins_again",
            KeptOut::PedalLeft(_) => "chord.ends_pedals",
        }
    }
}

/// After which exits, by their positions in `Exits::keys`, a new reading opens.
#[derive(Debug)]
pub struct OpensAfter {
    pub kept: OpenExits,
    pub left_out: Vec<(usize, KeptOut)>,
    /// What the searches for a sign of the reading's key found, which `KeyLetIn::Sign` and `KeptOut::NoSign` go by.
    pub signs: SignsFound,
}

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

/// Whether the key of an opening is let in after a class of exits, and why.
type LetIn = Result<(Admitted, KeyLetIn), KeptOut>;

/// The signs that bring in the key of one opening, or why there is none, as found so far.
#[derive(Debug, Default)]
pub struct SignsFound {
    signs: Vec<(SignAsked, Option<Sign>)>,
    /// For each of `signs`, what the search found or missed. It is kept apart, since the search reads the signs often and this
    /// never.
    why: Vec<Result<SignFound, NoSign>>,
}

impl SignsFound {
    /// Returns what was found from each key that the history of one exit holds or reads as held, up to the first sign. An exit
    /// whose history alone settles whether the key is let in has none.
    pub fn after<'a>(
        &'a self,
        exit: &'a KeyExit,
        key: Key,
    ) -> impl Iterator<Item = (Option<Key>, Result<SignFound, NoSign>)> + 'a {
        let mut is_found = false;
        exit.keys_read().map_while(move |held| {
            let found = self.get((held, comes_after_dominant(exit, key))).filter(|_| !is_found)?;
            is_found = found.is_ok();
            Some((held, found))
        })
    }

    fn get(&self, asked: SignAsked) -> Option<Result<SignFound, NoSign>> {
        self.signs.iter().position(|(other, _)| *other == asked).map(|place| self.why[place])
    }
}

/// Whether the last chord of an exit is a dominant of the key.
fn comes_after_dominant(exit: &KeyExit, key: Key) -> bool {
    exit.segment.is_some_and(|segment| is_dominant_of(segment.heard.chord, key))
}

/// All that a sign of an opening's key asks of the history: the key read as held, and whether the chord before is a dominant of
/// the opening's key.
type SignAsked = (Option<Key>, bool);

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
        let (keys, signs) = self.keys_let_in(classes, opening, moment, rules);
        let Decided { kept, left_out } = Decided::each(0..self.keys.len(), |&position| {
            let (admitted, key) = keys[classes.of[position] as usize]?;
            self.begins_anew(position, opening, moment)?;
            let before = self.gives_way(position, opening, moment)?;
            Ok(Opens { admitted, key, before })
        });
        OpensAfter { kept, left_out, signs }
    }

    /// Returns every reason that keeps a new reading from opening after an exit, in the order in which `opens_after`
    /// tests for them.
    #[cfg(test)]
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
            self.key_let_in(position, opening, moment, (settled, &mut None), &mut SignsFound::default())
                .err(),
            self.begins_anew(position, opening, moment).err(),
        ];
        let next = opening.reading.chord;
        let before = match self.rehears(position) {
            true => None,
            false => self.pedal_left(position, next, moment),
        };
        key.into_iter().flatten().chain(before).collect()
    }

    /// Returns what the tests of the opening's key find for each class of exits, with the signs found.
    fn keys_let_in(
        &self,
        classes: &KeyClasses,
        opening: &Opening,
        moment: &Moment,
        rules: &RuleSet,
    ) -> (Vec<LetIn>, SignsFound) {
        let admission: Vec<Result<Admitted, KeptOut>> =
            classes.key_sets.iter().map(|&exit| self.admission(exit, opening, rules)).collect();
        let key = opening.reading.function.key;
        let exits = || classes.groups.iter().flat_map(|group| &group.exits);
        let settle = || exits().map(|&exit| self.settled_key(exit, key, moment)).collect();
        let settled = self.settled_keys.get(key, settle);
        let mut keys = Vec::with_capacity(settled.len());
        let mut signs = SignsFound::default();
        for group in &classes.groups {
            let mut sign = None;
            let settled = &settled[keys.len()..];
            let let_in = |(&exit, &settled): (&usize, &Settled)| {
                let admitted = admission[group.key_set]?;
                Ok((admitted, self.key_let_in(exit, opening, moment, (settled, &mut sign), &mut signs)?))
            };
            keys.extend(group.exits.iter().zip(settled).map(let_in));
        }
        (keys, signs)
    }

    /// Tests whether the admission hooks let the reading open after the key, or another key, that an exit holds.
    fn admission(&self, position: usize, opening: &Opening, rules: &RuleSet) -> Result<Admitted, KeptOut> {
        let admitted = first_admitted(self.keys[position].keys_read(), &opening.reading, rules);
        found_or(admitted.map_err(KeptOut::NotAdmitted))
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
        signs: &mut SignsFound,
    ) -> Result<KeyLetIn, KeptOut> {
        settled.unwrap_or_else(|| {
            *sign.get_or_insert_with(|| {
                let sign = self.sign_in_notes(position, opening, moment, signs);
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
        let established = memory.play.established;
        memory.play.holds(key).then_some(Ok(match established.tonic == key.tonic {
            true => KeyLetIn::Held,
            false => KeyLetIn::InPlay,
        }))
    }

    /// Returns the sign in the notes that brings the opening's key into play after the history of one exit, from the
    /// key it holds or another key read as held (`Exits::read_keys_in_play`). `signs` holds what was found of the opening.
    fn sign_in_notes(
        &self,
        position: usize,
        opening: &Opening,
        moment: &Moment,
        signs: &mut SignsFound,
    ) -> Option<Sign> {
        let exit = &self.keys[position];
        let previous = exit.segment.map(|s| s.reading());
        let heard = (moment.slices, moment.index, &self.notes_ahead);
        let next = (&opening.reading, opening.bass);
        let after_dominant = comes_after_dominant(exit, opening.reading.function.key);
        exit.keys_read().find_map(|held| {
            let asked = (held, after_dominant);
            if let Some((_, sign)) = signs.signs.iter().find(|(other, _)| *other == asked) {
                return *sign;
            }
            let found = sign_of_heard(held, previous, next, heard);
            let sign = found.ok().map(|found| found.sign);
            signs.signs.push((asked, sign));
            signs.why.push(found);
            sign
        })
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
    /// not yet ended. A chord reheard gives way whatever these say.
    fn gives_way(&self, position: usize, opening: &Opening, moment: &Moment) -> Result<GivesWay, KeptOut> {
        let next = opening.reading.chord;
        if self.keys[position].segment.is_none() {
            return Ok(GivesWay::FirstChord);
        }
        let kept = || stops(self.pedal_left(position, next, moment));
        if self.rehears(position) {
            if fires::is_on() && kept().is_err() {
                self.print_rehearing(position, opening, moment);
            }
            return Ok(GivesWay::Reheard);
        }
        kept().map(|()| GivesWay::Ends)
    }

    fn pedal_left(&self, position: usize, next: Chord, moment: &Moment) -> Option<KeptOut> {
        let heard = &self.keys[position].segment.as_ref()?.heard;
        let at = (moment.slices, moment.index, &self.pending_lines);
        pedal_left(at, &heard.listening, next).map(KeptOut::PedalLeft)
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
