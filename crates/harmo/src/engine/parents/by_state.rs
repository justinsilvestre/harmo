//! Parents chosen by the state each history leaves for what follows (see `search::onward`), with no score cut:
//! a new reading opens after every history that admits it, once for each state they leave. Histories that leave
//! the same state share the new segment: it opens after the one that leads into it best, and the others are kept
//! as branches of its past (see `merged`), each with how much less well it led in. In the search that holds a
//! listener state, which computes no score, it opens after the first proposed (`Exits::first_of`).

use crate::engine::chord::listening::ChangeInPlay;
use crate::engine::fast_hash::FastHashMap;
use crate::engine::merged::Merged;
use crate::engine::model::{ChordHypothesisId, KeyHypothesisId, Reading};
use crate::engine::model::{ChordSegment, HeldBass, KeySegment};
use crate::engine::moment::Moment;
use crate::engine::parents::Level;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Config;
use crate::engine::search::cloud::may_open;
use crate::engine::search::exits::{Exits, KeyExit, Predecessor, begins_again, best_of};
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::listener::chord::{EntryRead, entry_read};
use crate::engine::search::listener::keys::pivot_pending;
use crate::engine::search::listener::state::{ListenerState, state_of};
use crate::engine::search::onward::{Readers, onward_state};
use crate::engine::search::proposals::{LayerScores, Opening};
use crate::engine::search::segment_extension::{
    held_bass_after, held_bass_by_pitch_class, held_bass_into_another_chord,
};
use crate::memory::key::KeyMemory;
use crate::memory::key::play::{KeyPlay, KeysNow};
use crate::rules::chord::condition::change::unsettled_at_opening;
use crate::rules::key::opening::rules_out_at;
use crate::rules::key::sign::{
    SignTest, is_borne_out, is_opening_chord, returns_to_key_before, sign_found, sign_of,
};
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use std::collections::HashMap;
use std::sync::Mutex;

/// The exits grouped by all that `Exits::has_sign` reads of them, so that each test is made once for a group
/// rather than once for each exit: first by every key read as held and the last reading, all that `sign_of`
/// reads, then within those by the keys in play and, outside the search that holds a listener state, what tells
/// whether a chord goes back to the key before.
pub struct SignClasses {
    /// For each set of keys read as held and last reading, the positions in `Exits::keys` of the exits in each finer group,
    /// in order.
    groups: Vec<Vec<Vec<usize>>>,
}

impl SignClasses {
    fn of(exits: &Exits, listener: bool) -> SignClasses {
        let mut groups: Vec<Vec<Vec<usize>>> = Vec::new();
        let mut outer: HashMap<_, usize> = HashMap::new();
        let mut inner: HashMap<_, (usize, usize)> = HashMap::new();
        for (position, exit) in exits.keys.iter().enumerate() {
            let held: Vec<Option<Key>> = exit.keys_read().map(|key| key.map(|key| key.key)).collect();
            let read_by_sign = (held, exit.segment.map(|s| s.reading()));
            let read_before = exit.memory.map(|memory| {
                let held = memory.held;
                (memory.play, (!listener).then(|| (held.before, is_borne_out(&held))))
            });
            let (group, members) = *inner.entry((read_by_sign.clone(), read_before)).or_insert_with(|| {
                let group = *outer.entry(read_by_sign).or_insert_with(|| {
                    groups.push(Vec::new());
                    groups.len() - 1
                });
                groups[group].push(Vec::new());
                (group, groups[group].len() - 1)
            });
            groups[group][members].push(position);
        }
        SignClasses { groups }
    }
}

/// What `Exits::settled_sign` reads of an opening for one exit (`SettledSigns`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum SettledRead {
    /// The opening's key: in the search that holds a listener state, after a history with keys in play, or at the
    /// start of the piece, where the moment's slice is read as well and is the same for every opening.
    Key(Key),
    /// The opening's key and chord: at the start of the piece, where the alternative that admits only a tonic or
    /// dominant opening chord is on.
    KeyAndChord(Key, Chord),
    /// The whole reading: outside the search that holds a listener state.
    Reading(Reading),
}

