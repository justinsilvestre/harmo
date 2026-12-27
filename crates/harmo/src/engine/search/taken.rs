//! What an explanation takes from the slices heard again (docs/design/explanations.md). A slice decides millions of times
//! whether a new reading opens after an interpretation. `Taken` keeps the readings proposed and what the decisions need
//! beside what the search stored, so that the search's own step (`Exits::opens_after`) decides again only for the chords
//! asked about. It also keeps the interpretations dropped, which nothing else gives.

use super::Config;
use super::again::{Differs, hear_again};
use super::decisions::{DropReason, Dropped};
use super::exits::Exits;
use super::proposals::{Opening, Proposals};
use super::slice::{Observer, SliceHeard};
use crate::engine::fast_hash::FastHashMap;
use crate::engine::key::hooks::NotAdmitted;
use crate::engine::layers::Layers;
use crate::engine::listened::unrecorded;
use crate::engine::model::{KeyHypothesisId, Reading};
use crate::engine::moment::Moment;
use crate::engine::parents::opens::OpensAfter;
use crate::engine::ruleset::RuleSet;
use crate::engine::unscored::forbid;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::label::Label;
use std::sync::OnceLock;

/// The slices of a search, each heard again once, when it is first asked about. Several moments may ask at once.
pub struct SlicesAgain<'a> {
    layers: &'a Layers,
    slices: &'a [Slice],
    search: (&'a RuleSet, &'a Config),
    taken: Vec<OnceLock<Result<Taken, Differs>>>,
}

/// What is kept of a slice heard again.
pub struct Taken {
    /// The new readings proposed, in order.
    openings: Box<[Opening]>,
    /// The readings that no interpretation held lets the music enter, each with the reason.
    pub unentered: Box<[(Reading, NotAdmitted)]>,
    /// For each interpretation held before the slice, whether the notes rule its chord out (`Exits::rehearing`).
    rehearing: Box<[bool]>,
    dropped: DroppedAll,
}

/// The interpretations dropped at a slice. What many of them share is kept once, since there may be thousands.
#[derive(Default)]
struct DroppedAll {
    /// Each in order, by the places of its last chord, of why it was dropped and of what it grew from.
    each: Vec<[u32; 3]>,
    /// The readings of the last chords, each with the slice where the chord began.
    chords: Vec<(Label, u32)>,
    whys: Vec<DropReason>,
    /// The lists of interpretations that others grew from, one after another, and where each ends.
    before: Vec<KeyHypothesisId>,
    ends: Vec<u32>,
}

/// An interpretation dropped at a slice (`decisions::Dropped`).
#[derive(Clone, Copy)]
pub struct Gone<'t> {
    /// The interpretations that it grew from: its parent, then those merged into it.
    pub before: &'t [KeyHypothesisId],
    pub reading: Label,
    pub start: usize,
    pub why: DropReason,
}

/// What a slice decides of a chord in a key: each new reading of it proposed there, with the interpretations after which it
/// opens and those after which it doesn't, by their positions in `exits`.
pub struct Openings<'t> {
    pub exits: Exits,
    pub decided: Vec<(&'t Opening, OpensAfter)>,
}

/// Takes the readings proposed, and lets the decisions go.
#[derive(Default)]
struct Proposed(Option<(Proposals, Exits)>);

impl Observer for Proposed {
    fn opening(&mut self, _: &Opening, _: OpensAfter) {}

    fn proposed(&mut self, proposals: Proposals, exits: Exits) {
        self.0 = Some((proposals, exits));
    }
}

