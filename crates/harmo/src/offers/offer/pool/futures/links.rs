//! What every moment reads of the hypotheses that the search stored, found once for the analysis: which hypotheses follow
//! each at the slice after it, and what each holds. None of it depends on the moment or the report point, so `Futures` only
//! adds which of the hypotheses lead to a state held at its report point.
//!
//! A new chord opens after many of the hypotheses held at a slice, and most of those are followed by the same new chords. So
//! the hypotheses after which the same ones open share one list of them, and what is read of a list is read once for all of
//! them: of the ten thousand links a slice in a passage where several keys are in play, a tenth are left.

use super::{Held, Keys, Tonics};
use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::theory::label::Label;
use std::hash::Hash;

/// Lists of the indices of hypotheses, one after another.
#[derive(Default)]
struct Lists {
    /// Where each list begins in `all`, and where the last ends.
    offsets: Vec<u32>,
    all: Vec<u32>,
}

impl Lists {
    fn new() -> Lists {
        Lists { offsets: vec![0], all: Vec::new() }
    }

    fn push(&mut self, list: impl IntoIterator<Item = u32>) {
        self.all.extend(list);
        self.offsets.push(self.all.len() as u32);
    }

    fn count(&self) -> usize {
        self.offsets.len() - 1
    }

    fn get(&self, at: usize) -> &[u32] {
        &self.all[self.offsets[at] as usize..self.offsets[at + 1] as usize]
    }
}

/// The hypotheses stored and the links between them. Hypotheses are listed by their index, and those that follow one are
/// listed the last stored first.
pub struct Links {
    /// The hypotheses at which the chord of each goes on: that extend its segment, or that it is a past of with the same chord.
    goes_on: Lists,
    /// For each, the place in `opened` of the other hypotheses that follow it, or `NONE`.
    opens: Vec<u32>,
    /// The lists of hypotheses with another chord than those they follow, in the order of the slices they are stored at.
    opened: Lists,
    /// For each slice, the first of the lists that follow the hypotheses stored there.
    first_opened: Vec<u32>,
    /// The slice at which each was stored.
    slices: Vec<u32>,
    /// The label of the segment that each ends in, by its place in `named`.
    labels: Vec<u32>,
    named: Vec<Label>,
    /// The chord of each label in `named`, by a number that two labels share where they name one chord.
    chords: Vec<u32>,
    /// The keys that each holds in play and as key areas, by their place in `held`.
    keys: Vec<u32>,
    held: Vec<Held>,
    /// The earliest and the latest slice at which a history that came to each began its chord (`Futures::starts`).
    starts: Vec<(u32, u32)>,
}

const NONE: u32 = u32::MAX;

/// Values kept once each, by their place in a list.
struct Kept<T> {
    all: Vec<T>,
    places: FastHashMap<T, u32>,
}

impl<T: Copy + Eq + Hash> Kept<T> {
    fn new() -> Kept<T> {
        Kept { all: Vec::new(), places: FastHashMap::default() }
    }

    fn place(&mut self, value: T) -> u32 {
        *self.places.entry(value).or_insert_with(|| {
            self.all.push(value);
            self.all.len() as u32 - 1
        })
    }
}

impl Links {
    /// Finds them for every hypothesis stored in the music heard.
    pub fn of(heard: &Heard) -> Links {
        let count = heard.first_stored_after(heard.last()) as usize;
        let mut slices: Vec<u32> = Vec::with_capacity(count);
        for at in 0..=heard.last() {
            slices.resize(heard.first_stored_after(at) as usize, at as u32);
        }
        let (mut named, mut chords, mut held) = (Kept::new(), Kept::new(), Kept::new());
        let (mut labels, mut keys) = (Vec::with_capacity(count), Vec::with_capacity(count));
        for hypothesis in (0..count as u32).map(KeyHypothesisId::new) {
            labels.push(named.place(heard.segment(hypothesis).label()));
            let own =
                Held { tonics: Tonics::in_play(heard, hypothesis), areas: Keys::areas_of(heard, hypothesis) };
            keys.push(held.place(own));
        }
        let (named, held) = (named.all, held.all);
        let chords = named.iter().map(|label: &Label| chords.place(label.chord())).collect();
        let (goes_on, opened) = (Lists::new(), Lists::new());
        let (opens, first_opened, starts) = Default::default();
        let mut links =
            Links { goes_on, opens, opened, first_opened, slices, labels, named, chords, keys, held, starts };
        for at in 0..=heard.last() {
            links.join(heard, at);
        }
        links
    }

