//! How the places of keys came to be held, found once for each and shared where it is the same.

use super::{By, Confirmation, From, Held, KeyEvent, KeyTurn, Latest};
use crate::engine::fast_hash::FastHashMap;
use std::hash::Hash;
use std::sync::Arc;

/// Values that are kept once each, by number.
struct Shared<T> {
    all: Vec<Arc<T>>,
    numbers: FastHashMap<Arc<T>, u32>,
}

impl<T> Default for Shared<T> {
    fn default() -> Shared<T> {
        Shared { all: Vec::new(), numbers: FastHashMap::default() }
    }
}

impl<T: Eq + Hash> Shared<T> {
    fn number(&mut self, value: T) -> u32 {
        if let Some(&known) = self.numbers.get(&value) {
            return known;
        }
        let (value, number) = (Arc::new(value), self.all.len() as u32);
        self.all.push(value.clone());
        self.numbers.insert(value, number);
        number
    }

    fn get(&self, number: u32) -> &T {
        &self.all[number as usize]
    }
}

/// How a place, or several, came to be held, over all the ways there.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Came {
    By(Events),
    /// No event is found on any way, and the last of them is lost before this slice.
    Lost {
        at: usize,
    },
}

/// The latest events by which places came to be held.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Events {
    /// The slice of the events, where the ways are followed no further, or 0 where the key was possible from the start. The
    /// answers for places of different slices are put together by it.
    at: usize,
    /// The numbers of the events, in order.
    events: Vec<u32>,
    /// The confirmations, each with the number of how its cadence came to be open. The cadences of one confirmation are
    /// asked about together, and only the latest of all are told, so each answer is kept with its slice.
    confirmed: Vec<(Confirmation, u32)>,
    /// Whether some other way goes on further back.
    stood_before: bool,
}

/// Where a place comes from at one slice, on every way there.
#[derive(Default)]
pub(super) struct Step {
    before: Vec<Held>,
    events: Vec<u32>,
    confirmed: Vec<(Confirmation, Held)>,
}

impl Step {
    pub(super) fn add(&mut self, from: From, found: &mut Found) {
        match from {
            // The possibilities of one interpretation often come from the same place.
            From::Before(held) if self.before.last() == Some(&held) => {}
            From::Before(held) => self.before.push(held),
            From::By(event) => self.events.push(found.events.number(event)),
            From::Confirmed(what, held) => self.confirmed.push((what, held)),
        }
    }

    /// The places of the slice before whose answers are needed: where an event is heard, only the cadences confirmed.
    pub(super) fn asks(&self) -> impl Iterator<Item = Held> + '_ {
        let before = if self.events.is_empty() { &self.before[..] } else { &[] };
        before.iter().copied().chain(self.confirmed.iter().map(|&(_, held)| held))
    }
}

/// What has been found so far.
#[derive(Default)]
pub(super) struct Found {
    events: Shared<KeyEvent>,
    came: Shared<Came>,
    of: FastHashMap<Held, u32>,
    /// The latest turn of the local key in a place to its mode, on the ways back to an event, given by its number.
    turns: FastHashMap<(Held, u32), Option<Turn>>,
}

/// A turn of a local key, with the place at which it was found.
type Turn = (KeyTurn, Held);

impl Found {
    pub(super) fn has(&self, held: &Held) -> bool {
        self.of.contains_key(held)
    }

    pub(super) fn number_of(&mut self, event: &KeyEvent) -> u32 {
        self.events.numbers.get(event).copied().unwrap_or_else(|| self.events.number(event.clone()))
    }

    /// Whether an event, given by its number, is one of the latest by which a place already found came to be held.
    pub(super) fn came_by(&self, held: Held, event: u32) -> bool {
        matches!(self.came.get(self.of[&held]), Came::By(by) if by.events.contains(&event))
    }

    pub(super) fn turn_of(&self, held: Held, event: u32) -> Option<Option<Turn>> {
        self.turns.get(&(held, event)).copied()
    }

    pub(super) fn keep_turn(&mut self, held: Held, event: u32, turn: Option<Turn>) {
        self.turns.insert((held, event), turn);
    }

