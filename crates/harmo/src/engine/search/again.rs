//! A slice heard again, for an explanation (docs/design/explanations.md). `HeardAgain::at` calls the search's own step
//! (`Search::hear`) on what the search stored, and gives everything the step decided, with the reasons. What it keeps
//! must be what the search stored. If it isn't, there is nothing to tell but an error (`Differs`).

use super::Config;
use super::exits::Exits;
use super::pending::{Pending, PendingChordHypothesisId};
use super::proposals::{Opening, Proposals};
use super::slice::{Observer, SliceHeard, bass_at};
use super::step::Search;
use super::timing::Stopwatch;
use crate::engine::fast_hash::FastHashMap;
use crate::engine::layers::Layers;
use crate::engine::listened::unrecorded;
use crate::engine::model::{ChordHypothesisId, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::parents::opens::OpensAfter;
use crate::engine::ruleset::RuleSet;
use crate::engine::unscored::forbid;
use crate::score::slicing::Slice;

/// What was proposed at a slice heard again, and what was decided of it.
pub struct HeardAgain {
    pub proposals: Proposals,
    /// The interpretations that a new reading may open after, those stored at the slice before in the order stored; at
    /// the start of the music, the one that holds nothing.
    pub exits: Exits,
    /// For each of `Proposals::openings`, after which exits it opens and why, and why it doesn't after the others.
    pub opens: Vec<OpensAfter>,
    pub heard: SliceHeard,
}

/// A slice heard again led to something else than the search stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Differs {
    pub slice: usize,
    pub what: Part,
    /// The first hypothesis that differs, where one does.
    pub hypothesis: Option<KeyHypothesisId>,
}

/// The part of what the search stores of a slice that differs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Bass,
    /// How many hypotheses are held.
    Count,
    /// What a hypothesis grew from, or the function it gives its chord.
    Reading,
    Chord,
    Reasons,
    Keys,
    Pasts,
    /// What every history has heard of the keys.
    KeysHeard,
    KeysBehind,
}

impl std::error::Error for Differs {}

impl std::fmt::Display for Differs {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let Differs { slice, what, hypothesis } = self;
        write!(f, "slice {slice}, heard again, doesn't give what the search stored ({what:?}")?;
        if let Some(hypothesis) = hypothesis {
            write!(f, " of hypothesis {}", hypothesis.0)?;
        }
        write!(f, ")")
    }
}

/// Keeps all that a slice decides of the readings it proposes.
#[derive(Default)]
struct Kept {
    opens: Vec<OpensAfter>,
    proposed: Option<(Proposals, Exits)>,
}

impl Observer for Kept {
    fn opening(&mut self, _: &Opening, decided: OpensAfter) {
        self.opens.push(decided);
    }

    fn proposed(&mut self, proposals: Proposals, exits: Exits) {
        self.proposed = Some((proposals, exits));
    }
}

impl HeardAgain {
    /// Hears a slice of a search again, with the rules and settings of that search.
    pub fn at(
        (layers, slices): (&Layers, &[Slice]),
        index: usize,
        search: (&RuleSet, &Config),
    ) -> Result<HeardAgain, Differs> {
        let mut kept = Kept::default();
        let heard = hear_again((layers, slices), index, search, &mut kept)?;
        let (proposals, exits) = kept.proposed.expect("the step gives what it proposes");
        Ok(HeardAgain { proposals, exits, opens: kept.opens, heard })
    }
}

/// Hears a slice of a search again, telling the observer what it decides, and checks that it leads to what the search stored.
pub(super) fn hear_again(
    (layers, slices): (&Layers, &[Slice]),
    index: usize,
    (rules, config): (&RuleSet, &Config),
    observer: &mut impl Observer,
) -> Result<SliceHeard, Differs> {
    let _unscored = forbid(true);
    unrecorded(|| {
        let differs = |(what, hypothesis)| Differs { slice: index, what, hypothesis };
        if bass_at(layers, (slices, index), rules) != layers.bass[index] {
            return Err(differs((Part::Bass, None)));
        }
        let mut search = Search { rules, config, stopwatch: Stopwatch::start(), audit: None };
        let heard = search.hear(&Moment { slices, index, layers }, observer);
        match heard.differs_from(layers, index) {
            Some(found) => Err(differs(found)),
            None => Ok(heard),
        }
    })
}

impl SliceHeard {
    /// Returns the first part of what the search stored of a slice that isn't what this led to, if any.
    fn differs_from(&self, layers: &Layers, index: usize) -> Option<(Part, Option<KeyHypothesisId>)> {
        let holding = &self.holding;
        let stored = layers.key.ranking(index).expect("the search has stored the slice");
        if holding.kept.len() != stored.len() {
            return Some((Part::Count, None));
        }
        let mut chords = ChordsStored::new(layers, index);
        for (position, ((hypothesis, why), id)) in holding.kept.iter().zip(stored.iter()).enumerate() {
            let kept = layers.key.get(id);
            let grew = (hypothesis.parent, hypothesis.previous, hypothesis.unit);
            let what = if grew != (kept.parent, kept.previous, kept.unit) {
                Part::Reading
            } else if !chords.is_stored(&self.pending, hypothesis.reads, kept.reads) {
                Part::Chord
            } else if *why != layers.reasons[id.0 as usize] {
                Part::Reasons
            } else if Some(holding.keys[position]) != layers.key_memory.keys_now(id) {
                Part::Keys
            } else if !layers.merged.pasts_of(id).eq(holding.pasts[position].iter().copied()) {
                Part::Pasts
            } else {
                continue;
            };
            return Some((what, Some(id)));
        }
        if chords.next != layers.chord.ranking(index).map_or(0, |chords| chords.len()) {
            return Some((Part::Chord, None));
        }
        if self.keys_heard != layers.keys_heard[index] {
            return Some((Part::KeysHeard, None));
        }
        (self.keys_behind != layers.keys_behind[index]).then_some((Part::KeysBehind, None))
    }
}

/// The chord hypotheses stored at a slice, matched with those proposed in the order in which the hypotheses held first
/// read them, as they were stored (`pending::commit`).
struct ChordsStored<'a> {
    layers: &'a Layers,
    first: u32,
    next: usize,
    of: FastHashMap<u32, ChordHypothesisId>,
}

impl ChordsStored<'_> {
    fn new(layers: &Layers, index: usize) -> ChordsStored<'_> {
        ChordsStored { layers, first: layers.chord.slice_starts[index], next: 0, of: FastHashMap::default() }
    }

    fn is_stored(
        &mut self,
        pending: &Pending,
        read: PendingChordHypothesisId,
        id: ChordHypothesisId,
    ) -> bool {
        let next = ChordHypothesisId::new(self.first + self.next as u32);
        let known = *self.of.entry(read.0).or_insert(next);
        if known != id {
            return false;
        }
        if known != next {
            return true;
        }
        self.next += 1;
        let (heard, kept) = (pending.chord.get(read), self.layers.chord.get(id));
        (heard.parent, heard.previous, heard.reads, heard.unit)
            == (kept.parent, kept.previous, kept.reads, kept.unit)
    }
}
