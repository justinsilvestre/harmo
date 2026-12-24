//! The cadences that the histories of a hypothesis hear where its chord of the moment begins. A stored hypothesis is a
//! listener state that many histories may have come to, and which of them the search stored decides nothing
//! (docs/design/listener-state.md, principle 5). So an arrival is judged after each chord that some history heard before
//! it: two listeners who hear those chords differently do not rule the cadence out for each other, since one
//! interpretation need not exclude the other (Caplin 2024, p. 209), and the dominant of a half cadence "can be preceded by any
//! other chord" (Kostka, Payne and Almén 2023, p. 147).

use crate::engine::fast_hash::{FastHashMap, FastHashSet};
use crate::engine::model::{Function, KeyHypothesisId, KeySegment};
use crate::heard::{Heard, lagged_slice};
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::holders::offered_from;
use crate::offers::told::{goes_on, histories_before};
use crate::pitch::Tpc;
use crate::readers::cadence::arrival::{
    CadencesHeard, HeardArrival, Music, hear_arrival, may_arrive, may_follow,
};
use crate::readers::cadence::judgment::{Judgment, Role};
use crate::readers::cadence::reader::prolongs_own_dominant;
use crate::readers::cadence::repeats::{first_endings, is_replaced, replaced_by};
use crate::theory::chord::Chord;
use crate::theory::label::Label;
use std::ops::Range;
use std::rc::Rc;

/// The most openings, and cadences told, remembered from one moment to the next. Those forgotten are found again when they
/// are needed.
const REMEMBERED: usize = 1 << 14;

/// Where a history began the chord that a hypothesis holds, and the last hypothesis of the chord before it.
#[derive(Clone, Copy)]
struct Opening {
    start: usize,
    before: KeyHypothesisId,
}

/// What has been worked out of the histories so far. It holds nothing that depends on the moment asked about, so that a
/// moment asked about alone hears what it hears in its turn.
pub struct Histories<'a> {
    config: &'a OfferConfig,
    openings: FastHashMap<KeyHypothesisId, Rc<[Opening]>>,
    /// The cadences heard in the history stored of a hypothesis, up to its own chord.
    stored: FastHashMap<KeyHypothesisId, CadencesHeard>,
    /// The cadences heard up to a chord, by the hypothesis that held it last and its opening.
    told: FastHashMap<(KeyHypothesisId, usize, KeyHypothesisId), CadencesHeard>,
    /// The readings offered at each slice asked about.
    offered: FastHashMap<usize, Vec<Label>>,
}