    /// The latest of the turns kept for several places, and of those at one slice the one found at the first place.
    pub(super) fn last_turn(&self, places: &[Held], event: u32) -> Option<Turn> {
        let turns = places.iter().filter_map(|&held| self.turn_of(held, event)?);
        turns.min_by_key(|(turn, (id, place))| (std::cmp::Reverse(turn.at), id.0, *place))
    }

    pub(super) fn keep(&mut self, held: Held, came: Came) {
        let number = self.came.number(came);
        self.of.insert(held, number);
    }

    /// How a place came to be held after a slice, from the answers for the places before it.
    pub(super) fn after(&mut self, at: usize, step: Step) -> Came {
        let Step { before, mut events, confirmed } = step;
        let mut cadences: Vec<(Confirmation, Vec<Held>)> = Vec::new();
        for (what, held) in confirmed {
            match cadences.iter_mut().find(|(other, _)| *other == what) {
                Some((_, all)) => all.push(held),
                None => cadences.push((what, vec![held])),
            }
        }
        let mut confirmed: Vec<(Confirmation, u32)> = Vec::new();
        for (what, held) in cadences {
            let came = self.of_all(&held);
            if matches!(came, Came::By(_)) {
                confirmed.push((what, self.came.number(came)));
            }
        }
        if events.is_empty() && confirmed.is_empty() {
            return match before.is_empty() {
                true => Came::Lost { at },
                false => self.of_all(&before),
            };
        }
        events.sort_unstable();
        events.dedup();
        confirmed.sort_unstable_by_key(|(what, _)| what.order());
        let heard = events
            .iter()
            .map(|&event| self.events.get(event).at)
            .chain(confirmed.iter().map(|(what, _)| what.at));
        let heard = heard.max().unwrap_or(at);
        debug_assert!(
            heard == at || (heard, before.len()) == (0, 0),
            "an event is told at the slice that decides it"
        );
        Came::By(Events { at: heard, events, confirmed, stood_before: !before.is_empty() })
    }

    /// How several places, all found, came to be held.
    pub(super) fn of_all(&mut self, places: &[Held]) -> Came {
        let mut numbers: Vec<u32> = places.iter().map(|held| self.of[held]).collect();
        self.joined(&mut numbers)
    }

    /// The answer for several places together: the latest events. On the ways of the
    /// others the key stood so before.
    fn joined(&mut self, numbers: &mut Vec<u32>) -> Came {
        numbers.sort_unstable();
        numbers.dedup();
        let each = || numbers.iter().map(|&number| self.came.get(number));
        if let [only] = numbers[..] {
            return self.came.get(only).clone();
        }
        let latest = each().filter_map(|came| if let Came::By(by) = came { Some(by.at) } else { None }).max();
        let Some(at) = latest else {
            let lost = each().map(|came| if let Came::Lost { at } = came { *at } else { usize::MAX });
            return Came::Lost { at: lost.min().unwrap_or(0) };
        };
        let mut joined = Events { at, events: Vec::new(), confirmed: Vec::new(), stood_before: false };
        for came in each() {
            match came {
                Came::By(by) if by.at == at => {
                    joined.events.extend(&by.events);
                    joined.confirmed.extend(&by.confirmed);
                    joined.stood_before |= by.stood_before;
                }
                Came::By(_) => joined.stood_before = true,
                Came::Lost { at: lost } => joined.stood_before |= *lost < at,
            }
        }
        joined.events.sort_unstable();
        joined.events.dedup();
        joined.confirmed.sort_unstable_by_key(|(what, _)| what.order());
        let all = std::mem::take(&mut joined.confirmed);
        for of_one in all.chunk_by(|(a, _), (b, _)| a == b) {
            let mut cadences: Vec<u32> = of_one.iter().map(|&(_, cadence)| cadence).collect();
            let cadence = self.joined(&mut cadences);
            joined.confirmed.push((of_one[0].0, self.came.number(cadence)));
        }
        Came::By(joined)
    }

    /// The events of an answer.
    fn events_of(&self, came: &Came) -> Vec<KeyEvent> {
        let Came::By(Events { events, confirmed, .. }) = came else { return Vec::new() };
        let mut told: Vec<KeyEvent> = events.iter().map(|&event| self.events.get(event).clone()).collect();
        for &(Confirmation { at, key, instead_of: held }, cadences) in confirmed {
            told.extend(self.events_of(self.came.get(cadences)).into_iter().map(|cadence| {
                let by = By::Confirmed { cadence: Box::new(cadence) };
                KeyEvent { at, key, held, heard: None, by }
            }));
        }
        told
    }

