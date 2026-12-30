//! The authentic cadences that the histories of a hypothesis hear where its chord of the moment begins. A stored hypothesis is a
//! listener state that many histories may have come to, and which of them the search stored decides nothing
//! (docs/design/listener-state.md, principle 5). So an arrival is judged after each chord that some history heard before
//! it: two listeners who hear those chords differently do not rule the cadence out for each other, since one
//! interpretation need not exclude the other (Caplin 2024, p. 209). Whether the notes bear a cadence out is decided afterwards
//! (`readers::cadence::borne_out`).

use crate::engine::fast_hash::{FastHashMap, FastHashSet};
use crate::engine::model::{Function, KeyHypothesisId, KeySegment};
use crate::heard::{Heard, lagged_slice};
use crate::offers::config::OfferConfig;
use crate::offers::offered::holders::listing;
use crate::offers::told::{goes_on, histories_before};
use crate::pitch::Tpc;
use crate::readers::cadence::CadenceKind;
use crate::readers::cadence::arrival::{
    CadencesHeard, Music, hear_arrival, may_arrive, may_be_authentic, may_follow, may_follow_as_tonic,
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
    names: Names,
    /// The first endings in the slices heard last, with how many those are.
    endings: Option<(usize, Rc<[Range<usize>]>)>,
}

/// The chords that hypotheses hold as their histories name them, by numbers that two hypotheses share where they
/// name one chord alike.
#[derive(Default)]
struct Names {
    /// The number of each hypothesis's chord, or `UNKNOWN`.
    of: Vec<u32>,
    numbers: FastHashMap<(Chord, Function, Tpc), u32>,
}

const UNKNOWN: u32 = u32::MAX;

impl Names {
    /// The number of the chord that a hypothesis holds; that of no chord is `UNKNOWN`.
    fn number(&mut self, heard: &Heard, hypothesis: KeyHypothesisId) -> u32 {
        if hypothesis == KeyHypothesisId::NONE {
            return UNKNOWN;
        }
        let at = hypothesis.0 as usize;
        if self.of.len() <= at {
            self.of.resize(at + 1, UNKNOWN);
        }
        if self.of[at] == UNKNOWN {
            let segment = heard.segment(hypothesis);
            let count = self.numbers.len() as u32;
            let named = (segment.heard.chord, segment.function, segment.heard.bass_tpc());
            self.of[at] = *self.numbers.entry(named).or_insert(count);
        }
        self.of[at]
    }
}

