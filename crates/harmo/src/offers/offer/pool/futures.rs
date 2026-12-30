//! The histories from which a moment's readings are offered: one for each state held at the moment's
//! slice that leads to a state held at the report point, with every way the music went on from it and every way
//! it came to the chord it holds. Histories that leave the same state are one (docs/design/listener-state.md,
//! principle 5), so which of them the search stored as the one held for a state, and which as its pasts, decides
//! nothing: where the chord of the moment began is read from every history that left the state, and what followed
//! the moment from every state that followed it (decision 31). What a reading of the moment needs from what
//! followed it, the span of its chord, the members heard in it and how it came to be named, the keys in play by the
//! report point and the chords that followed (`offer::common_chord`), is read along each future alike.

use crate::engine::fast_hash::{FastHashMap, FastHashSet, FastHasher, folded};
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::memory::key::play::Tonicized;
use crate::offers::offer::common_chord::TurnsBy;
use crate::pitch::Tpc;
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;
pub use links::Links;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::sync::{Arc, Mutex};

mod links;

/// The keys that the hypotheses from one moment on turn to by one time, as found so far (`Futures::turns`), for each key
/// asked of.
#[derive(Default)]
pub struct Turns(Mutex<Vec<TurnsFrom>>);

/// The keys other than `key` that hypotheses turn to.
struct TurnsFrom {
    key: Key,
    /// The index of the first hypothesis of the moment.
    first: usize,
    /// The place of the first list of hypotheses that open after one from `first` on (`Links::opens`).
    first_opened: u32,
    /// For each hypothesis from `first` on, the place in `sets` of the keys it turns to, or `UNKNOWN`: once from its own slice, and once from the slice
    /// before with its segment opened there.
    found: Vec<[u32; 2]>,
    /// For each list from `first_opened` on, the keys that are turned to where one of its hypotheses opens a segment, where found.
    opened: Vec<Option<Keys>>,
    /// The sets of keys found, each once: there are few.
    sets: Vec<Keys>,
}

/// Where a chord ends on a future of a history, the members of it heard by then (one bit each from the root), how
/// it is named there, and whether the key it is named in is in play on that future, up to the chord's end or on
/// any way on from there: the notes bear a chord out or not by where it ends, whatever follows, so a reading is
/// borne out with its key in play on one future where both hold for one of its ends. Futures that agree in whether the key of
/// the label is in play are one end, and where it is not, the end has the tonics in play on any of them.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ChordEnd {
    pub end: usize,
    pub members: u8,
    pub label: Label,
    pub key_in_play: InPlay,
}

/// Whether a key is in play over a stretch, or the tonics of the keys that are instead.
pub type InPlay = Result<(), Tonics>;

/// A `ChordEnd` as kept for each hypothesis: the label by its place in `Links`, with the tonic of its key.
#[derive(Clone, Copy, PartialEq, Eq)]
struct End {
    end: u32,
    label: u32,
    tonic: i16,
    members: u8,
    key_in_play: bool,
}

impl Hash for End {
    /// Hashes in one step what tells one end from another: the label's place tells the tonic.
    fn hash<H: Hasher>(&self, state: &mut H) {
        let rest = u64::from(self.members) << 1 | u64::from(self.key_in_play);
        state.write_u64(folded(u64::from(self.end) << 41 ^ u64::from(self.label) << 9 ^ rest));
    }
}

/// The ends of the chords of the hypotheses, as found so far.
struct Ends {
    /// For each hypothesis from the first slice on, the place of its ends in `lists`, or `UNKNOWN`.
    of: Vec<u32>,
    /// The lists of ends, one after another, and where in `all` each begins and ends. Hypotheses on one run of a chord mostly
    /// share theirs.
    all: Vec<End>,
    lists: Vec<Range<usize>>,
    /// The place of the last list kept with each hash.
    places: FastHashMap<u64, u32>,
    /// For each list, the hypothesis that read it last, by which a list is read once for each.
    read_by: Vec<u32>,
    /// Room to find a list in, to use again.
    found: Vec<End>,
}

const UNKNOWN: u32 = u32::MAX;