/// What `Exits::settled_sign` has found at this slice, for each exit asked about and what it read of the opening.
/// The openings of a slice share keys far more often than readings, so most are answered here.
#[derive(Default)]
pub struct SettledSigns {
    found: Mutex<FastHashMap<(usize, SettledRead), Option<bool>>>,
}

impl SettledSigns {
    /// Returns what was found for an exit and what it read, if anything was found yet.
    fn get(&self, read: (usize, SettledRead)) -> Option<Option<bool>> {
        self.lock().get(&read).copied()
    }

    fn insert(&self, read: (usize, SettledRead), settled: Option<bool>) {
        self.lock().insert(read, settled);
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, FastHashMap<(usize, SettledRead), Option<bool>>> {
        self.found.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// The exits grouped by all that the merge at an opening reads of them in the search that holds a listener state:
/// the keys in play, the bass that may be held into the new segment, and what the test of a new chord's entry
/// reads (`MergedBy`). The exits of one class are merged alike after every opening, so the state they leave is
/// looked up once for each class rather than once for each exit.
pub struct MergeClasses {
    /// For each exit, its class.
    of: Vec<u32>,
    /// For each class, the chord its exits' histories last heard, with the bass they hold into a segment of
    /// another chord (`held_bass_into_another_chord`); `None` at the start of the piece.
    basses: Vec<Option<(Chord, Option<HeldBass>)>>,
    /// For each class, with `listener_change_unsettled`, the change still in play over the chord its exits'
    /// histories last heard, which the test of an opening after it reads (`unsettled_at_opening`).
    changes: Vec<Option<ChangeInPlay>>,
}

impl MergeClasses {
    fn of(exits: &Exits, entries: Option<&[EntryRead]>, moment: &Moment) -> MergeClasses {
        let mut basses = Vec::new();
        let mut changes = Vec::new();
        let unsettled = is_on(Alternative::ChangeUnsettled);
        let mut index: FastHashMap<_, u32> = FastHashMap::default();
        let mut found: FastHashMap<ChordHypothesisId, Option<(Chord, Option<HeldBass>)>> =
            FastHashMap::default();
        let mut bass_of = |chord_hypothesis: ChordHypothesisId| {
            *found.entry(chord_hypothesis).or_insert_with(|| {
                (chord_hypothesis != ChordHypothesisId::NONE).then(|| {
                    let previous = &moment.layers.chord.get(chord_hypothesis).unit;
                    (previous.chord, held_bass_into_another_chord(previous, moment))
                })
            })
        };
        let mut class_of = |position: usize, exit: &KeyExit| {
            let chord_hypothesis = exits.chords[exit.chord_exit].chord_hypothesis;
            let bass = bass_of(chord_hypothesis);
            let change = (unsettled && chord_hypothesis != ChordHypothesisId::NONE)
                .then(|| moment.layers.chord.get(chord_hypothesis).unit.listening.change)
                .flatten();
            let pivot = pivot_pending(moment.layers, exit.hypothesis, (moment.slices, moment.index));
            let read =
                (exit.memory.map(|memory| memory.play), bass, entries.map(|e| e[position]), pivot, change);
            *index.entry(read).or_insert_with(|| {
                basses.push(bass);
                changes.push(change);
                basses.len() as u32 - 1
            })
        };
        let of: Vec<u32> = exits.keys.iter().enumerate().map(|(p, exit)| class_of(p, exit)).collect();
        MergeClasses { of, basses, changes }
    }

    /// Reports whether the histories of a class may not open `chord` at the moment's slice, their change still in
    /// play (`unsettled_at_opening`).
    fn unsettled_before(&self, class: usize, chord: Chord, moment: &Moment) -> bool {
        match (self.basses[class], self.changes[class]) {
            (Some((before, _)), Some(change)) => {
                unsettled_at_opening(moment.slices, moment.index, before, change, chord, false)
            }
            _ => false,
        }
    }

    /// Returns the bass that the histories of a class hold into a segment of `chord` (`held_bass_by_pitch_class`).
    fn held_bass_into(&self, class: usize, chord: Chord) -> Option<HeldBass> {
        self.basses[class].and_then(|(previous, held)| (previous != chord).then_some(held).flatten())
    }
}

/// What histories must share to be merged at an opening in the search that holds a listener state: the state
/// they leave, what the test of a new chord's entry reads of them, what the tests of keys read of the keys in
/// play before the opening (`Exits::keys_before_read`), and whether a change still in play rules the opening out
/// after them (`unsettled_at_opening`).
type MergedBy = (Option<ListenerState>, Option<EntryRead>, Option<(Option<Key>, bool, Option<Key>)>, bool);

/// The listener states that the exits leave once one opening's reading opens after them, each found once for
/// the keys in play and the held bass that make it: within one opening, those are all that `state_of` reads that
/// differ from one exit to another. Finding the keys in play after a chord searches the notes for signs and
/// cadences, which would otherwise be done once for every exit.
struct StatesAfter<'a> {
    exits: &'a Exits,
    opening: &'a Opening,
    opened: &'a ChordSegment,
    moment: &'a Moment<'a>,
    found: FastHashMap<(KeyPlay, Option<HeldBass>), ListenerState>,
}

impl StatesAfter<'_> {
    /// Returns the listener state that the history of one exit leaves, given the bass it holds into the opened
    /// segment, or `None` at the start of the piece.
    fn of(&mut self, position: usize, held_bass: Option<HeldBass>) -> Option<ListenerState> {
        let (exits, opening, opened, moment) = (self.exits, self.opening, self.opened, self.moment);
        debug_assert_eq!(held_bass, exits.held_bass_after(position, opened, moment));
        let play = exits.keys[position].memory.as_ref()?.play;
        let made_of = (play, held_bass);
        if let Some(&state) = self.found.get(&made_of) {
            debug_assert_eq!(Some(state), exits.listener_state_after(position, opening, opened, moment));
            return Some(state);
        }
        let state = exits.state_with_held_bass(position, opening, opened, held_bass, moment)?;
        self.found.insert(made_of, state);
        Some(state)
    }
}

impl Exits {
    /// Reports whether the chord `opened` may begin after an exit by the pedals above the bass its chord held as
    /// not yet ended (`unresolved::ends_pedals`).
    fn ends_pedals(&self, position: usize, opened: &ChordSegment, moment: &Moment) -> bool {
        let Some(segment) = self.keys[position].segment.as_ref() else { return true };
        let listening = &segment.heard.listening;
        crate::rules::chord::condition::unresolved::ends_pedals(
            moment.slices,
            moment.index,
            listening,
            opened.chord,
        )
    }

