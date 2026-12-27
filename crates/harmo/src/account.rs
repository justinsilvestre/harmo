//! How the engine came to offer a chord in a key for a moment, or the step at which its last way ended
//! (docs/design/explanations.md). An account follows the links between the interpretations that the search stored, their
//! parents and the pasts merged into them, and never looks for an event by the name of its chord. What the search doesn't
//! store it hears again (`HeardAgain`), one slice at a time, taking from each slice what it needs. Where a slice heard again
//! doesn't give what the search stored, there is no account but an error (`Differs`).

use crate::considered::follow::{Followed, at_moment, same_chord};
use crate::engine::chord::change;
use crate::engine::key::account::KeyAccounts;
use crate::engine::key::hooks::NotAdmitted;
use crate::engine::layers::Layers;
use crate::engine::model::KeyHypothesisId;
use crate::engine::parents::opens::{GivesWay, KeptOut, KeyLetIn, Opens, OpensAfter};
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Config;
use crate::engine::search::again::{Differs, HeardAgain};
use crate::engine::search::decisions::{DropReason, Dropped};
use crate::engine::search::exits::KeyExit;
use crate::engine::search::listener::keys::NamedIn;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::evidence::notes::Lacking;
use crate::offers::offer::common_chord::{TurnsBy, turns_by};
use crate::offers::offer::pool::OfferPool;
use crate::offers::offer::pool::futures::Tonics;
use crate::offers::offer::pool::reasons::LeftOut;
use crate::offers::offered::by_states::Given;
use crate::offers::offered::holders::{Offering, offering};
use crate::offers::offered::reasons::{LetIn, NotOffered, Question};
use crate::offers::order::cost::Affordable;
use crate::rules::chord::condition::RuledBy;
use crate::rules::chord::condition::change::ChordStated;
use crate::rules::chord::proposal::{SuggestedBy, Unproposed};
use crate::rules::grounds::ChordHeld;
use crate::rules::key::sign::{NoSign, Sign, SignFound};
use crate::theory::key::Key;
use crate::theory::label::Label;
use std::sync::Arc;

/// The notes by which each rule that suggests a chord does, with the rule's id.
pub type Suggested = Vec<(&'static str, SuggestedBy)>;

/// The account of a reading of a moment.
pub struct ChordAccount {
    pub reading: Label,
    /// The interpretations that give the moment the reading, or the reading it answers, each as it stood when its chord at
    /// the moment last went on; none where no interpretation came to hold it.
    pub given: Vec<KeyHypothesisId>,
    /// Where the chord began on every way to them, the earliest first.
    pub begun: Vec<Beginning>,
    pub end: End,
}

/// Interpretations from which the offering leaves a reading out for one reason.
pub struct LeftOutFrom {
    pub why: NotOffered,
    pub from: Vec<KeyHypothesisId>,
    /// The first slice at which the chord began on a way to them. What they have not heard of it has not sounded since.
    pub since: usize,
}

/// A slice at which the chord of a reading began on some of the ways to it.
pub struct Beginning {
    pub at: usize,
    /// The reading in which the chord began, whose key may be another than the one it is named in later.
    pub reading: Label,
    /// The interpretations it began in, as stored.
    pub hypotheses: Vec<KeyHypothesisId>,
    /// The notes by which each rule suggested the chord there.
    pub by: Suggested,
    /// Why it opened after the interpretations before, each reason with how many.
    pub opens: Vec<(OpensBy, usize)>,
    /// Why the notes rule out the chords in whose place it opened, where they do (`GivesWay::Reheard`), those that ended the
    /// most interpretations first.
    pub in_place_of: Vec<Lost>,
    /// Why the first of them may name it in its key.
    pub named: NamedIn,
}

/// Why a chord opened after an interpretation, with what the sign that brought its key in was made from, where one did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpensBy {
    pub opens: Opens,
    pub sign: Option<SignHeard>,
}

/// A sign of a key in the notes of a new chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignHeard {
    /// The key held, from which the sign points to the new one.
    pub from: Option<Key>,
    pub found: SignFound,
    /// The dominant that the interpretation held before the chord, where the sign is a tonic after its dominant.
    pub dominant: Option<ChordHeld>,
}