impl<'a> Histories<'a> {
    pub fn new(config: &'a OfferConfig) -> Histories<'a> {
        let (openings, stored, told, offered) = Default::default();
        Histories { config, openings, stored, told, offered }
    }

    /// Goes on to the moment `at`, at which the readings `labels` are offered.
    pub fn go_on(&mut self, at: usize, labels: Vec<Label>) {
        // Never within a moment: the openings of a chord held long are found one from another.
        if self.openings.len() > REMEMBERED {
            self.openings.clear();
        }
        if self.told.len() > REMEMBERED {
            self.told.clear();
        }
        self.offered.insert(at, labels);
    }

    /// The cadences that some history of `hypothesis` hears arriving at the moment.
    pub fn cadences(&mut self, heard: &Heard, hypothesis: KeyHypothesisId) -> Vec<HeardArrival> {
        let endings = first_endings(heard.slices());
        let mut found = Vec::new();
        for before in chords_before(heard, hypothesis) {
            let opening = Opening { start: heard.now(), before };
            found.extend(self.arrivals(heard, &endings, hypothesis, opening).flatten().next());
        }
        found
    }

    /// PROBE: each way a history came to the chord of the moment: where it began it, the chord before it, where that began, and
    /// the cadence it hears.
    pub fn tally(&mut self, heard: &Heard, hypothesis: KeyHypothesisId) -> Vec<(usize, usize, Label, Option<Judgment>)> {
        let endings = first_endings(heard.slices());
        let mut found = Vec::new();
        for before in chords_before(heard, hypothesis) {
            if before == KeyHypothesisId::NONE { continue; }
            let opening = Opening { start: heard.now(), before };
            let label = heard.segment(before).label();
            let starts: Vec<usize> = self.openings(heard, before).iter().map(|o| o.start).collect();
            let here: Vec<_> = self.arrivals(heard, &endings, hypothesis, opening).collect();
            for (i, start) in starts.iter().enumerate() {
                found.push((opening.start, *start, label, here.get(i).cloned().flatten().map(|c| c.judgment)));
            }
        }
        found
    }

    /// Whether some history of `hypothesis` began the chord of the moment with no cadence for which `ends` holds.
    pub fn begins_without(
        &mut self,
        heard: &Heard,
        hypothesis: KeyHypothesisId,
        ends: impl Fn(&HeardArrival) -> bool,
    ) -> bool {
        let endings = first_endings(heard.slices());
        let openings = self.openings(heard, hypothesis);
        openings.iter().any(|opening| {
            let mut arrivals = self.arrivals(heard, &endings, hypothesis, *opening);
            arrivals.any(|cadence| !cadence.is_some_and(|cadence| ends(&cadence)))
        })
    }

    /// What the histories that began the chord of the moment at `opening` hear arrive there: a cadence or none, for each
    /// chord they heard before the one before it, and each beginning of that one.
    fn arrivals<'s>(
        &'s mut self,
        heard: &'s Heard,
        endings: &'s [Range<usize>],
        hypothesis: KeyHypothesisId,
        opening: Opening,
    ) -> impl Iterator<Item = Option<HeardArrival>> + 's {
        let Opening { start, before: last } = opening;
        let chord = sounded(heard, (start, heard.now() + 1), hypothesis);
        let may_arrive_at = |last| may_follow(&heard.segment(last), &chord);
        let may_be_heard = last != KeyHypothesisId::NONE && may_arrive_at(last);
        let earlier = if may_be_heard { self.openings(heard, last) } else { [].into() };
        let is_first = earlier.is_empty().then_some(None);
        let arrivals = (0..earlier.len()).map(move |index| {
            let earlier = earlier[index];
            let before = sounded(heard, (earlier.start, start), last);
            if !may_arrive(heard.slices(), &before, &chord) {
                return None;
            }
            let told = self.told(heard, endings, (earlier, last), before);
            let path = path(heard, endings, earlier.before, &[before, chord]);
            let cadence = hear_arrival(self.music(heard, endings, start), &path, &told).0;
            cadence.filter(|cadence| self.offers_dominant(heard, &cadence.judgment))
        });
        is_first.into_iter().chain(arrivals)
    }

    /// The cadences heard up to the chord `chord`, which `last` held last, in the history stored before its `opening`.
    fn told(
        &mut self,
        heard: &Heard,
        endings: &[Range<usize>],
        (opening, last): (Opening, KeyHypothesisId),
        chord: KeySegment,
    ) -> CadencesHeard {
        let asked = (last, opening.start, opening.before);
        if let Some(found) = self.told.get(&asked) {
            return found.clone();
        }
        let before = self.stored(heard, endings, opening.before);
        let music = self.music(heard, endings, opening.start);
        let told = hear_arrival(music, &path(heard, endings, opening.before, &[chord]), &before).1;
        self.told.insert(asked, told.clone());
        told
    }

    /// The music in which an arrival at slice `at` is judged: as far as the readings offered there are settled.
    fn music<'h>(&self, heard: &Heard<'h>, first_endings: &'h [Range<usize>], at: usize) -> Music<'h> {
        let last = lagged_slice(heard.slices(), at, self.config.settled_lag);
        Music { slices: &heard.slices()[..=last], first_endings, lag: self.config.offer_lag }
    }

    /// Each slice at which a history of `hypothesis` began the chord it holds, with one such history's chord before.
    fn openings(&mut self, heard: &Heard, hypothesis: KeyHypothesisId) -> Rc<[Opening]> {
        if let Some(found) = self.openings.get(&hypothesis) {
            return found.clone();
        }
        let start = heard.slice_of(hypothesis);
        let (mut found, mut seen) = (Vec::new(), FastHashSet::default());
        for before in histories_before(heard, hypothesis) {
            let is_held = before != KeyHypothesisId::NONE && goes_on(heard, before, hypothesis);
            let begun = [Opening { start, before }];
            let held = is_held.then(|| self.openings(heard, before));
            for opening in held.as_deref().unwrap_or(&begun) {
                if seen.insert((opening.start, named(heard, opening.before))) {
                    found.push(*opening);
                }
            }
        }
        let found: Rc<[Opening]> = found.into();
        self.openings.insert(hypothesis, found.clone());
        found
    }

    /// The cadences heard in the history stored of `last`, up to its own chord.
    fn stored(&mut self, heard: &Heard, endings: &[Range<usize>], last: KeyHypothesisId) -> CadencesHeard {
        if last == KeyHypothesisId::NONE {
            return CadencesHeard::default();
        }
        let unheard: Vec<KeyHypothesisId> =
            heard.path_back(last).take_while(|h| !self.stored.contains_key(h)).collect();
        for &hypothesis in unheard.iter().rev() {
            let before = heard.previous_of(hypothesis);
            let told = self.stored.get(&before).cloned().unwrap_or_default();
            let chord = heard.segment(hypothesis);
            let music = self.music(heard, endings, chord.heard.start as usize);
            let told = hear_arrival(music, &path(heard, endings, before, &[chord]), &told).1;
            self.stored.insert(hypothesis, told);
        }
        self.stored[&last].clone()
    }

    /// Whether the dominant of an authentic or deceptive cadence is a reading offered somewhere in its span. A cadence is
    /// offered only with the chords it is made of.
    fn offers_dominant(&mut self, heard: &Heard, judgment: &Judgment) -> bool {
        let Some(dominant) = judgment.chord(Role::Dominant) else { return true };
        let slices = heard.slices();
        let (first, label) = (dominant.heard.start as usize, dominant.label());
        let end = slices[first].start + dominant.heard.duration;
        let is_dominant = |offered: &Label| {
            offered.key.tonic == label.key.tonic
                && offered.tonicized.is_some() == label.tonicized.is_some()
                && offered.chord().root == label.chord().root
                && offered.bass() == label.bass()
        };
        (first..slices.partition_point(|slice| slice.start < end - 1e-6)).any(|at| {
            let offered = self.offered.entry(at).or_insert_with(|| {
                let then = heard.when(at, self.config.settled_lag);
                let pool = OfferPool::for_offers(&then, self.config);
                pool.map_or(vec![], |pool| offered_from(&then, &pool, self.config))
            });
            offered.iter().any(is_dominant)
        })
    }
}