    /// Finds the parents of a new reading, one for each state left by the histories that admit it,
    /// each with the other histories that leave its state as branches, best first.
    pub fn parents_by_state(
        &self,
        opening: &Opening,
        opened: &crate::engine::model::ChordSegment,
        moment: &Moment,
        (rules, config): (&RuleSet, &Config),
    ) -> Vec<(Predecessor, Vec<Merged>)> {
        let readers = Readers::of(rules);
        let (needs_sign, listener) = (config.key_entry_sign, config.listener_state);
        let may_open = |p: usize| {
            let exit = &self.keys[p];
            let marks = moment.layers.cloud.get(exit.hypothesis.0 as usize).copied().unwrap_or(0);
            may_open(marks, exit.segment.map(|s| s.function.key), opening.reading.function.key)
                && !begins_again_traced(exit.segment.as_ref(), opening, moment, listener)
        };
        let barred = |p: usize| Predecessor { exit: p, score: LayerScores::BARRED, level: Level::Beam };
        let mut scored: Vec<Predecessor> = (0..self.keys.len()).map(barred).collect();
        let mut admitted: Vec<bool> = vec![false; self.keys.len()];
        let classes = self.sign_classes.get_or_init(|| SignClasses::of(self, listener));
        for group in &classes.groups {
            let mut in_notes: Option<bool> = None;
            for members in group {
                let first = members[0];
                let mut sign_in_notes =
                    || *in_notes.get_or_insert_with(|| self.sign_in_notes(first, opening, moment));
                let settled = || self.remembered_settled_sign(first, opening, (moment, listener));
                if needs_sign && !settled().unwrap_or_else(&mut sign_in_notes) {
                    continue;
                }
                for &p in members.iter().filter(|&&p| may_open(p)) {
                    match listener {
                        true => {
                            admitted[p] =
                                self.leads_in(p, opening, rules) && self.ends_pedals(p, opened, moment)
                        }
                        false => {
                            scored[p] = self.lead_in(p, opening, moment, rules);
                            admitted[p] = scored[p].score.total().is_finite();
                        }
                    }
                }
            }
        }
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut by_print: HashMap<u64, usize> = HashMap::new();
        let mut by_state: FastHashMap<MergedBy, usize> = FastHashMap::default();
        let entries = (listener && config.chord_entry).then(|| self.entries_read(moment));
        let mut states = StatesAfter { exits: self, opening, opened, moment, found: FastHashMap::default() };
        let classes =
            listener.then(|| self.merge_classes.get_or_init(|| MergeClasses::of(self, entries, moment)));
        let mut group_of_class: Vec<usize> = vec![usize::MAX; classes.map_or(0, |c| c.basses.len())];
        for position in (0..self.keys.len()).filter(|&p| admitted[p]) {
            let fresh = groups.len();
            let group = match classes {
                Some(classes) => {
                    let class = classes.of[position] as usize;
                    if group_of_class[class] == usize::MAX {
                        let entry = entries.map(|entries| entries[position]);
                        let read = self.keys_before_read(position, opening, moment);
                        let state = states.of(position, classes.held_bass_into(class, opened.chord));
                        let unsettled = classes.unsettled_before(class, opened.chord, moment);
                        group_of_class[class] =
                            *by_state.entry((state, entry, read, unsettled)).or_insert(fresh);
                    }
                    group_of_class[class]
                }
                None => *by_print
                    .entry(self.state_after(position, opening, opened.chord, (moment, &readers)))
                    .or_insert(fresh),
            };
            if group == fresh {
                groups.push(Vec::new());
            }
            groups[group].push(position);
        }
        if listener {
            return groups
                .into_iter()
                .map(|mut group| {
                    config.listener_order.apply(&mut group, moment.index);
                    self.first_of(group)
                })
                .collect();
        }
        let follows = |p: &Predecessor| self.chords[self.keys[p.exit].chord_exit].follows_bass;
        let branches = |group: Vec<usize>| {
            let best = best_of(&scored, &mut group.iter().copied(), &follows).expect("a group has members");
            let total = scored[best].score.total();
            let mut merged: Vec<Merged> = group
                .into_iter()
                .filter(|&p| p != best && self.keys[p].hypothesis != KeyHypothesisId::NONE)
                .map(|p| Merged {
                    hypothesis: self.keys[p].hypothesis,
                    deficit: total - scored[p].score.total(),
                })
                .collect();
            merged.sort_by(|a, b| a.deficit.total_cmp(&b.deficit));
            (Predecessor { level: Level::Beam, ..scored[best] }, merged)
        };
        groups.into_iter().map(branches).collect()
    }