/// The last step of a reading. Each covers every way to it.
pub enum End {
    /// It is offered, at the place given in the list, from 0.
    /// Where it names a common chord in the key that the music turns to next, `turns` is the chord by which it does.
    Offered { place: usize, given: Given, cost: Affordable, turns: Option<TurnsBy> },
    /// Interpretations give it, and the offering leaves it out from each of them: the reasons, those that came furthest
    /// first.
    LeftOut(Vec<LeftOutFrom>),
    /// Interpretations with its chord go on, but give the moment only these readings.
    GivenAs(Vec<Label>),
    /// Every interpretation that gave the moment its chord was dropped.
    Lost(Loss),
    /// No interpretation gives the moment its chord in its key.
    NeverBegun(NeverBegun),
}

/// The slice at which the last interpretations carrying a chord were dropped.
pub struct Loss {
    pub at: usize,
    /// Why, each reason with the chord that it speaks of, those that dropped the most first.
    pub dropped: Vec<Lost>,
}

/// Interpretations dropped at one slice for one reason.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lost {
    pub why: DropReason,
    /// The reading of the last chord of the interpretations dropped, which may have followed the one asked about.
    pub reading: Label,
    pub start: usize,
    /// Where another chord that the notes stated while the chord went on rules it out: that chord, where it was first stated.
    pub change: Option<ChordStated>,
    pub count: usize,
}

/// Why no interpretation gives a moment a chord in a key.
pub struct NeverBegun {
    /// What was decided of the chord in the key at the moment's slice and, where interpretations hold the chord in another
    /// key, at each slice where it began in them, the earliest first.
    pub refused: Vec<Refused>,
    /// How the last interpretations that held the chord in the key before the moment lost it, if any did in the measure
    /// before or since the chord began.
    pub lost_before: Option<Loss>,
    /// The readings of the same chord in other keys that interpretations give the moment.
    pub in_other_keys: Vec<Label>,
}

/// What was decided at one slice of a chord in a key that no interpretation holds.
pub struct Refused {
    pub at: usize,
    pub by: RefusedBy,
}

pub enum RefusedBy {
    /// No rule suggests the chord: what each of them lacks.
    Unsuggested(Vec<(&'static str, Vec<Unproposed>)>),
    /// The chord is suggested, but the key has no name for it.
    Unnamed(Suggested),
    /// The chord is suggested, and none of the keys that interpretations hold, those given, lets the music enter the key.
    Unentered(Suggested, Vec<Key>, NotAdmitted),
    /// The reading was tried after every interpretation held.
    Tried { by: Suggested, kept_out: Vec<KeptOutAfter>, opens: usize, dropped: Vec<Lost> },
}

/// The interpretations after which a chord didn't begin for one reason.
pub struct KeptOutAfter {
    pub why: KeptOut,
    /// How many they are.
    pub count: usize,
    /// The keys that they hold or have in play.
    pub keys: Vec<Key>,
    /// Where no sign brings the key in: why there is none from each key held.
    pub signs: Vec<(Key, NoSign)>,
}

/// The accounts of the readings of one moment.
pub struct ChordAccounts<'a> {
    heard: &'a Heard<'a>,
    layers: &'a Layers,
    search: (&'a RuleSet, &'a Config),
    keys: &'a KeyAccounts<'a>,
    followed: Followed,
    pool: Option<Arc<OfferPool>>,
    offering: Option<Offering>,
    /// The interpretations from which the pool gives or leaves out each reading.
    left_out: Vec<(Label, NotOffered, KeyHypothesisId)>,
    given: Vec<Label>,
}

impl<'a> ChordAccounts<'a> {
    /// Prepares the accounts of a moment of a search made with these rules and settings.
    pub fn new(
        heard: &'a Heard<'a>,
        (rules, config): (&'a RuleSet, &'a OfferConfig),
        keys: &'a KeyAccounts<'a>,
    ) -> ChordAccounts<'a> {
        let pool = OfferPool::for_offers(heard, config);
        let offering = pool.as_deref().map(|pool| offering(heard, pool, config));
        let by_pool = pool.iter().flat_map(|pool| pool.left_out());
        let by_pool = by_pool.map(|((from, label), why)| (*label, NotOffered::Pool(*why), *from));
        let lacking = offering.iter().flat_map(|offering| &offering.lacking);
        let lacking = lacking.map(|((from, label), why)| (*label, NotOffered::LacksMember(*why), *from));
        let left_out = by_pool.chain(lacking).collect();
        let given = pool.iter().flat_map(|pool| pool.readings()).map(|((_, label), _)| *label).collect();
        let layers = keys.layers();
        ChordAccounts {
            heard,
            layers,
            search: (rules, &config.engine),
            keys,
            followed: Followed::of(heard),
            pool,
            offering,
            left_out,
            given,
        }
    }

