//! Parents chosen by the listener state each history leaves for what follows (see `search::listener::state`):
//! a new reading opens after every history that admits it, once for each state they leave. Histories that leave
//! the same state share the new segment: it opens after the first proposed (`Exits::first_of`), and the others
//! are kept as its pasts (see `merged`).

use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::{ChordHypothesisId, KeyHypothesisId};
use crate::engine::model::{ChordSegment, HeldBass, KeySegment};
use crate::engine::moment::Moment;
use crate::engine::parents::opens::OpenExits;
use crate::engine::search::Config;
use crate::engine::search::exits::{Exits, KeyExit, Predecessor};
use crate::engine::search::listener::keys::pivot_pending;
use crate::engine::search::listener::state::{ListenerState, state_of};
use crate::engine::search::listener::{fires, trace};
use crate::engine::search::proposals::Opening;
use crate::engine::search::segment_extension::{held_bass_by_pitch_class, held_bass_into_another_chord};
use crate::memory::key::play::{KeyPlay, KeysNow};
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use std::sync::MutexGuard;

/// The exits grouped by all that the merge at an opening reads of them:
/// the keys in play and the bass that may be held into the new segment (`MergedBy`).
/// The exits of one class are merged alike after every opening, so the state they leave is
/// looked up once for each class rather than once for each exit.
pub struct MergeClasses {
    /// For each exit, its class.
    of: Vec<u32>,
    /// For each class, the chord its exits' histories last heard, with the bass they hold into a segment of
    /// another chord (`held_bass_into_another_chord`); `None` at the start of the piece.
    basses: Vec<Option<(Chord, Option<HeldBass>)>>,
}

impl MergeClasses {
    fn of(exits: &Exits, moment: &Moment) -> MergeClasses {
        let mut basses = Vec::new();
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
        let class_of = |exit: &KeyExit| {
            let chord_hypothesis = exit.chord_hypothesis;
            let bass = bass_of(chord_hypothesis);
            let pivot = pivot_pending(moment.layers, exit.hypothesis, (moment.slices, moment.index));
            let read = (exit.memory.map(|memory| memory.play), bass, pivot);
            *index.entry(read).or_insert_with(|| {
                basses.push(bass);
                basses.len() as u32 - 1
            })
        };
        let of: Vec<u32> = exits.keys.iter().map(class_of).collect();
        MergeClasses { of, basses }
    }

    /// Returns the bass that the histories of a class hold into a segment of `chord` (`held_bass_by_pitch_class`).
    fn held_bass_into(&self, class: usize, chord: Chord) -> Option<HeldBass> {
        self.basses[class].and_then(|(previous, held)| (previous != chord).then_some(held).flatten())
    }
}

/// What histories must share to be merged at an opening in the search: the state
/// they leave, and what the tests of keys read of the keys in play before the opening (`Exits::keys_before_read`).
type MergedBy = (Option<ListenerState>, Option<(Option<Key>, bool, Option<Key>)>);

/// The states that the exits leave once one opening's reading opens after them, each found once for
/// the keys in play and the held bass that make it: within one opening, those are all that `state_of` reads that
/// differ from one exit to another. Finding the keys in play after a chord searches the notes for signs and
/// cadences, which would otherwise be done once for every exit.
struct StatesAfter<'a> {
    exits: &'a Exits,
    opening: &'a Opening,
    opened: &'a ChordSegment,
    moment: &'a Moment<'a>,
    /// What was found for this opening, or for all those of the slice with the same chord, which differ in nothing but the
    /// function: the events that bring keys in and out are read from the chord and the notes, not from how it is named.
    found: MutexGuard<'a, StatesFound>,
}

/// The states found at a slice, by the place of the opening's chord among those proposed and what differs from one exit to
/// another.
pub type StatesFound = FastHashMap<(usize, KeyPlay, Option<HeldBass>), ListenerState>;