    /// Returns the parent of a new reading among the histories that leave one state, in the search that holds a
    /// listener state, with the others as its pasts in the order they were proposed: the first proposed. Which one
    /// it is decides nothing held or offered (docs/design/listener-state.md, "What the model leaves to score").
    fn first_of(&self, group: Vec<usize>) -> (Predecessor, Vec<Merged>) {
        let first = group[0];
        let merged = group
            .into_iter()
            .filter(|&p| p != first && self.keys[p].hypothesis != KeyHypothesisId::NONE)
            .map(|p| Merged::unscored(self.keys[p].hypothesis))
            .collect();
        (Predecessor { exit: first, score: LayerScores::default(), level: Level::Beam }, merged)
    }

    /// Returns what the tests of a chord named in a key out of play and of the opening reading
    /// (`search::listener::keys`, `search::listener::opening`) read of the keys in play before the opening, which
    /// the state after it leaves out: the opening reading while no sign has settled it, and whether the reading's
    /// key is in play. Histories that leave the same state are merged only where these read the same of them.
    pub(crate) fn keys_before_read(
        &self,
        position: usize,
        opening: &Opening,
        moment: &Moment,
    ) -> Option<(Option<Key>, bool, Option<Key>)> {
        let play = self.keys[position].memory.as_ref()?.play;
        let pivot =
            pivot_pending(moment.layers, self.keys[position].hypothesis, (moment.slices, moment.index));
        Some((play.opening.then_some(play.established), play.holds(opening.reading.function.key), pivot))
    }