/// Up to how many ends of a chord are told apart by comparing each with every other, rather than by hashing.
const FEW_ENDS: usize = 32;

/// The keys that a hypothesis holds: the tonics of those in play and the keys it holds as key areas.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
struct Held {
    tonics: Tonics,
    areas: Keys,
}

impl Held {
    fn with(self, other: Held) -> Held {
        Held { tonics: self.tonics.with(other.tonics), areas: self.areas.with(other.areas) }
    }
}

/// The stored hypotheses on the way to a state held at the report point, from a moment's slice or, once the piece is over,
/// from its first slice, each with those that follow it there. What follows a hypothesis by the report point is the same at
/// every moment, so the moments that are read at the end of the piece share one (`SharedPools::futures`).
pub struct Futures {
    /// The links between all the hypotheses stored, which the futures of every moment read.
    links: Arc<Links>,
    /// The index of the first hypothesis stored at the first slice; those stored from it on are listed from it.
    first: usize,
    /// Whether each hypothesis stored from `first` on is on the way to a state held at the report point.
    on_path: Vec<bool>,
    /// The keys that each hypothesis holds, with those of the states that follow it.
    through: Vec<Held>,
    /// The place of the first list of hypotheses that open after one from `first` on, and for each list from there on
    /// (`Links::opens`) the first of its hypotheses that is on the way to a state held at the report point, if one is.
    first_opened: u32,
    opened: Vec<Option<u32>>,
    /// The ends of the chord of each hypothesis (`chord_ends`), once found.
    ends: Mutex<Ends>,
}

impl Futures {
    /// Returns the futures of the hypotheses stored from the slice `from` on from which a way leads to one of `held` by
    /// the report point: the hypotheses on those ways, each with those that follow it, as its own history's next
    /// hypothesis or as the hypothesis its history was merged into. They are visited latest first, each once: a
    /// hypothesis is stored before those that follow it, so what is found along its futures has been found by the time it
    /// is reached.
    pub fn of(heard: &Heard, from: usize, held: &[KeyHypothesisId]) -> Futures {
        let links = heard.shared_pools().links(heard);
        let first = from.checked_sub(1).map_or(0, |before| heard.first_stored_after(before)) as usize;
        let end = held.iter().map(|h| h.0 as usize + 1).max().unwrap_or(first).max(first);
        let count = end - first;
        let mut on_path = vec![false; count];
        for hypothesis in held {
            if let Some(at) = (hypothesis.0 as usize).checked_sub(first) {
                on_path[at] = true;
            }
        }
        let mut through = vec![Held::default(); count];
        let (first_opened, end_opened) = links.first_opened(from);
        // For each list, the first of its hypotheses on the way and the keys held through them, once found.
        let mut lists: Vec<Option<(Option<u32>, Held)>> = Vec::new();
        for at in (0..count).rev() {
            let is_ahead = |next: &u32, on_path: &[bool]| on_path.get(*next as usize - first) == Some(&true);
            let mut found = Held::default();
            let mut leads = on_path[at];
            for &next in links.goes_on(first + at).iter().filter(|next| is_ahead(next, &on_path)) {
                leads = true;
                found = found.with(through[next as usize - first]);
            }
            if let Some(list) = links.opens(first + at) {
                let place = (list - first_opened) as usize;
                if lists.len() <= place {
                    lists.resize(place + 1, None);
                }
                let (ahead, held) = *lists[place].get_or_insert_with(|| {
                    let mut ahead =
                        links.opened(list).iter().filter(|next| is_ahead(next, &on_path)).peekable();
                    let first_ahead = ahead.peek().map(|&&next| next);
                    let held = ahead.map(|&next| through[next as usize - first]);
                    (first_ahead, held.fold(Held::default(), Held::with))
                });
                leads |= ahead.is_some();
                found = found.with(held);
            }
            if leads {
                on_path[at] = true;
                through[at] = found.with(links.held(first + at));
            }
        }
        debug_assert!(lists.len() <= (end_opened - first_opened) as usize);
        let opened = lists.into_iter().map(|list| list.and_then(|(ahead, _)| ahead)).collect();
        let ends = Ends {
            of: vec![UNKNOWN; count],
            all: Vec::new(),
            lists: Vec::new(),
            places: FastHashMap::default(),
            read_by: Vec::new(),
            found: Vec::new(),
        };
        Futures { links, first, on_path, through, first_opened, opened, ends: Mutex::new(ends) }
    }

