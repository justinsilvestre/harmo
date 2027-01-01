//! The readings offered for a moment in the search (docs/design/listener-state.md).
//!
//! Every reading of the moment that a state held at its slice gives it, on a way the music went on to a state held
//! at the report point where the notes heard bear it out (`OfferPool::for_offers`, decision 31), is offered, each open
//! question answered both ways (decision 1; `answers`). The search holds a reading only while the notes have not contradicted it, so
//! an unsettled reading is offered as what it is: its options while the notes heard by the report point have not
//! told them apart, and only what is left once they have. No count, margin or score decides what is chosen here: the
//! list follows the fixed order of the pool, the states held at the moment's slice in the order they were stored
//! ("What the model leaves unranked"). `offers::order` puts it in order once chosen, and `offers::order::cost` then leaves out the
//! readings too costly to believe.

pub mod answers;
pub mod unsettled;

use crate::engine::decision::{Decided, fails};
use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::filter::{
    Candidate, Unheard, lacks_identifying_member, lacks_identifying_member_heard,
};
use crate::offers::offer::pool::OfferPool;
use crate::offers::offer::pool::reasons::{ChordSpan, Offered};
use crate::offers::offered::reasons::{LetIn, Question};
use crate::theory::label::Label;
use answers::open_answers;

/// The readings offered of a moment.
pub const BY_STATES_CODE: &str = concat!(file!(), ":", line!());

/// A reading offered, with every hypothesis it is offered from, in no order that decides anything, each with why it is
/// offered from it: for a reading held, each hypothesis that holds it; for another answer to an open question, each that holds a
/// reading it answers.
#[derive(Clone, Debug)]
pub struct Given {
    label: Label,
    from: Givers,
}

/// The hypotheses that a reading is offered from, each with why. Many have the same reason as the one before, which is kept once:
/// the listings of a whole piece are kept at once, and a reason takes much more room than a hypothesis.
#[derive(Clone, Debug, Default)]
struct Givers {
    /// Each hypothesis with the place of its reason in `reasons`.
    each: Vec<(KeyHypothesisId, u32)>,
    reasons: Vec<LetIn>,
}

impl Givers {
    fn push(&mut self, giver: KeyHypothesisId, why: LetIn) {
        if self.reasons.last() != Some(&why) {
            self.reasons.push(why);
        }
        self.each.push((giver, self.reasons.len() as u32 - 1));
    }

    fn iter(&self) -> impl ExactSizeIterator<Item = (KeyHypothesisId, &LetIn)> {
        self.each.iter().map(|&(giver, why)| (giver, &self.reasons[why as usize]))
    }
}

impl Given {
    /// The reading `label`, which renames this one, as the answer to a question that this one leaves open.
    pub fn renamed(&self, label: Label, question: Question) -> Given {
        let reasons = self.from.reasons.iter().map(|why| why.answered(question, self.label)).collect();
        Given { label, from: Givers { each: self.from.each.clone(), reasons } }
    }

    /// Whether only the music around the moment shows the bass over which its chord is named (`offers::order::{real_bass, goes_on}`).
    pub fn is_over_bass_around(&self) -> bool {
        self.comes_only_from(|question| matches!(question, Question::RealBass(_) | Question::GoesOn(_)))
    }

    /// Whether only the music around the moment lets it in, over a real bass, as a chord that goes on or by the applied dominant after it, or
    /// the root of a triad that stands for it (`offers::order::{real_bass, goes_on, preparing, bare_root}`).
    pub fn is_from_around(&self) -> bool {
        self.comes_only_from(|question| {
            matches!(
                question,
                Question::RealBass(_) | Question::GoesOn(_) | Question::BareRoot(_) | Question::Prepares(_)
            )
        })
    }

    /// Whether the rule that lets it in has found that each note outside its chord goes on by step to it, or that no chord is stated against
    /// it (`offers::order::{goes_on, bare_root}`), so that no note is left unexplained.
    pub fn explains_every_note(&self) -> bool {
        self.comes_only_from(|question| matches!(question, Question::GoesOn(_) | Question::BareRoot(_)))
    }

    fn comes_only_from(&self, is_it: impl Fn(&Question) -> bool) -> bool {
        let is_it = |why: &LetIn| matches!(why, LetIn::Answer { question, .. } if is_it(question));
        self.from.reasons.iter().all(is_it)
    }

    pub fn label(&self) -> Label {
        self.label
    }

    /// The hypotheses it is offered from, each with why. There is at least one.
    pub fn from(&self) -> impl ExactSizeIterator<Item = (KeyHypothesisId, &LetIn)> {
        self.from.iter()
    }

    /// The first hypothesis it is offered from.
    pub fn first(&self) -> KeyHypothesisId {
        self.from.each[0].0
    }

    pub fn givers(&self) -> Vec<KeyHypothesisId> {
        self.from.each.iter().map(|(giver, _)| *giver).collect()
    }

    /// Why it is offered, from the hypothesis that tells it best: the first from which the notes bear it out, or else the
    /// first.
    pub fn why(&self) -> LetIn {
        let borne_out = |why: &LetIn| matches!(why, LetIn::Held(offered) if offered.is_borne_out());
        let reasons = &self.from.reasons;
        *reasons.iter().find(|why| borne_out(why)).unwrap_or(&reasons[0])
    }