    /// Returns, for each exit, what the test of a new chord's entry reads of its history. Histories that leave the
    /// same state are merged only where this test reads the same of them, since it is made after the merge, on
    /// the history held for the state.
    pub(crate) fn entries_read(&self, moment: &Moment) -> &[EntryRead] {
        let mut found: FastHashMap<Option<Chord>, EntryRead> = FastHashMap::default();
        let mut read = |exit: &KeyExit| {
            let chord = exit.segment.map(|segment| segment.heard.chord);
            *found.entry(chord).or_insert_with(|| entry_read(moment, exit.hypothesis))
        };
        self.entries.get_or_init(|| self.keys.iter().map(&mut read).collect())
    }

    /// Reports whether a sign in the notes brings the opening's key into play after the history of one exit.
    /// In the search that holds a listener state, before any key is held the keys whose scale holds the notes
    /// are in play (`rules::key::opening`), and a key in play needs no sign (`memory::key::play`).
    pub(crate) fn has_sign(
        &self,
        position: usize,
        opening: &Opening,
        (moment, listener): (&Moment, bool),
    ) -> bool {
        let settled = self.settled_sign(position, opening, (moment, listener));
        settled.unwrap_or_else(|| self.sign_in_notes(position, opening, moment))
    }

    /// Returns what `settled_sign` returns, found once at the slice for each exit and what it reads of the
    /// opening (`SettledRead`). This assumes that one `Exits` is read at one moment only.
    fn remembered_settled_sign(
        &self,
        position: usize,
        opening: &Opening,
        (moment, listener): (&Moment, bool),
    ) -> Option<bool> {
        let read = (position, self.settled_sign_read(position, opening, listener));
        if let Some(settled) = self.settled_signs.get(read) {
            return settled;
        }
        let settled = self.settled_sign(position, opening, (moment, listener));
        self.settled_signs.insert(read, settled);
        settled
    }

    /// Returns what `settled_sign` reads of the opening for the history of one exit.
    fn settled_sign_read(&self, position: usize, opening: &Opening, listener: bool) -> SettledRead {
        let (reading, key) = (opening.reading, opening.reading.function.key);
        match (listener, self.keys[position].memory.is_none()) {
            (false, _) => SettledRead::Reading(reading),
            (true, true) if is_on(Alternative::OpeningTonicDominant) => {
                SettledRead::KeyAndChord(key, reading.chord)
            }
            (true, _) => SettledRead::Key(key),
        }
    }

    /// Reports what `has_sign` reports where the history alone settles it, or `None` where the notes must be
    /// searched for a sign.
    fn settled_sign(
        &self,
        position: usize,
        opening: &Opening,
        (moment, listener): (&Moment, bool),
    ) -> Option<bool> {
        let exit = &self.keys[position];
        let key = opening.reading.function.key;
        if listener && exit.memory.is_none() {
            if is_on(Alternative::OpeningTonicDominant) {
                return Some(is_opening_chord(opening.reading.chord, key));
            }
            return Some(!rules_out_at(key, moment.slices, moment.index));
        }
        let holds = |memory: &KeyMemory| match is_on(Alternative::LocalNeedsSign) {
            true => memory.play.established.tonic == key.tonic,
            false => memory.play.holds(key),
        };
        if listener && exit.memory.as_ref().is_some_and(holds) {
            return Some(true);
        }
        let returns = |memory: &KeyMemory| returns_to_key_before(&memory.held, &opening.reading);
        if !listener && exit.memory.as_ref().is_some_and(returns) {
            return Some(false);
        }
        None
    }

