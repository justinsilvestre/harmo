//! Why a reading offered is preferred, as the rule that decided it says.

use super::rules;
use crate::engine::decision::Reason;
use crate::offers::order::cost::StaysOpen;
use crate::theory::label::Label;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Because {
    RankedFirst,
    /// It ranked first at the strong beat, slice `from`, and no later beat states another chord.
    GoesOn {
        from: usize,
    },
    /// It explains this part of the beat better than the first of the preferred readings in its key.
    FitsMoment {
        better_than: Label,
    },
    /// It names the chord of a preferred reading in another key, for which `sign` speaks.
    CloseKey {
        beside: Label,
        sign: KeySign,
    },
    /// It is V⁷ where the reading given, vii°, is preferred.
    DominantSeventh {
        beside: Label,
    },
}

/// What speaks for a close key besides its fit to the passage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySign {
    /// It fits the moment's bar, or half bar, and its neighbours better than the other key.
    BarsAround,
    StaysOpen(StaysOpen),
}

impl Reason for Because {
    fn rule(&self) -> &'static str {
        match self {
            Because::RankedFirst => rules::RANKED_FIRST.id,
            Because::GoesOn { .. } => rules::STRONG_BEAT_CHORD.id,
            Because::FitsMoment { .. } => rules::MOMENT_CHORD.id,
            Because::CloseKey { .. } => rules::CLOSE_KEY.id,
            Because::DominantSeventh { .. } => rules::DOMINANT_SEVENTH.id,
        }
    }
}

impl Because {
    /// The reason in a few words, as a heading or a label has room for.
    pub fn short(&self) -> &'static str {
        match self {
            Because::RankedFirst => "fits best",
            Because::GoesOn { .. } => "the chord of the strong beat, going on",
            Because::FitsMoment { .. } => "the chord of just this moment",
            Because::CloseKey { .. } => "the same chord in a close key",
            Because::DominantSeventh { .. } => "V7 for vii°",
        }
    }

    /// The other reading that the sentence names, if it names one.
    pub fn beside(&self) -> Option<Label> {
        match self {
            Because::RankedFirst | Because::GoesOn { .. } => None,
            Because::FitsMoment { better_than: other }
            | Because::CloseKey { beside: other, .. }
            | Because::DominantSeventh { beside: other } => Some(*other),
        }
    }

    /// The reason in one sentence, for the reading given.
    pub fn sentence(&self, reading: &Label) -> String {
        let name = |label: &Label| format!("{} in {}", label.figure(), label.key.name());
        match self {
            Because::RankedFirst => "No other reading offered fits the music better.".to_string(),
            Because::GoesOn { .. } => {
                "It fitted best on the last strong beat, and no later beat has stated another chord in full, so it may be \
                 heard to go on."
                    .to_string()
            }
            Because::FitsMoment { better_than } => format!(
                "Every note sounding at this moment belongs to its chord, which explains this part of the beat better than {}.",
                name(better_than)
            ),
            Because::CloseKey { beside, sign } => {
                let key = reading.key.in_words();
                let speaks = match sign {
                    KeySign::BarsAround => format!("{key} fits the bars around better"),
                    KeySign::StaysOpen(StaysOpen::MainKey) => format!("{key} is the main key"),
                    KeySign::StaysOpen(StaysOpen::LastClose) => format!("the music last closed in {key}"),
                    KeySign::StaysOpen(StaysOpen::GoesOnBeneath) => {
                        format!("the music comes back to {key}, which goes on beneath")
                    }
                    KeySign::StaysOpen(StaysOpen::ParallelMajor) => {
                        format!("{key} is the major key on the same tonic, from which the minor may borrow")
                    }
                };
                format!(
                    "It names the chord of {} in another key that fits the passage about as well, and {speaks}.",
                    name(beside)
                )
            }
            Because::DominantSeventh { beside } => format!(
                "It can stand for {}, since both lead to the same chord, and it leaves no more notes unexplained.",
                name(beside)
            ),
        }
    }
}