/// The last hypotheses of the chords from which some history of `hypothesis` went on to its chord at the slice where the
/// hypothesis begins, one for each chord as named.
fn chords_before(heard: &Heard, hypothesis: KeyHypothesisId) -> Vec<KeyHypothesisId> {
    let mut seen = FastHashSet::default();
    histories_before(heard, hypothesis)
        .filter(|&before| before == KeyHypothesisId::NONE || !goes_on(heard, before, hypothesis))
        .filter(|&before| seen.insert(named(heard, before)))
        .collect()
}

/// The chord that `last` holds, as heard from slice `from` up to slice `to`.
fn sounded(heard: &Heard, (from, to): (usize, usize), last: KeyHypothesisId) -> KeySegment {
    let mut chord = heard.segment(last);
    let slices = heard.slices();
    chord.heard.start = from as u32;
    chord.heard.duration = slices[from..to].iter().map(|slice| slice.duration).sum();
    chord
}

/// The chord that a hypothesis holds as its histories name it, if it is one.
fn named(heard: &Heard, hypothesis: KeyHypothesisId) -> Option<(Chord, Function, Tpc)> {
    let segment = (hypothesis != KeyHypothesisId::NONE).then(|| heard.segment(hypothesis))?;
    Some((segment.heard.chord, segment.function, segment.heard.bass_tpc()))
}

/// The chords of the history stored of `last`, then `after`: as many as a judgment of the last of them reads, three
/// before it and further back while they prolong a dominant, leaving out the first endings replaced by then.
fn path(
    heard: &Heard,
    endings: &[Range<usize>],
    last: KeyHypothesisId,
    after: &[KeySegment],
) -> Vec<KeySegment> {
    let arrival = after[after.len() - 1].heard.start as usize;
    let replaced = replaced_by(endings, arrival);
    let mut chords: Vec<KeySegment> = after.iter().rev().copied().collect();
    let mut earlier = 0;
    let before = (last != KeyHypothesisId::NONE).then(|| heard.path_back(last)).into_iter().flatten();
    for chord in before.map(|hypothesis| heard.segment(hypothesis)) {
        earlier += usize::from(!is_replaced(replaced, chord.heard.start as usize));
        chords.push(chord);
        if earlier >= 3 && !prolongs_own_dominant(&chord) {
            break;
        }
    }
    chords.reverse();
    chords
}
