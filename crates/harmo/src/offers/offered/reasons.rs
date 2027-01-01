//! Why the offering offers a reading, or leaves out one that the pool of the moment holds.

use crate::engine::decision::Reason;
use crate::offers::offer::filter::Unheard;
use crate::offers::offer::pool::reasons::{LeftOut, Offered};
use crate::offers::offer::{
    BARE_ROOT, BY_RESOLUTION, COMMON_CHORD_BEFORE_SIGN, DELAYED_DOMINANT, FROM_HOME, GOES_ON, LEADS_TO_CHORD,
    LEADS_TO_DOMINANT, PREPARES_APPLIED, REAL_BASS,
};
use crate::offers::offered::from_home::HomeBeneath;
use crate::offers::offered::left_behind::{HowLeft, LeftBehind};
use crate::offers::order::applied_to::AppliedTo;
use crate::offers::order::bare_root::BareRoot;
use crate::offers::order::cost::{CostsMore, TOO_COSTLY};
use crate::offers::order::goes_on::GoesOn;
use crate::offers::order::led_to::LedTo;
use crate::offers::order::real_bass::RealBass;
use crate::theory::label::Label;

/// Why a reading is offered from a hypothesis.
#[derive(Clone, Copy, Debug)]
pub enum LetIn {
    /// The hypothesis gives it, and the pool offers it for the reason given.
    Held(Offered),
    /// It answers the question that `reading` leaves open, which the hypothesis gives.
    Answer { question: Question, reading: Label, held: Offered },
}

impl LetIn {
    /// The step of the offering that added the reading.
    pub fn step(&self) -> &'static str {
        match self {
            LetIn::Held(_) => "held",
            LetIn::Answer { question, .. } => question.rule(),
        }
    }

    /// Why the pool offers the reading that the hypothesis gives.
    pub fn held(&self) -> Offered {
        let (LetIn::Held(held) | LetIn::Answer { held, .. }) = self;
        *held
    }

    /// Why the answer to a question that `reading`, offered for this reason, leaves open is offered.
    pub fn answered(self, question: Question, reading: Label) -> LetIn {
        LetIn::Answer { question, reading, held: self.held() }
    }
}

/// A question that a reading leaves open, answered both ways (`by_states::answers`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    /// Whether a local tonic is a key of its own.
    LocalTonic,
    /// Whether a dominant whose root is silent is V or vii°.
    Dominant,
    /// Whether a chord borrowed from the parallel minor is heard in that key.
    ParallelMode,
    /// Whether a common chord belongs to the key that the music turns to next.
    CommonChord,
    /// Whether a chord belongs to the key to whose dominant it leads.
    LeadsTo(LedTo),
    /// Whether a chord is applied to the one that it goes to, in the key in which that one is heard.
    AppliedTo(AppliedTo),
    /// Whether a chord is one that sounds like it and goes to the chord that follows.
    ByResolution(AppliedTo),
    /// Whether a chord prepares the applied dominant that follows, and is named by way of the same degree.
    Prepares(AppliedTo),
    /// Whether a chord in a key visited is named from the home key that goes on beneath it.
    FromHome(HomeBeneath),
    /// Over which of its notes a chord is heard.
    RealBass(RealBass),
    /// Whether a chord heard on the beat, or before the moment and after it, goes on at the moment.
    GoesOn(GoesOn),
    /// Whether a six-four belongs to the dominant that it delays, which comes at this slice.
    Delayed(usize),
    /// Whether the root of the tonic or dominant alone states its triad.
    BareRoot(BareRoot),
}

/// Why a reading that a hypothesis gives, or an answer to a question it leaves open, is not offered.
#[derive(Clone, Debug)]
pub enum NotOffered {
    /// The pool of the moment leaves it out.
    Pool(LeftOut),
    /// A member that identifies its seventh chord has not sounded.
    LacksMember(Unheard),
    /// It costs too much to believe beside the cheapest (`offers::order::cost`).
    TooCostly(CostsMore),
    /// Its key has been left behind (`offered::left_behind`), and how.
    LeftBehind(LeftBehind, Option<HowLeft>),
}

impl NotOffered {
    /// How many tests of the offering the reading had passed when it was left out.
    pub fn tests_passed(&self) -> usize {
        match self {
            NotOffered::Pool(left_out) => left_out.tests_passed(),
            NotOffered::LacksMember(_) => LeftOut::TESTS,
            NotOffered::TooCostly(_) => LeftOut::TESTS + 1,
            NotOffered::LeftBehind(..) => LeftOut::TESTS + 2,
        }
    }
}

impl Reason for NotOffered {
    fn rule(&self) -> &'static str {
        match self {
            NotOffered::Pool(left_out) => left_out.rule(),
            NotOffered::LacksMember(member) => member.rule(),
            NotOffered::TooCostly(_) => TOO_COSTLY.id,
            NotOffered::LeftBehind(why, _) => why.rule(),
        }
    }
}

impl Reason for LetIn {
    fn rule(&self) -> &'static str {
        match self {
            LetIn::Held(offered) => offered.rule(),
            LetIn::Answer { question, .. } => question.rule(),
        }
    }
}

impl Reason for Question {
    fn rule(&self) -> &'static str {
        match self {
            Question::LocalTonic => "open.local_tonic",
            Question::Dominant => "open.dominant",
            Question::ParallelMode => "open.parallel_mode",
            Question::CommonChord => COMMON_CHORD_BEFORE_SIGN,
            Question::LeadsTo(_) => LEADS_TO_DOMINANT,
            Question::AppliedTo(_) => LEADS_TO_CHORD,
            Question::ByResolution(_) => BY_RESOLUTION,
            Question::Prepares(_) => PREPARES_APPLIED,
            Question::FromHome(_) => FROM_HOME,
            Question::RealBass(_) => REAL_BASS,
            Question::GoesOn(_) => GOES_ON,
            Question::Delayed(_) => DELAYED_DOMINANT,
            Question::BareRoot(_) => BARE_ROOT,
        }
    }
}

impl Reason for Unheard {
    fn rule(&self) -> &'static str {
        "offer.lacks_identifying_member"
    }
}