    /// Returns the hypotheses stored at the moment's slice from which a way leads to a state held at the report point,
    /// in the order they were stored.
    pub fn states_at(&self, heard: &Heard) -> Vec<KeyHypothesisId> {
        let first = heard.now().checked_sub(1).map_or(0, |before| heard.first_stored_after(before));
        let states = (first..heard.first_stored_after(heard.now())).map(KeyHypothesisId::new);
        states.filter(|&state| self.index(state).is_some_and(|at| self.on_path[at])).collect()
    }

    /// The place of a hypothesis among those stored from the first slice on, up to the report point.
    fn index(&self, hypothesis: KeyHypothesisId) -> Option<usize> {
        (hypothesis.0 as usize).checked_sub(self.first).filter(|&at| at < self.on_path.len())
    }

    /// The place of a hypothesis on the way to a state held at the report point.
    fn index_on_path(&self, hypothesis: KeyHypothesisId) -> usize {
        let at = self.index(hypothesis).filter(|&at| self.on_path[at]);
        at.expect("a hypothesis on the way to a state held at the report point")
    }

    /// Those of the hypotheses at the indices that are on the way to a state held at the report point, by their places.
    fn ahead<'n>(&'n self, next: &'n [u32]) -> impl Iterator<Item = usize> + 'n {
        let places = next.iter().map(|&next| next as usize - self.first);
        places.filter(|&at| self.on_path.get(at) == Some(&true))
    }