    /// Reports whether a sign in the notes brings the opening's key into play after the history of one exit, from
    /// the key it holds or another key read as held (`Exits::read_keys_in_play`).
    fn sign_in_notes(&self, position: usize, opening: &Opening, moment: &Moment) -> bool {
        let exit = &self.keys[position];
        let previous = exit.segment.map(|s| s.reading());
        let signed = |held: Option<Key>| {
            sign_of(held, previous, (&opening.reading, opening.bass), (moment.slices, moment.index)).is_some()
        };
        exit.keys_read().any(|held| signed(held.map(|held| held.key)))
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
        for held in exit.keys_read().flatten().map(|held| held.key) {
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

    /// Returns the listener state that the history of one exit leaves once the opening's reading opens after it
    /// (see `search::listener::state`), or `None` at the start of the piece.
    pub(crate) fn listener_state_after(
        &self,
        position: usize,
        opening: &Opening,
        opened: &crate::engine::model::ChordSegment,
        moment: &Moment,
    ) -> Option<ListenerState> {
        let held_bass = self.held_bass_after(position, opened, moment);
        self.state_with_held_bass(position, opening, opened, held_bass, moment)
    }

    /// Returns what `listener_state_after` returns, given the bass the history holds into the opened segment.
    fn state_with_held_bass(
        &self,
        position: usize,
        opening: &Opening,
        opened: &ChordSegment,
        held_bass: Option<HeldBass>,
        moment: &Moment,
    ) -> Option<ListenerState> {
        let memory = self.keys[position].memory.as_ref()?;
        let mut segment = KeySegment { heard: *opened, function: opening.reading.function };
        segment.heard.held_bass = held_bass;
        let before = KeysNow::opening(memory.play, opened.chord);
        Some(state_of(&segment, before, moment.slices).0)
    }

    /// Returns the bass held into the opened segment from the last chord of the history of one exit, as the search
    /// that holds a listener state holds it (`held_bass_by_pitch_class`).
    fn held_bass_after(
        &self,
        position: usize,
        opened: &crate::engine::model::ChordSegment,
        moment: &Moment,
    ) -> Option<HeldBass> {
        let chord_hypothesis = self.chords[self.keys[position].chord_exit].chord_hypothesis;
        (chord_hypothesis != ChordHypothesisId::NONE)
            .then(|| {
                held_bass_by_pitch_class(
                    &moment.layers.chord.get(chord_hypothesis).unit,
                    opened.chord,
                    moment,
                )
            })
            .flatten()
    }

    /// Returns the state that the history of one exit leaves once the opening's reading opens after it.
    pub(crate) fn state_after(
        &self,
        position: usize,
        opening: &Opening,
        chord: crate::theory::chord::Chord,
        (moment, readers): (&Moment, &Readers),
    ) -> u64 {
        let exit = &self.keys[position];
        let (Some(segment), Some(memory)) = (exit.segment.as_ref(), exit.memory.as_ref()) else { return 0 };
        let chord_hypothesis = self.chords[exit.chord_exit].chord_hypothesis;
        let held_bass = (chord_hypothesis != ChordHypothesisId::NONE)
            .then(|| held_bass_after(&moment.layers.chord.get(chord_hypothesis).unit, chord, moment))
            .flatten();
        onward_state((moment, readers), (segment, memory), &opening.reading, held_bass)
    }
}

/// Reports `begins_again`, and prints, with `HARMO_LISTENER_FIRES` set, each place where the chord held would
/// otherwise have begun again and goes on instead, as `FIRE begin START AT KEY`: the chord began at START and would
/// have begun again at AT, in quarter notes, in the key KEY.
fn begins_again_traced(
    last: Option<&KeySegment>,
    opening: &Opening,
    moment: &Moment,
    listener: bool,
) -> bool {
    let again = begins_again(last, opening, listener);
    if again && crate::engine::search::listener::fires::is_on() && !begins_again(last, opening, false) {
        let start = last.map_or(0.0, |last| moment.slices[last.heard.start as usize].start);
        let key = opening.reading.function.key.name().replace(' ', "_");
        eprintln!("FIRE begin {start} {} {key}", moment.slice().start);
    }
    again
}