impl<'a> Histories<'a> {
    pub fn new(config: &'a OfferConfig) -> Histories<'a> {
        let (openings, stored, told, offered, names, endings) = Default::default();
        Histories { config, openings, stored, told, offered, names, endings }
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

    /// The authentic cadences that some history of `hypothesis` hears arriving at the moment, whatever the notes say of them:
    /// one for each chord heard before.
    pub fn authentic(&mut self, heard: &Heard, hypothesis: KeyHypothesisId) -> Vec<Judgment> {
        let count = heard.slices().len();
        if self.endings.as_ref().is_none_or(|(of, _)| *of != count) {
            self.endings = Some((count, first_endings(heard.slices()).into()));
        }
        let endings = self.endings.as_ref().map(|(_, endings)| endings.clone()).expect("found above");
        let mut found = Vec::new();
        for before in self.chords_before(heard, hypothesis) {
            let opening = Opening { start: heard.now(), before };
            found.extend(self.arrivals(heard, &endings, hypothesis, opening).next());
        }
        found
    }

    /// The authentic cadences that the histories which began the chord of the moment at `opening` hear arrive there, for each
    /// chord they heard before the one before it, and each beginning of that one.
    fn arrivals<'s>(
        &'s mut self,
        heard: &'s Heard,
        endings: &'s [Range<usize>],
        hypothesis: KeyHypothesisId,
        opening: Opening,
    ) -> impl Iterator<Item = Judgment> + 's {
        let Opening { start, before: last } = opening;
        let chord = sounded(heard, (start, heard.now() + 1), hypothesis);
        let has_replaced = !replaced_by(endings, start).is_empty();
        let may_arrive_at = |last| match has_replaced {
            true => may_follow(&heard.segment(last), &chord),
            false => may_follow_as_tonic(&heard.segment(last), &chord),
        };
        let may_be_heard = last != KeyHypothesisId::NONE && may_arrive_at(last);
        let earlier = if may_be_heard { self.openings(heard, last) } else { [].into() };
        let music = self.music(heard, endings, start);
        // The chord before, where a cadence may arrive after it, by where it began: few of the histories differ in that.
        let mut begun: FastHashMap<usize, Option<KeySegment>> = FastHashMap::default();
        (0..earlier.len()).filter_map(move |index| {
            let earlier = earlier[index];
            let before = *begun.entry(earlier.start).or_insert_with(|| {
                let before = sounded(heard, (earlier.start, start), last);
                let may_arrive = match has_replaced {
                    true => may_arrive(heard.slices(), &before, &chord),
                    false => may_be_authentic(music.slices, &before, &chord),
                };
                may_arrive.then_some(before)
            });
            let before = before?;
            let told = self.told(heard, endings, (earlier, last), before);
            let path = path(heard, endings, earlier.before, &[before, chord]);
            let cadence = hear_arrival(music, &path, &told).0;
            cadence.filter(is_authentic).filter(|judgment| self.offers_dominant(heard, judgment))
        })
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
        // The lists of the histories that held the chord already, each once, and the histories that begin it here, in their
        // order: where a chord is held, most of its hypotheses share one list.
        let mut parts: Vec<Result<Rc<[Opening]>, Opening>> = Vec::new();
        for before in histories_before(heard, hypothesis) {
            if before == KeyHypothesisId::NONE || !goes_on(heard, before, hypothesis) {
                parts.push(Err(Opening { start, before }));
                continue;
            }
            let held = self.openings(heard, before);
            if !parts.iter().any(|part| part.as_ref().is_ok_and(|other| Rc::ptr_eq(other, &held))) {
                parts.push(Ok(held));
            }
        }
        if let [Ok(held)] = &parts[..] {
            let held = held.clone();
            self.openings.insert(hypothesis, held.clone());
            return held;
        }
        let most = parts.iter().map(|part| part.as_ref().map_or(1, |held| held.len())).max().unwrap_or(0);
        let mut found = Vec::with_capacity(most);
        let mut seen = FastHashSet::with_capacity_and_hasher(2 * most, Default::default());
        for part in &parts {
            for opening in part.as_deref().unwrap_or_else(std::slice::from_ref) {
                if seen.insert((opening.start as u32, self.names.number(heard, opening.before))) {
                    found.push(*opening);
                }
            }
        }
        // What was found begins with the first list read, so it is that list where nothing was added to it.
        let first = parts.iter().find_map(|part| part.as_ref().ok());
        let shared = first.filter(|held| held.len() == found.len()).cloned();
        let found: Rc<[Opening]> = shared.unwrap_or_else(|| found.into());
        self.openings.insert(hypothesis, found.clone());
        found
    }

    /// The last hypotheses of the chords from which some history of `hypothesis` went on to its chord at the slice where the
    /// hypothesis begins, one for each chord as named.
    fn chords_before(&mut self, heard: &Heard, hypothesis: KeyHypothesisId) -> Vec<KeyHypothesisId> {
        let mut seen = FastHashSet::default();
        histories_before(heard, hypothesis)
            .filter(|&before| before == KeyHypothesisId::NONE || !goes_on(heard, before, hypothesis))
            .filter(|&before| seen.insert(self.names.number(heard, before)))
            .collect()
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
                listing(&then, self.config).map_or(vec![], |listing| listing.labels().collect())
            });
            offered.iter().any(is_dominant)
        })
    }
}

fn is_authentic(judgment: &Judgment) -> bool {
    matches!(judgment.kind, CadenceKind::Pac | CadenceKind::Iac)
}

/// The chord that `last` holds, as heard from slice `from` up to slice `to`.
fn sounded(heard: &Heard, (from, to): (usize, usize), last: KeyHypothesisId) -> KeySegment {
    let mut chord = heard.segment(last);
    let slices = heard.slices();
    chord.heard.start = from as u32;
    chord.heard.duration = slices[from..to].iter().map(|slice| slice.duration).sum();
    chord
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