impl StatesAfter<'_> {
    /// Returns the listener state that the history of one exit leaves, given the bass it holds into the opened
    /// segment, or `None` at the start of the piece.
    fn of(&mut self, position: usize, held_bass: Option<HeldBass>) -> Option<ListenerState> {
        let (exits, opening, opened, moment) = (self.exits, self.opening, self.opened, self.moment);
        debug_assert_eq!(held_bass, exits.held_bass_after(position, opened, moment));
        let play = exits.keys[position].memory.as_ref()?.play;
        let made_of = (opening.chord_index, play, held_bass);
        if let Some(&found) = self.found.get(&made_of) {
            let state = ListenerState { function: opening.reading.function, ..found };
            debug_assert_eq!(Some(state), exits.listener_state_after(position, opening, opened, moment));
            return Some(state);
        }
        let state = exits.state_with_held_bass(position, opening, opened, held_bass, moment)?;
        self.found.insert(made_of, state);
        Some(state)
    }
}

/// Where the parents a new reading opens after are chosen.
pub const PARENTS_CODE: &str = concat!(file!(), ":", line!());

impl Exits {
    /// Finds the parents of a new reading, one for each state left by the histories it opens after (`opens_after`),
    /// each with the other histories that leave its state as branches, best first.
    pub fn parents_by_state(
        &self,
        exits: &OpenExits,
        (opening, opened): (&Opening, &ChordSegment),
        moment: &Moment,
        config: &Config,
    ) -> Vec<(Predecessor, Vec<KeyHypothesisId>)> {
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut by_state: FastHashMap<MergedBy, usize> = FastHashMap::default();
        let mut found = self.states_found.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if trace::is_on() || fires::is_on() {
            // What brings a key in is told for each opening.
            found.clear();
        }
        let mut states = StatesAfter { exits: self, opening, opened, moment, found };
        let classes = self.merge_classes.get_or_init(|| MergeClasses::of(self, moment));
        let mut group_of_class: Vec<usize> = vec![usize::MAX; classes.basses.len()];
        for &(position, _) in exits.iter() {
            let fresh = groups.len();
            let class = classes.of[position] as usize;
            if group_of_class[class] == usize::MAX {
                let read = self.keys_before_read(position, opening, moment);
                let state = states.of(position, classes.held_bass_into(class, opened.chord));
                group_of_class[class] = *by_state.entry((state, read)).or_insert(fresh);
            }
            let group = group_of_class[class];
            if group == fresh {
                groups.push(Vec::new());
            }
            groups[group].push(position);
        }
        groups
            .into_iter()
            .map(|mut group| {
                config.listener_order.apply(&mut group, moment.index);
                self.first_of(group, exits)
            })
            .collect()
    }

    /// Returns the parent of a new reading among the histories that leave one state, with the others as its pasts in
    /// the order they were proposed: the first proposed. Which one it is decides nothing held or offered (docs/design/listener-state.md, "What the model leaves unranked").
    fn first_of(&self, group: Vec<usize>, exits: &OpenExits) -> (Predecessor, Vec<KeyHypothesisId>) {
        let first = group[0];
        let merged = group
            .into_iter()
            .filter(|&p| p != first && self.keys[p].hypothesis != KeyHypothesisId::NONE)
            .map(|p| self.keys[p].hypothesis)
            .collect();
        let exits = exits.as_slice();
        let place = exits.binary_search_by_key(&first, |(exit, _)| *exit).expect("it opens after the exit");
        (Predecessor { exit: first, opens: exits[place].1 }, merged)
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

    /// Returns the bass held into the opened segment from the last chord of the history of one exit, as the search holds it (`held_bass_by_pitch_class`).
    fn held_bass_after(
        &self,
        position: usize,
        opened: &crate::engine::model::ChordSegment,
        moment: &Moment,
    ) -> Option<HeldBass> {
        let chord_hypothesis = self.keys[position].chord_hypothesis;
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
}