    /// The readings offered at the moment, in their order.
    pub fn offered(&self) -> impl Iterator<Item = &Given> {
        self.offering.iter().flat_map(|offering| offering.offered.iter()).map(|(given, _)| given)
    }

    /// Returns the account of a reading.
    pub fn of(&self, reading: Label) -> Result<ChordAccount, Differs> {
        if let Some((from, end)) = self.weighed(&reading) {
            return self.held(reading, from, end);
        }
        let Some(chord) = self.followed.place(&reading) else {
            return self.never_held(reading);
        };
        let now = self.heard.now();
        if let Some(at) = self.followed.lost(chord) {
            let dropped = self.again(at)?.heard.dropped();
            let end =
                End::Lost(self.loss(at, dropped.iter().filter(|dropped| self.followed.ends(dropped, chord))));
            return self.held(reading, self.followed.giving(self.last_giving(chord), chord).collect(), end);
        }
        let mut others: Vec<Label> = Vec::new();
        let weighed = self.given.iter().chain(self.left_out.iter().map(|(label, ..)| label));
        for label in weighed.filter(|label| same_chord(label, &reading)) {
            if !others.contains(label) {
                others.push(*label);
            }
        }
        if others.is_empty() {
            for from in self.followed.carrying(self.heard.last(), chord) {
                let label = self.heard.reading_at(from, now);
                others.extend(label.filter(|label| !others.contains(label)));
            }
        }
        let from = self.followed.giving(self.last_giving(chord), chord).collect();
        self.held(reading, from, End::GivenAs(others))
    }

    /// The last slice after which an interpretation gives the moment a chord on its own way.
    fn last_giving(&self, chord: usize) -> usize {
        let mut slices = (self.heard.now()..=self.heard.last()).rev();
        let found = slices.find(|&slice| self.followed.giving(slice, chord).next().is_some());
        found.expect("a chord followed is given by an interpretation")
    }

    /// The interpretations from which the offering weighed a reading, and what it decided.
    fn weighed(&self, reading: &Label) -> Option<(Vec<KeyHypothesisId>, End)> {
        let offering = self.offering.as_ref()?;
        let mut offered = offering.offered.iter().enumerate();
        if let Some((place, (given, cost))) = offered.find(|(_, (given, _))| given.label() == *reading) {
            let turns = self.turns_by(given);
            let end = End::Offered { place, given: given.clone(), cost: *cost, turns };
            return Some((given.givers(), end));
        }
        let mut reasons: Vec<(NotOffered, Vec<KeyHypothesisId>)> = Vec::new();
        let not_listed = offering.not_listed.iter().filter(|(given, _)| given.label() == *reading);
        reasons.extend(not_listed.map(|(given, why)| (why.clone(), given.givers())));
        // A member silent while the chord lasts on several ways is silent from the first slice of any to the last, since the
        // chord sounds at the moment on each.
        let silent = |why: &NotOffered| match why {
            NotOffered::Pool(LeftOut::NotBorneOut { lacking: Lacking::Members(silent), over }) => {
                Some((*silent, *over))
            }
            _ => None,
        };
        // Of the keys in play, the account tells those of every way.
        let in_play =
            self.left_out.iter().filter(|(label, ..)| label == reading).filter_map(|(_, why, _)| match why {
                NotOffered::Pool(LeftOut::KeyNotInPlay { in_play, .. }) => Some(*in_play),
                _ => None,
            });
        let every = in_play.fold(Tonics::default(), Tonics::with);
        for (_, why, from) in self.left_out.iter().filter(|(label, ..)| label == reading) {
            let why = match *why {
                NotOffered::Pool(LeftOut::KeyNotInPlay { until, .. }) => {
                    &NotOffered::Pool(LeftOut::KeyNotInPlay { in_play: every, until })
                }
                _ => why,
            };
            let is_alike = |other: &NotOffered| match (silent(other), silent(why)) {
                (Some((one, _)), Some((other, _))) => one == other,
                _ => format!("{other:?}") == format!("{why:?}"),
            };
            match reasons.iter_mut().find(|(other, _)| is_alike(other)) {
                Some((other, all)) => {
                    all.push(*from);
                    if let (Some((lacking, one)), Some((_, other_span))) = (silent(other), silent(why)) {
                        let over = (one.0.min(other_span.0), one.1.max(other_span.1));
                        let lacking = Lacking::Members(lacking);
                        *other = NotOffered::Pool(LeftOut::NotBorneOut { lacking, over });
                    }
                }
                None => reasons.push((why.clone(), vec![*from])),
            }
        }
        reasons.sort_by_key(|(why, from)| std::cmp::Reverse((why.tests_passed(), from.len())));
        let all = reasons.iter().flat_map(|(_, from)| from.iter().copied()).collect();
        let since = |from: &[KeyHypothesisId]| {
            let held: Vec<KeyHypothesisId> =
                from.iter().filter_map(|&from| at_moment(self.heard, from)).collect();
            let begun = self.keys.beginnings(&held).into_iter().map(|id| self.keys.slice_of(id));
            begun.min().unwrap_or(self.heard.now())
        };
        let left_out = |(why, from): (NotOffered, Vec<KeyHypothesisId>)| {
            let since = since(&from);
            LeftOutFrom { why, from, since }
        };
        let reasons: Vec<LeftOutFrom> = reasons.into_iter().map(left_out).collect();
        (!reasons.is_empty()).then_some((all, End::LeftOut(reasons)))
    }