impl<'a> SlicesAgain<'a> {
    /// The slices of a search made with these rules and settings.
    pub fn new(
        layers: &'a Layers,
        slices: &'a [Slice],
        search: (&'a RuleSet, &'a Config),
    ) -> SlicesAgain<'a> {
        SlicesAgain { layers, slices, search, taken: slices.iter().map(|_| OnceLock::new()).collect() }
    }

    pub fn rules(&self) -> &'a RuleSet {
        self.search.0
    }

    /// Returns what a slice heard again gives. It reads the notes ahead that the search read, which may go past those heard
    /// by a moment.
    pub fn at(&self, index: usize) -> Result<&Taken, Differs> {
        let take = || {
            let mut proposed = Proposed::default();
            let heard = hear_again((self.layers, self.slices), index, self.search, &mut proposed)?;
            let (proposals, exits) = proposed.0.expect("the step gives what it proposes");
            Ok(Taken::of(proposals, exits, &heard))
        };
        self.taken[index].get_or_init(take).as_ref().map_err(|differs| *differs)
    }

    /// Decides again, by the search's own step, after which of the interpretations held before a slice that `after` takes the
    /// readings open that `is_asked` takes. Whether a reading opens after one doesn't depend on the others.
    pub fn openings(
        &self,
        index: usize,
        after: impl Fn(KeyHypothesisId) -> bool,
        is_asked: impl Fn(&Label) -> bool,
    ) -> Result<Openings<'_>, Differs> {
        let taken = self.at(index)?;
        let moment = self.moment(index);
        let held = index.checked_sub(1).and_then(|before| self.layers.key.ranking(before));
        let held = held.into_iter().flat_map(|held| held.iter());
        let asked = held.zip(&taken.rehearing).filter(|(id, _)| after(*id));
        let (held, rehearing): (Vec<KeyHypothesisId>, Vec<bool>) = asked.unzip();
        let mut exits = Exits::held(&moment, &held);
        exits.rehearing = rehearing;
        let _unscored = forbid(true);
        let asked = taken.openings.iter().filter(|opening| is_asked(&opening.label()));
        let decide = |opening| (opening, exits.opens_after(opening, &moment, self.search.0));
        let decided = unrecorded(|| asked.map(decide).collect());
        Ok(Openings { exits, decided })
    }

    /// The moment of a slice, as the search heard it.
    pub fn moment(&self, index: usize) -> Moment<'a> {
        Moment { slices: self.slices, index, layers: self.layers }
    }
}

impl Taken {
    fn of(proposals: Proposals, exits: Exits, heard: &SliceHeard) -> Taken {
        Taken {
            openings: proposals.openings.into(),
            unentered: proposals.unentered.into(),
            rehearing: exits.rehearing.into(),
            dropped: DroppedAll::of(&heard.dropped()),
        }
    }

    /// The interpretations dropped at the slice, in the order in which the search lists them.
    pub fn dropped(&self) -> impl Iterator<Item = Gone<'_>> {
        self.dropped.iter()
    }
}

impl DroppedAll {
    fn of(dropped: &[Dropped]) -> DroppedAll {
        let mut all = DroppedAll::default();
        let mut chords: FastHashMap<(Label, u32), u32> = FastHashMap::default();
        let mut lists: FastHashMap<Vec<KeyHypothesisId>, u32> = FastHashMap::default();
        // The places in `whys` of the reasons given for each chord, in whatever key.
        let mut whys: FastHashMap<Chord, Vec<u32>> = FastHashMap::default();
        for gone in dropped {
            let chord = (gone.reading, gone.start as u32);
            let place = *chords.entry(chord).or_insert_with(|| pushed(&mut all.chords, chord));
            let of_chord = whys.entry(gone.reading.chord()).or_default();
            let known = of_chord.iter().copied().find(|&why| all.whys[why as usize] == gone.why);
            let why = known.unwrap_or_else(|| {
                of_chord.push(pushed(&mut all.whys, gone.why));
                all.whys.len() as u32 - 1
            });
            let list = *lists.entry(gone.before().collect()).or_insert_with_key(|list| {
                all.before.extend(list);
                pushed(&mut all.ends, all.before.len() as u32)
            });
            all.each.push([place, why, list]);
        }
        all.each.shrink_to_fit();
        all.chords.shrink_to_fit();
        all.whys.shrink_to_fit();
        all.before.shrink_to_fit();
        all.ends.shrink_to_fit();
        all
    }

    fn iter(&self) -> impl Iterator<Item = Gone<'_>> {
        self.each.iter().map(|places| {
            let [chord, why, list] = places.map(|place| place as usize);
            let (reading, start) = self.chords[chord];
            let from = list.checked_sub(1).map_or(0, |before| self.ends[before] as usize);
            let before = &self.before[from..self.ends[list] as usize];
            Gone { before, reading, start: start as usize, why: self.whys[why] }
        })
    }
}

/// Adds a value to a list and returns its place.
fn pushed<T>(list: &mut Vec<T>, value: T) -> u32 {
    list.push(value);
    list.len() as u32 - 1
}