    /// Adds the hypotheses that follow those stored at a slice, and where the chords of those stored there began.
    fn join(&mut self, heard: &Heard, at: usize) {
        let stored =
            |at: usize| (heard.first_stored_after(at), heard.first_stored_after((at + 1).min(heard.last())));
        let first = at.checked_sub(1).map_or(0, |before| heard.first_stored_after(before));
        for hypothesis in (first..stored(at).0).map(KeyHypothesisId::new) {
            let own = heard.segment(hypothesis).heard.start.min(at as u32);
            let mut start = if extends(heard, hypothesis) { None } else { Some((own, own)) };
            for (before, _) in self.before(heard, hypothesis).filter(|(_, goes_on)| *goes_on) {
                let theirs = self.starts[before.0 as usize];
                let (earliest, latest) = start.unwrap_or(theirs);
                start = Some((theirs.0.min(earliest), theirs.1.max(latest)));
            }
            self.starts.push(start.expect("a hypothesis that extends its parent goes on from it"));
        }
        let (end, last) = stored(at);
        let mut follow = vec![(Vec::new(), Vec::new()); (end - first) as usize];
        for next in (end..last).rev() {
            for (before, goes_on) in self.before(heard, KeyHypothesisId::new(next)) {
                let (go_on, open) = &mut follow[(before.0 - first) as usize];
                if goes_on { go_on } else { open }.push(next);
            }
        }
        self.first_opened.push(self.opened.count() as u32);
        let mut places: FastHashMap<Vec<u32>, u32> = FastHashMap::default();
        for (go_on, open) in follow {
            self.goes_on.push(go_on);
            let place = match open.is_empty() {
                true => NONE,
                false => *places.entry(open).or_insert_with_key(|open| {
                    self.opened.push(open.iter().copied());
                    self.opened.count() as u32 - 1
                }),
            };
            self.opens.push(place);
        }
    }

    /// The hypotheses at the slice before that a hypothesis follows, its parent and then its pasts, each with whether the
    /// chord goes on from it.
    pub fn before<'h>(
        &'h self,
        heard: &'h Heard,
        hypothesis: KeyHypothesisId,
    ) -> impl Iterator<Item = (KeyHypothesisId, bool)> + 'h {
        let parent = heard.parent_of(hypothesis);
        let own = (parent != KeyHypothesisId::NONE).then(|| (parent, extends(heard, hypothesis)));
        let chord_of = |hypothesis: KeyHypothesisId| self.chords[self.label_of(hypothesis) as usize];
        let chord = chord_of(hypothesis);
        let pasts = heard.merged().pasts_of(hypothesis);
        own.into_iter().chain(pasts.map(move |past| (past, chord_of(past) == chord)))
    }

    /// The hypotheses at which the chord of the one at the index goes on.
    pub(super) fn goes_on(&self, at: usize) -> &[u32] {
        self.goes_on.get(at)
    }

    /// The place of the list of the other hypotheses that follow the one at the index (`opened`), if there are any.
    pub(super) fn opens(&self, at: usize) -> Option<u32> {
        Some(self.opens[at]).filter(|&place| place != NONE)
    }

    /// The hypotheses in the list at a place (`opens`).
    pub(super) fn opened(&self, place: u32) -> &[u32] {
        self.opened.get(place as usize)
    }

    /// The place of the first list that follows the hypotheses stored at a slice, and of the first after all lists.
    pub(super) fn first_opened(&self, slice: usize) -> (u32, u32) {
        (self.first_opened[slice], self.opened.count() as u32)
    }

    /// The slice at which the hypothesis at the index was stored.
    pub(super) fn slice(&self, at: usize) -> usize {
        self.slices[at] as usize
    }

    /// The label of the segment that a hypothesis ends in, by its place among those `named`.
    pub fn label_of(&self, hypothesis: KeyHypothesisId) -> u32 {
        self.labels[hypothesis.0 as usize]
    }

    /// How many labels there are.
    pub fn count_named(&self) -> usize {
        self.named.len()
    }

    /// The label at a place (`label_of`).
    pub fn named(&self, place: u32) -> &Label {
        &self.named[place as usize]
    }

    /// The keys that the hypothesis at the index holds.
    pub(super) fn held(&self, at: usize) -> Held {
        self.held[self.keys[at] as usize]
    }

    /// The earliest and the latest slice at which a history that came to the hypothesis at the index began its chord.
    pub(super) fn starts(&self, at: usize) -> (usize, usize) {
        let (earliest, latest) = self.starts[at];
        (earliest as usize, latest as usize)
    }
}

/// Reports whether a hypothesis extends the segment of its parent.
fn extends(heard: &Heard, hypothesis: KeyHypothesisId) -> bool {
    let parent = heard.parent_of(hypothesis);
    parent != KeyHypothesisId::NONE && heard.previous_of(hypothesis) != parent
}