    /// The chord by which the music turns to the key of a common chord offered in it, on a way from the interpretation that
    /// `Given::why` tells of.
    fn turns_by(&self, given: &Given) -> Option<TurnsBy> {
        let is_common = |why: &LetIn| matches!(why, LetIn::Answer { question: Question::CommonChord, .. });
        let mut from = given.from().iter().filter(|(_, why)| is_common(why));
        is_common(&given.why()).then_some(())?;
        from.find_map(|(holder, why)| {
            let LetIn::Answer { reading, .. } = why else { return None };
            turns_by(self.heard, self.pool.as_deref()?, (*holder, reading), given.label().key)
        })
    }

    /// The account of a reading that the interpretations `from` give the moment.
    fn held(&self, reading: Label, from: Vec<KeyHypothesisId>, end: End) -> Result<ChordAccount, Differs> {
        let mut given: Vec<KeyHypothesisId> =
            from.into_iter().filter_map(|from| at_moment(self.heard, from)).collect();
        given.sort_unstable_by_key(|id| id.0);
        given.dedup();
        let begun = self.begun(&given)?;
        Ok(ChordAccount { reading, given, begun, end })
    }

    /// Where the last chord of some interpretations began on every way to them, and why.
    fn begun(&self, given: &[KeyHypothesisId]) -> Result<Vec<Beginning>, Differs> {
        let mut begun: Vec<Beginning> = Vec::new();
        for id in self.keys.beginnings(given) {
            let (at, reading) = (self.keys.slice_of(id), self.layers.segment(id).label());
            match begun.iter_mut().find(|b| b.at == at && same_chord(&b.reading, &reading)) {
                Some(beginning) => beginning.hypotheses.push(id),
                None => {
                    let ((_, named), _) = self.layers.reasons[id.0 as usize];
                    begun.push(Beginning {
                        at,
                        reading,
                        hypotheses: vec![id],
                        by: vec![],
                        opens: vec![],
                        in_place_of: vec![],
                        named,
                    });
                }
            }
        }
        begun.sort_by_key(|beginning| beginning.at);
        for of_slice in begun.chunk_by_mut(|a, b| a.at == b.at) {
            let again = self.again(of_slice[0].at)?;
            for beginning in of_slice {
                self.opened(beginning, &again);
            }
        }
        Ok(begun)
    }

    /// Adds to a beginning why its chord opened after each interpretation before it, as its slice heard again has it.
    fn opened(&self, beginning: &mut Beginning, again: &HeardAgain) {
        let mut before: Vec<KeyHypothesisId> = Vec::new();
        for &id in &beginning.hypotheses {
            before.push(self.layers.key.get(id).parent);
            before.extend(self.layers.merged.pasts_of(id));
        }
        for (opening, opens) in again.proposals.openings.iter().zip(&again.opens) {
            if !same_chord(&label_of(opening), &beginning.reading) {
                continue;
            }
            let after = opens.kept.iter().filter(|(p, _)| before.contains(&again.exits.keys[*p].hypothesis));
            for (position, why) in after {
                let sign = sign_after(&again.exits.keys[*position], opening.reading.function.key, opens, why);
                let why = OpensBy { opens: *why, sign };
                match beginning.opens.iter_mut().find(|(other, _)| *other == why) {
                    Some((_, count)) => *count += 1,
                    None => beginning.opens.push((why, 1)),
                }
            }
        }
        let reheard = beginning.opens.iter().any(|(by, _)| by.opens.before == GivesWay::Reheard);
        if reheard {
            let dropped = again.heard.dropped();
            let gave_way = |dropped: &&Dropped| {
                dropped.start < beginning.at
                    && before.contains(&dropped.parent)
                    && matches!(dropped.why, DropReason::Chord(_))
            };
            beginning.in_place_of = self.loss(beginning.at, dropped.iter().filter(gave_way)).dropped;
        }
        let (rules, slices) = (self.search.0, self.keys.slices());
        beginning.by = rules.chord.suggested_by(slices, beginning.at, beginning.reading.chord());
        beginning.opens.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
    }