    /// The first and last slice at which the histories that it is offered from hear its chord.
    pub fn span(&self, heard: &Heard) -> ChordSpan {
        let now = heard.now();
        let of_giver = |(giver, why): (KeyHypothesisId, &LetIn)| {
            let (LetIn::Held(held) | LetIn::Answer { held, .. }) = why;
            match held {
                Offered::BorneOut { over, .. } => *over,
                _ => ((heard.segment(giver).heard.start as usize).min(now), now),
            }
        };
        let wider = |a: ChordSpan, b: ChordSpan| (a.0.min(b.0), a.1.max(b.1));
        self.from.iter().map(of_giver).fold((now, now), wider)
    }

    /// Reports whether every hypothesis that it is offered from hears a dominant seventh chord whose third is silent.
    pub fn lacks_third(&self) -> bool {
        self.from.reasons.iter().all(|why| match why {
            LetIn::Held(held) => held.lacks_third(self.label.chord()),
            LetIn::Answer { reading, held, .. } => held.lacks_third(reading.chord()),
        })
    }

    fn is_given_by(&self, hypothesis: KeyHypothesisId) -> bool {
        self.from.each.iter().any(|(giver, _)| *giver == hypothesis)
    }
}

/// Returns the readings that the states and pasts of `pool` give the moment heard, in the pool's order, each
/// followed by the other answers to the open questions it holds, in every history that holds it alike: which of the
/// histories that leave one state is held for it decides nothing (principle 5). An answer that a state carries or
/// a past gives is offered there instead, with its own holder (`search::listener::answers`).
pub fn given_by_states(heard: &Heard, pool: &OfferPool, config: &OfferConfig) -> ByStates {
    let mut offered: Vec<Given> = Vec::new();
    let Decided { kept: held, left_out } = held_readings(heard, pool, config);
    let lacking = left_out.into_iter().map(|((reading, _), member)| (*reading, member)).collect();
    let mut holders: FastHashMap<Label, Givers> = FastHashMap::default();
    for (((holder, label), _), why) in held.iter() {
        holders.entry(*label).or_default().push(*holder, *why);
    }
    for (((_, label), _), _) in held.iter() {
        if offered.iter().any(|given| given.label == *label) {
            continue;
        }
        offered.push(Given { label: *label, from: holders[label].clone() });
        for (holder, &why) in holders[label].iter() {
            for (answer, question) in open_answers(heard, (config, pool), (holder, *label)) {
                // The leading-tone chord is built on that third, and it is the third that makes a chord an applied dominant.
                let needs_third = question == Question::Dominant || answer.tonicized.is_some();
                let lacks_third = needs_third && why.held().lacks_third(label.chord());
                if holders.contains_key(&answer) || lacks_third {
                    continue;
                }
                let why = why.answered(question, *label);
                match offered.iter_mut().find(|given| given.label == answer) {
                    Some(given) if !given.is_given_by(holder) => given.from.push(holder, why),
                    Some(_) => {}
                    None => {
                        let mut from = Givers::default();
                        from.push(holder, why);
                        offered.push(Given { label: answer, from });
                    }
                }
            }
        }
    }
    ByStates { given: offered, lacking }
}

/// What the states and pasts of a pool give a moment.
pub struct ByStates {
    pub given: Vec<Given>,
    /// The readings of the pool left out for a member of their chord that has not sounded, each with its hypothesis.
    pub lacking: Vec<((KeyHypothesisId, Label), Unheard)>,
}

/// A reading of the pool with why the pool offers it (`OfferPool::readings`).
type InPool<'a> = &'a ((KeyHypothesisId, Label), Offered);

/// Returns the readings of the moment that the hypotheses of the pool hold, in the pool's order, once for each
/// hypothesis that holds it, leaving out a seventh chord not yet in play (`lacks_identifying_member`).
fn held_readings<'a>(
    heard: &Heard,
    pool: &'a OfferPool,
    config: &OfferConfig,
) -> Decided<InPool<'a>, LetIn, Unheard> {
    Decided::each(pool.readings(), |((hypothesis, label), why)| {
        let lacking = lacking(heard, pool, config, (*hypothesis, label));
        lacking.map_or(Ok(()), |member| fails(true, || member))?;
        Ok(LetIn::Held(*why))
    })
}

/// Returns the member that identifies the chord of a reading of the pool and has not sounded along any future on which the
/// reading is offered, if there is one (`lacks_identifying_member`).
fn lacking(
    heard: &Heard,
    pool: &OfferPool,
    config: &OfferConfig,
    (hypothesis, label): (KeyHypothesisId, &Label),
) -> Option<Unheard> {
    let Some(along) = pool.members_heard(hypothesis, *label) else {
        let candidate = Candidate { hypothesis, label, at: heard.now() };
        return lacks_identifying_member(heard, config.offer_filter, &candidate);
    };
    let mut lacking = along.iter().map(|&m| lacks_identifying_member_heard(config.offer_filter, label, m));
    let first = lacking.next()??;
    lacking.all(|lacking| lacking.is_some()).then_some(first)
}