    /// The hypotheses at which the chord of a hypothesis goes on (`Links`).
    pub fn goes_on(&self, hypothesis: KeyHypothesisId) -> impl Iterator<Item = KeyHypothesisId> + '_ {
        let next = self.index(hypothesis).map_or(&[][..], |_| self.links.goes_on(hypothesis.0 as usize));
        self.ahead(next).map(|at| self.hypothesis(at))
    }

    /// The place of the list of the other hypotheses that follow a hypothesis (`opened`), which many hypotheses share, with the
    /// first of them, if there are any.
    pub fn opens(&self, hypothesis: KeyHypothesisId) -> Option<(u32, KeyHypothesisId)> {
        self.index(hypothesis)?;
        let list = self.links.opens(hypothesis.0 as usize)?;
        let first = (*self.opened.get((list - self.first_opened) as usize)?)?;
        Some((list, KeyHypothesisId::new(first)))
    }

    /// The hypotheses in the list at a place (`opens`): new chords open there.
    pub fn opened(&self, list: u32) -> impl Iterator<Item = KeyHypothesisId> + '_ {
        self.ahead(self.links.opened(list)).map(|at| self.hypothesis(at))
    }

    /// The hypotheses that follow a hypothesis, the last stored first, each with whether the chord goes on there.
    pub fn next_of(&self, hypothesis: KeyHypothesisId) -> impl Iterator<Item = (KeyHypothesisId, bool)> + '_ {
        let mut goes_on = self.goes_on(hypothesis).peekable();
        let list = self.opens(hypothesis).map(|(list, _)| list);
        let mut opened = list.into_iter().flat_map(|list| self.opened(list)).peekable();
        std::iter::from_fn(move || match (goes_on.peek(), opened.peek()) {
            (Some(on), Some(open)) if on.0 < open.0 => opened.next().map(|next| (next, false)),
            (None, _) => opened.next().map(|next| (next, false)),
            _ => goes_on.next().map(|next| (next, true)),
        })
    }

    /// The hypothesis at a place.
    fn hypothesis(&self, at: usize) -> KeyHypothesisId {
        KeyHypothesisId::new((self.first + at) as u32)
    }

    /// The links between all the hypotheses stored.
    pub fn links(&self) -> &Links {
        &self.links
    }

    /// Returns the last slice up to which the chord that a hypothesis holds at its own slice goes on, on any of its futures
    /// (`chord_ends`), to the report point at most.
    pub fn chord_end(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Option<usize> {
        self.chord_ends(heard, hypothesis).iter().map(|end| end.end.max(heard.now())).max()
    }

    /// Returns, for the chord a hypothesis holds at its own slice, where it ends, the members heard in it by then and
    /// how it is named there, along each future of the hypothesis to the report point: the chord goes on while a
    /// hypothesis that follows extends its segment, or, where the history left a state with the same chord, in that
    /// state, which may name it in another key from where it began (decision 5).
    pub fn chord_ends(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Vec<ChordEnd> {
        let at = self.index_on_path(hypothesis);
        let mut ends = lock(&self.ends);
        let list = self.find_chord_ends(heard, at, &mut ends);
        let named = |end: &End| ChordEnd {
            end: end.end as usize,
            members: end.members,
            label: *self.links.named(end.label),
            key_in_play: match end.key_in_play {
                true => Ok(()),
                false => Err(self.tonics_to(heard, at, *end, &ends)),
            },
        };
        ends.list(list).iter().map(named).collect()
    }

    /// Returns the labels that the chord a hypothesis holds at its own slice has where it ends (`chord_ends`), each once and by
    /// its place in `links`.
    pub fn names_at_ends(&self, heard: &Heard, hypothesis: KeyHypothesisId) -> Vec<u32> {
        let mut ends = lock(&self.ends);
        let list = self.find_chord_ends(heard, self.index_on_path(hypothesis), &mut ends);
        let mut names: Vec<u32> = Vec::new();
        for end in ends.list(list) {
            if !names.contains(&end.label) {
                names.push(end.label);
            }
        }
        names
    }

    /// Returns the tonics in play on the ways on which the chord of the hypothesis at a place goes on to an end of it (`chord_ends`),
    /// where the key it is named in there is in play on none of them. `ends` must hold the ends of the chord.
    fn tonics_to(&self, heard: &Heard, at: usize, end: End, ends: &Ends) -> Tonics {
        let mut tonics = Tonics::default();
        let mut seen: Vec<(usize, u8)> = Vec::new();
        let mut ahead = vec![(at, end.members)];
        while let Some((at, members)) = ahead.pop() {
            if seen.contains(&(at, members)) {
                continue;
            }
            seen.push((at, members));
            let index = self.first + at;
            let is_end = self.links.slice(index) == end.end as usize;
            tonics =
                tonics.with(if is_end { self.through[at].tonics } else { self.links.held(index).tonics });
            let own = heard.segment(self.hypothesis(at)).heard.members_heard;
            for next in self.ahead(self.links.goes_on(index)).filter(|_| !is_end) {
                let is_it = |other: &&End| {
                    (other.end, other.label, other.key_in_play) == (end.end, end.label, false)
                        && other.members | own == members
                };
                let list = ends.list(ends.of[next]);
                ahead.extend(list.iter().filter(is_it).map(|other| (next, other.members)));
            }
        }
        tonics
    }

    /// Finds the ends of the chord of the hypothesis at a place, and returns their place in `Ends::lists`.
    fn find_chord_ends(&self, heard: &Heard, at: usize, ends: &mut Ends) -> u32 {
        if ends.of[at] != UNKNOWN {
            return ends.of[at];
        }
        let (index, hypothesis) = (self.first + at, self.hypothesis(at));
        for next in self.ahead(self.links.goes_on(index)) {
            self.find_chord_ends(heard, next, ends);
        }
        let members = heard.segment(hypothesis).heard.members_heard;
        let in_play = self.links.held(index).tonics;
        let own = || {
            let place = self.links.label_of(hypothesis);
            let tonic = self.links.named(place).key.tonic;
            End {
                end: self.links.slice(index) as u32,
                label: place,
                tonic: i16::try_from(tonic).expect("a tonic near the line of fifths' middle"),
                members,
                key_in_play: self.through[at].tonics.holds(tonic),
            }
        };
        let mut found = std::mem::take(&mut ends.found);
        found.clear();
        let mut seen: FastHashSet<End> = FastHashSet::default();
        let mut add = |end: End| {
            let is_new = match found.len() < FEW_ENDS {
                true => !found.contains(&end),
                false => {
                    if seen.is_empty() {
                        seen.extend(found.iter().copied());
                    }
                    seen.insert(end)
                }
            };
            if is_new {
                found.push(end);
            }
        };
        // The hypotheses that follow are read the last stored first, and the chord ends at each that opens another alike.
        let mut opens = self.opens(hypothesis).map(|(_, first)| first);
        for next in self.ahead(self.links.goes_on(index)) {
            if opens.take_if(|first| first.0 as usize > self.first + next).is_some() {
                add(own());
            }
            // Ends read already from another way add nothing again.
            let list = ends.of[next] as usize;
            if std::mem::replace(&mut ends.read_by[list], at as u32) == at as u32 {
                continue;
            }
            for end in &ends.all[ends.lists[list].clone()] {
                let key_in_play = end.key_in_play || in_play.holds(Tpc::from(end.tonic));
                add(End { members: end.members | members, key_in_play, ..*end });
            }
        }
        if opens.is_some() {
            add(own());
        }
        if found.is_empty() {
            found.push(own());
        }
        let list = ends.keep(&found);
        ends.found = found;
        ends.of[at] = list;
        list
    }

    /// Returns the earliest slice at which the chord a hypothesis holds at its own slice began, in its own history or
    /// in a history merged into it while the chord sounded, and the latest: a history merged with the same chord began it
    /// where it began it in that history, and one merged with another chord began it where it was merged. Every history that
    /// came to the state goes on along every way the music went on from it, and the notes bear out a chord over a
    /// span wherever they bear it out over a shorter one within it, so the earliest is the one that tells. A chord is
    /// kept from a moment by a note under it (`stray_note`) only where every one of those histories hears the note under
    /// it, which the latest tells.
    pub fn starts(&self, hypothesis: KeyHypothesisId) -> (usize, usize) {
        self.links.starts(hypothesis.0 as usize)
    }

    /// The tonics of the keys in play at a hypothesis on the way to a state held at the report point, and in the states
    /// that follow it by then.
    pub fn tonics_through(&self, hypothesis: KeyHypothesisId) -> Tonics {
        self.through[self.index_on_path(hypothesis)].tonics
    }

    /// Returns the keys other than `key` that the futures of a hypothesis stored at the moment turn to by a segment that
    /// begins after the moment's slice and before `until` (a time), where every chord of the segments between is diatonic in
    /// both keys and the future holds the key it turns to as a key area, not only as an applied chord's goal
    /// (`Held::areas`; `offer::common_chord`). What is found is kept in `kept`, which must hold only what was found
    /// at the same moment with the same `until`.
    pub fn turns(
        &self,
        heard: &Heard,
        (hypothesis, key): (KeyHypothesisId, Key),
        until: f64,
        kept: &Turns,
    ) -> Vec<Key> {
        let Some(at) = self.index(hypothesis) else { return vec![] };
        // The slices that begin before the time, up to one that doesn't.
        let until = heard.slices().partition_point(|slice| slice.start < until);
        let mut kept = lock(&kept.0);
        let place = kept.iter().position(|turns| turns.key == key).unwrap_or_else(|| {
            let first = heard.now().checked_sub(1).map_or(0, |before| heard.first_stored_after(before));
            let first = (first as usize).saturating_sub(self.first);
            let first_opened = self.links.first_opened(heard.now()).0;
            let end = heard.first_stored_after(until.max(heard.now() + 1) - 1) as usize;
            let found = vec![[UNKNOWN; 2]; end.saturating_sub(self.first + first)];
            kept.push(TurnsFrom { key, first, first_opened, found, opened: Vec::new(), sets: Vec::new() });
            kept.len() - 1
        });
        self.turns_from(at, until, &mut kept[place]).keys().collect()
    }

    /// Returns the chord by which a future of a hypothesis turns to a key that `turns` gives, taking at each step a way on which
    /// that finds the key, one that begins a new chord first.
    pub fn turns_by(
        &self,
        heard: &Heard,
        ((hypothesis, key), to): ((KeyHypothesisId, Key), Key),
        until: f64,
        kept: &Turns,
    ) -> Option<TurnsBy> {
        self.turns(heard, (hypothesis, key), until, kept).contains(&to).then_some(())?;
        let until = heard.slices().partition_point(|slice| slice.start < until);
        let mut kept = lock(&kept.0);
        let kept = kept.iter_mut().find(|turns| turns.key == key)?;
        let mut at = self.index(hypothesis)?;
        loop {
            let index = self.first + at;
            let mut opened =
                self.links.opens(index).into_iter().flat_map(|list| self.ahead(self.links.opened(list)));
            if let Some(next) = opened.find(|&next| self.turns_into(next, until, kept).holds(to)) {
                let chord = self.links.named(self.links.label_of(self.hypothesis(next)));
                if other_key(chord, key) == Some(to) {
                    return Some(TurnsBy { chord: *chord, at: self.links.slice(self.first + next) });
                }
                at = next;
                continue;
            }
            at = self
                .ahead(self.links.goes_on(index))
                .find(|&next| self.turns_from(next, until, kept).holds(to))?;
        }
    }

    /// Finds the keys that the futures of the hypothesis at a place turn to before the slice `until`.
    fn turns_from(&self, at: usize, until: usize, kept: &mut TurnsFrom) -> Keys {
        if let Some(found) = kept.get(at, 0) {
            return found;
        }
        let mut found = Keys::default();
        let index = self.first + at;
        if self.links.slice(index) + 1 < until {
            for next in self.ahead(self.links.goes_on(index)) {
                found = found.with(self.turns_from(next, until, kept));
            }
            if let Some(list) = self.links.opens(index) {
                let place = (list - kept.first_opened) as usize;
                let turned = kept.opened.get(place).copied().flatten().unwrap_or_else(|| {
                    let opened = self.ahead(self.links.opened(list));
                    let turned = opened
                        .fold(Keys::default(), |found, next| found.with(self.turns_into(next, until, kept)));
                    if kept.opened.len() <= place {
                        kept.opened.resize(place + 1, None);
                    }
                    kept.opened[place] = Some(turned);
                    turned
                });
                found = found.with(turned);
            }
        }
        kept.keep((at, 0), found)
    }

    /// Finds the keys that are turned to where the hypothesis at a place opens a segment, there or later.
    fn turns_into(&self, at: usize, until: usize, kept: &mut TurnsFrom) -> Keys {
        if let Some(found) = kept.get(at, 1) {
            return found;
        }
        let label = self.links.named(self.links.label_of(self.hypothesis(at)));
        let found = match other_key(label, kept.key) {
            Some(other) if self.through[at].areas.holds(other) => Keys::of(other),
            Some(_) => Keys::default(),
            None if is_diatonic(label.chord(), kept.key) => {
                let ahead = self.turns_from(at, until, kept);
                ahead.filter(|other| is_diatonic(label.chord(), other))
            }
            None => Keys::default(),
        };
        kept.keep((at, 1), found)
    }
}

impl TurnsFrom {
    fn get(&self, at: usize, which: usize) -> Option<Keys> {
        self.sets.get(self.found[at - self.first][which] as usize).copied()
    }

    fn keep(&mut self, (at, which): (usize, usize), found: Keys) -> Keys {
        let place = self.sets.iter().position(|set| *set == found).unwrap_or_else(|| {
            self.sets.push(found);
            self.sets.len() - 1
        });
        self.found[at - self.first][which] = place as u32;
        found
    }
}

impl Ends {
    /// The list at a place.
    fn list(&self, place: u32) -> &[End] {
        &self.all[self.lists[place as usize].clone()]
    }

    /// Keeps a list of ends, once, and returns its place. One whose hash another has too may be kept again: the lists are
    /// kept once only to save time.
    fn keep(&mut self, found: &[End]) -> u32 {
        let mut hasher = FastHasher::default();
        found.hash(&mut hasher);
        let hash = hasher.finish();
        if let Some(&place) = self.places.get(&hash)
            && self.list(place) == found
        {
            return place;
        }
        let begin = self.all.len();
        self.all.extend_from_slice(found);
        self.lists.push(begin..self.all.len());
        self.read_by.push(UNKNOWN);
        let place = self.lists.len() as u32 - 1;
        self.places.insert(hash, place);
        place
    }
}

/// A set of keys, one bit for each, by tonic on the line of fifths and mode.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Keys(u128);

impl Keys {
    const LOWEST_TONIC: i32 = -32;

    fn of(key: Key) -> Keys {
        let index = (key.tonic - Keys::LOWEST_TONIC) * 2 + i32::from(key.mode == Mode::Minor);
        assert!((0..128).contains(&index), "key {} out of range", key.name());
        Keys(1 << index)
    }

    fn with(self, other: Keys) -> Keys {
        Keys(self.0 | other.0)
    }

    fn holds(self, key: Key) -> bool {
        self.0 & Keys::of(key).0 != 0
    }

    /// The keys a hypothesis holds as a key area in itself and not only as the goal of an applied chord
    /// (decision 17): the key established, a local tonic that came in by a sign other than an applied chord, or one in which
    /// a cadence is open.
    fn areas_of(heard: &Heard, hypothesis: KeyHypothesisId) -> Keys {
        let Some(keys) = heard.keys_in_play(hypothesis) else { return Keys::default() };
        let play = keys.play;
        let established = if play.opening { Keys::default() } else { Keys::of(play.established) };
        let locals = play.locals.each().filter_map(|(local, stage)| {
            let is_area = stage == Tonicized::No || play.cadence_open;
            local.filter(|_| is_area)
        });
        locals.fold(established, |found, key| found.with(Keys::of(key)))
    }

    fn keys(self) -> impl Iterator<Item = Key> {
        let mut mask = self.0;
        std::iter::from_fn(move || {
            let index = (mask != 0).then(|| mask.trailing_zeros() as i32)?;
            mask &= mask - 1;
            let mode = if index % 2 == 1 { Mode::Minor } else { Mode::Major };
            Some(Key::new(index / 2 + Keys::LOWEST_TONIC, mode))
        })
    }

    fn filter(self, keep: impl Fn(Key) -> bool) -> Keys {
        self.keys().filter(|&key| keep(key)).fold(Keys::default(), |set, key| set.with(Keys::of(key)))
    }
}

/// A set of tonics, one bit for each on the line of fifths, or every tonic: those of the keys in play, every tonic
/// where the opening reading is held or no keys in play were worked out.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub struct Tonics(u128);

impl Tonics {
    const EVERY: Tonics = Tonics(u128::MAX);

    fn bit(tonic: Tpc) -> u128 {
        1u128.checked_shl((tonic + 64) as u32).unwrap_or(0)
    }

    /// The tonics of the keys a hypothesis holds in play: every tonic where it holds the opening reading or worked
    /// out no keys in play.
    pub fn in_play(heard: &Heard, hypothesis: KeyHypothesisId) -> Tonics {
        match heard.keys_in_play(hypothesis) {
            Some(keys) if !keys.play.opening => {
                let locals = keys.play.locals.keys().fold(0, |set, key| set | Tonics::bit(key.tonic));
                Tonics(Tonics::bit(keys.play.established.tonic) | locals)
            }
            _ => Tonics::EVERY,
        }
    }

    /// The tonics of either.
    pub fn with(self, other: Tonics) -> Tonics {
        Tonics(self.0 | other.0)
    }

    /// Reports whether a key with the tonic is in play. A set joined from several holds a tonic where one of them
    /// does, since only `EVERY` holds every bit: no keys in play span 128 tonics.
    pub fn holds(self, tonic: Tpc) -> bool {
        self.0 == Tonics::EVERY.0 || self.0 & Tonics::bit(tonic) != 0
    }

    /// Returns whether a key with the tonic is in play, or these tonics.
    pub fn hold(self, tonic: Tpc) -> InPlay {
        if self.holds(tonic) { Ok(()) } else { Err(self) }
    }

    /// The tonics, from the flattest.
    pub fn iter(self) -> impl Iterator<Item = Tpc> {
        (0..128).map(|place| place - 64).filter(move |&tonic| self.0 & Tonics::bit(tonic) != 0)
    }
}

/// Returns the key other than `key` that a label is in or tonicizes, the key first.
fn other_key(label: &Label, key: Key) -> Option<Key> {
    [Some(label.key), label.tonicized].into_iter().flatten().find(|k| *k != key)
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