    /// The account of a reading whose chord in its key no interpretation held after the moment's slice gives it.
    fn never_held(&self, reading: Label) -> Result<ChordAccount, Differs> {
        let now = self.heard.now();
        let again = self.again(now)?;
        let dropped = again.heard.dropped();
        let its = || dropped.iter().filter(|dropped| same_chord(&dropped.reading, &reading));
        if its().next().is_some() {
            let given: Vec<KeyHypothesisId> = its()
                .filter(|dropped| dropped.start < now)
                .flat_map(|dropped| std::iter::once(dropped.parent).chain(dropped.merged.iter().copied()))
                .collect();
            let end = End::Lost(self.loss(now, its()));
            drop(again);
            return self.held(reading, given, end);
        }
        let mut refused = vec![self.refused(&again, now, &reading)];
        drop(again);
        let alike = |label: &Label| (label.root, label.quality) == (reading.root, reading.quality);
        let mut holding = Vec::new();
        let mut in_other_keys: Vec<Label> = Vec::new();
        for id in self.stored(now) {
            let label = self.layers.segment(id).label();
            if alike(&label) {
                holding.push(id);
                if !in_other_keys.contains(&label) {
                    in_other_keys.push(label);
                }
            }
        }
        let mut starts: Vec<usize> =
            self.keys.beginnings(&holding).into_iter().map(|id| self.keys.slice_of(id)).collect();
        starts.sort_unstable();
        starts.dedup();
        for &at in starts.iter().rev().filter(|&&at| at != now) {
            refused.insert(0, self.refused(&self.again(at)?, at, &reading));
        }
        let lost_before = self.lost_before(&reading, starts.first().copied())?;
        let end = End::NeverBegun(NeverBegun { refused, lost_before, in_other_keys });
        Ok(ChordAccount { reading, given: vec![], begun: vec![], end })
    }

    /// How a chord in a key was lost before the moment, looking back to where `since` says or a measure.
    fn lost_before(&self, reading: &Label, since: Option<usize>) -> Result<Option<Loss>, Differs> {
        let (now, slices) = (self.heard.now(), self.keys.slices());
        let measure = slices[now].measure;
        let from = slices.iter().position(|s| s.measure + 1 >= measure).unwrap_or(now);
        let from = from.min(since.unwrap_or(now));
        let holds = |id: &KeyHypothesisId| same_chord(&self.layers.segment(*id).label(), reading);
        for slice in (from..now).rev() {
            // Nothing held at the slice after goes on with the chord, or that slice would have been the last found.
            let held: Vec<KeyHypothesisId> = self.stored(slice).filter(holds).collect();
            if held.is_empty() {
                continue;
            }
            let dropped = self.again(slice + 1)?.heard.dropped();
            let goes_on = |dropped: &&Dropped| {
                dropped.start <= slice
                    && same_chord(&dropped.reading, reading)
                    && (held.contains(&dropped.parent) || dropped.merged.iter().any(|id| held.contains(id)))
            };
            return Ok(Some(self.loss(slice + 1, dropped.iter().filter(goes_on))));
        }
        Ok(None)
    }