    pub(super) fn told(&self, came: &Came) -> Latest {
        let mut events = self.events_of(came);
        events.sort_by_cached_key(KeyEvent::place);
        let stood_before = matches!(came, Came::By(Events { stood_before: true, .. }));
        Latest { events: Arc::new(events), stood_before }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{KeyAccounts, Place, Steps};
    use super::*;
    use crate::engine::model::KeyHypothesisId;
    use crate::engine::search::fixture::at_each_slice;
    use crate::theory::key::{Key, Mode};
    use std::cmp::Ordering;

    /// The latest events by which places came to be held, found by following all of them back together, those of the latest
    /// slice first.
    fn followed_together(accounts: &KeyAccounts, mut places: Vec<Held>) -> (Vec<KeyEvent>, bool) {
        // A key possible from the start came in before any that an event brought in.
        let mut from_start: Vec<KeyEvent> = Vec::new();
        while let Some(slice) = places.iter().map(|held| accounts.slice_of(held.0)).max() {
            let (now, before): (Vec<Held>, Vec<Held>) =
                places.into_iter().partition(|held| accounts.slice_of(held.0) == slice);
            places = before;
            let mut found = Found::default();
            let mut all = Step::default();
            for held in now {
                let ways = accounts.ways(held.0, &mut Steps::default()).unwrap();
                let step = accounts.step(held, &ways, &mut found);
                all.before.extend(step.before);
                all.events.extend(step.events);
                all.confirmed.extend(step.confirmed);
            }
            all.events.sort_unstable();
            all.events.dedup();
            let events = all.events.iter().map(|&number| found.events.get(number).clone());
            let (start, mut events): (Vec<KeyEvent>, Vec<KeyEvent>) =
                events.partition(|event| event.by == By::Start);
            from_start
                .extend(start.into_iter().filter(|event| !from_start.contains(event)).collect::<Vec<_>>());
            let mut told: Vec<Confirmation> = Vec::new();
            for &(what, _) in &all.confirmed {
                if told.contains(&what) {
                    continue;
                }
                told.push(what);
                let cadences = all.confirmed.iter().filter(|(other, _)| *other == what);
                let (cadences, _) = followed_together(accounts, cadences.map(|&(_, held)| held).collect());
                let Confirmation { at, key, instead_of: held } = what;
                events.extend(cadences.into_iter().map(|cadence| {
                    let by = By::Confirmed { cadence: Box::new(cadence) };
                    KeyEvent { at, key, held, heard: None, by }
                }));
            }
            places.extend(all.before);
            places.sort_unstable_by_key(|&(id, place)| (id.0, place));
            places.dedup();
            if !events.is_empty() {
                events.sort_by_cached_key(KeyEvent::place);
                return (events, !places.is_empty() || !from_start.is_empty());
            }
        }
        from_start.sort_by_cached_key(KeyEvent::place);
        (from_start, false)
    }

    #[test]
    fn the_answers_for_single_places_give_what_following_them_together_does() {
        let mut stood_before = 0;
        at_each_slice(|moment, held, _| {
            let accounts = KeyAccounts::new(moment.layers, moment.slices);
            let places_of = |ids: &[KeyHypothesisId], tonic| -> Vec<Held> {
                ids.iter().flat_map(|&id| accounts.stands(id, tonic).1).collect()
            };
            let mut some: Vec<KeyHypothesisId> = held.iter().copied().step_by(3).collect();
            let earlier = moment.index.checked_sub(3).and_then(|slice| moment.layers.key.ranking(slice));
            some.extend(earlier.into_iter().flat_map(|held| held.iter()).step_by(3));
            for tonic in -6..=6 {
                for places in [places_of(held, tonic), places_of(&some, tonic)] {
                    let latest = accounts.latest(&places).unwrap();
                    let (events, before) = followed_together(&accounts, places);
                    assert_eq!((&*latest.events, latest.stood_before), (&events, before));
                    stood_before += usize::from(before);
                }
            }
            let open = |&id: &KeyHypothesisId| accounts.keys(id).play.cadence_open;
            let cadences: Vec<Held> =
                held.iter().copied().filter(open).map(|id| (id, Place::Cadence)).collect();
            let latest = accounts.latest(&cadences).unwrap();
            assert_eq!(*latest.events, followed_together(&accounts, cadences).0);
        });
        assert!(stood_before > 0);
    }

    #[test]
    fn of_the_cadences_that_one_event_confirms_only_the_latest_are_told() {
        let mut found = Found::default();
        let key = Key::new(0, Mode::Major);
        let what = Confirmation { at: 9, key, instead_of: Key::new(1, Mode::Major) };
        let mut confirmed_after = |at: usize| {
            let cadence = KeyEvent { at, key, held: what.instead_of, heard: None, by: By::Cadence(None) };
            let events = vec![found.events.number(cadence)];
            let open = Came::By(Events { at, events, confirmed: vec![], stood_before: false });
            let confirmed = vec![(what, found.came.number(open))];
            let came = Came::By(Events { at: 9, events: vec![], confirmed, stood_before: false });
            found.came.number(came)
        };
        let mut numbers = vec![confirmed_after(4), confirmed_after(7), confirmed_after(7)];
        let joined = found.joined(&mut numbers);
        let told = found.told(&joined);
        let [KeyEvent { at: 9, by: By::Confirmed { cadence }, .. }] = &told.events[..] else {
            panic!("{:?}", told.events)
        };
        assert_eq!((cadence.at, told.stood_before), (7, false));
    }

    #[test]
    fn a_key_that_came_in_earlier_on_another_way_stood_before_wherever_the_interpretations_are_stored() {
        let mut earlier_told = 0;
        at_each_slice(|moment, held, _| {
            let accounts = KeyAccounts::new(moment.layers, moment.slices);
            let earlier = moment.index.checked_sub(3).and_then(|slice| moment.layers.key.ranking(slice));
            let earlier: Vec<KeyHypothesisId> = earlier.map(|held| held.iter().collect()).unwrap_or_default();
            for (&id, tonic) in held.iter().take(20).flat_map(|id| (-6..=6).map(move |tonic| (id, tonic))) {
                let places = accounts.stands(id, tonic).1;
                let alone = accounts.latest(&places).unwrap();
                for &other in earlier.iter().take(20) {
                    let others = accounts.stands(other, tonic).1;
                    let of_other = accounts.latest(&others).unwrap();
                    let (Some(a), Some(b)) = (alone.events.first(), of_other.events.first()) else {
                        continue;
                    };
                    let both = accounts.latest(&[&places[..], &others[..]].concat()).unwrap();
                    assert!(both.events.iter().all(|event| event.at == a.at.max(b.at)));
                    match a.at.cmp(&b.at) {
                        Ordering::Greater => {
                            assert_eq!((&both.events, both.stood_before), (&alone.events, true))
                        }
                        Ordering::Less => {
                            assert_eq!((&both.events, both.stood_before), (&of_other.events, true))
                        }
                        Ordering::Equal => {
                            assert_eq!(both.stood_before, alone.stood_before || of_other.stood_before)
                        }
                    }
                    earlier_told += usize::from(a.at != b.at);
                }
            }
        });
        assert!(earlier_told > 0);
    }

    #[test]
    fn a_way_that_is_lost_counts_as_going_on_only_where_it_is_lost_later() {
        let mut found = Found::default();
        let by = |at| Came::By(Events { at, events: vec![0], confirmed: vec![], stood_before: false });
        let mut joined = |came: [Came; 2]| {
            let mut numbers: Vec<u32> = came.into_iter().map(|came| found.came.number(came)).collect();
            found.joined(&mut numbers)
        };
        let stood_before = |came| matches!(came, Came::By(Events { at: 5, stood_before: true, .. }));
        assert!(stood_before(joined([by(5), Came::Lost { at: 4 }])));
        assert!(!stood_before(joined([by(5), Came::Lost { at: 5 }])));
        assert!(stood_before(joined([by(5), by(3)])));
        assert_eq!(joined([Came::Lost { at: 7 }, Came::Lost { at: 6 }]), Came::Lost { at: 6 });
    }
}