    /// What a slice heard again decided of a chord in a key that no interpretation holds after it.
    fn refused(&self, again: &HeardAgain, at: usize, reading: &Label) -> Refused {
        let (rules, slices) = (self.search.0, self.keys.slices());
        let by = rules.chord.suggested_by(slices, at, reading.chord());
        if by.is_empty() {
            let missed = rules.chord.unproposed(slices, at, reading.chord());
            return Refused { at, by: RefusedBy::Unsuggested(missed) };
        }
        let openings = || {
            let all = again.proposals.openings.iter().zip(&again.opens);
            all.filter(|(opening, _)| same_chord(&label_of(opening), reading))
        };
        if openings().next().is_none() {
            let is_it = |r: &crate::engine::model::Reading| {
                (r.chord, r.function.key, r.function.tonicized)
                    == (reading.chord(), reading.key, reading.tonicized)
            };
            let by = match again.proposals.unentered.iter().find(|(reading, _)| is_it(reading)) {
                Some((_, why)) => {
                    RefusedBy::Unentered(by, again.exits.held_keys().into_iter().flatten().collect(), *why)
                }
                None => RefusedBy::Unnamed(by),
            };
            return Refused { at, by };
        }
        let mut kept_out: Vec<KeptOutAfter> = Vec::new();
        let mut opens = 0;
        for (opening, decided) in openings() {
            opens += decided.kept.len();
            for &(position, why) in &decided.left_out {
                let place = kept_out.iter().position(|other| other.why == why).unwrap_or_else(|| {
                    kept_out.push(KeptOutAfter { why, count: 0, keys: vec![], signs: vec![] });
                    kept_out.len() - 1
                });
                let after = &mut kept_out[place];
                after.count += 1;
                let exit = &again.exits.keys[position];
                for key in exit.keys_read().flatten() {
                    if !after.keys.contains(&key) {
                        after.keys.push(key);
                    }
                }
                if why != KeptOut::NoSign {
                    continue;
                }
                for (held, found) in decided.signs.after(exit, opening.reading.function.key) {
                    let none = held.zip(found.err());
                    after.signs.extend(none.filter(|none| !after.signs.contains(none)));
                }
            }
        }
        kept_out.sort_by_key(|after| std::cmp::Reverse(after.count));
        let dropped = again.heard.dropped();
        let its = dropped.iter().filter(|d| d.start == at && same_chord(&d.reading, reading));
        Refused { at, by: RefusedBy::Tried { by, kept_out, opens, dropped: self.loss(at, its).dropped } }
    }

    fn stored(&self, slice: usize) -> impl Iterator<Item = KeyHypothesisId> + 'a {
        let layers: &'a Layers = self.layers;
        layers.key.ranking(slice).into_iter().flat_map(|ranking| ranking.iter().collect::<Vec<_>>())
    }

    fn again(&self, at: usize) -> Result<HeardAgain, Differs> {
        // The slice heard again reads the notes ahead that the search read, which may go past those heard by the moment.
        HeardAgain::at((self.layers, self.keys.slices()), at, self.search)
    }

    /// Groups the interpretations dropped at a slice by reason and by their last chord.
    fn loss<'d>(&self, at: usize, dropped: impl Iterator<Item = &'d Dropped>) -> Loss {
        let mut lost: Vec<Lost> = Vec::new();
        for dropped in dropped {
            let &Dropped { why, reading, start, .. } = dropped;
            let is_alike =
                |other: &&mut Lost| (other.why, other.reading, other.start) == (why, reading, start);
            match lost.iter_mut().find(is_alike) {
                Some(other) => other.count += 1,
                None => lost.push(Lost { why, reading, start, change: self.change(dropped), count: 1 }),
            }
        }
        lost.sort_by_key(|lost| std::cmp::Reverse(lost.count));
        Loss { at, dropped: lost }
    }

    /// The chord that the notes first stated in the change that rules out an interpretation's chord as it ends, if one does.
    fn change(&self, dropped: &Dropped) -> Option<ChordStated> {
        let DropReason::Chord(RuledBy::ChangeNotReturned(_)) = dropped.why else { return None };
        let held = self.layers.key.get(dropped.parent).reads;
        change::stated((self.layers, self.keys.slices()), held).pop()
    }
}

/// Returns what brought in the key of a reading that opens after an exit for the reason `why`, where a sign did.
fn sign_after(exit: &KeyExit, key: Key, opens: &OpensAfter, why: &Opens) -> Option<SignHeard> {
    let KeyLetIn::Sign(_) = why.key else { return None };
    let (from, found) = opens.signs.after(exit, key).find_map(|(from, found)| Some((from, found.ok()?)))?;
    let dominant = exit.segment.filter(|_| found.sign == Sign::TonicAfterDominant);
    Some(SignHeard { from, found, dominant: dominant.map(|segment| ChordHeld::of(&segment.heard)) })
}

fn label_of(opening: &crate::engine::search::proposals::Opening) -> Label {
    let function = opening.reading.function;
    Label::new(function.key, function.tonicized, opening.reading.chord, opening.bass)
}
