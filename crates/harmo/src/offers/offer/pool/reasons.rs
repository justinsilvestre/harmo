//! Why a hypothesis of the pool offers a reading of the moment, or does not (`OfferPool::for_offers`).

use crate::engine::decision::Reason;
use crate::offers::evidence::notes::{BassHeard, Lacking, NotesFound};
use crate::offers::offer::pool::futures::Tonics;
use crate::rules::chord::condition::stray::{Stray, Why};
use crate::rules::chord::let_go::LetGo;
use crate::rules::grounds::HeardNotes;
use crate::theory::chord::Chord;

/// The first and last slice of a chord, as one history hears it along one way the music goes on.
pub type ChordSpan = (usize, usize);

/// Why a reading is offered from a hypothesis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offered {
    /// The notes given bear it out over the span of its chord, over the bass given.
    BorneOut { bass: BassHeard, over: ChordSpan, notes: NotesFound },
    /// The notes of the moment leave its chord open, and no reading borne out accounts for all of them. The notes are the
    /// bass that bears it out and those of its members that sound at the moment.
    LeftOpen(NotesFound),
    /// The notes bear out no reading of the moment, so they tell none apart.
    NoneBorneOut,
    /// The note given keeps out the hypothesis's own chord. The hypothesis goes on in its key, in which this names the chord
    /// that the notes state: a note is given for each member sounding.
    InKeyHeld(Stray, HeardNotes),
    /// The hypothesis's own seventh chord has let go of its root or seventh, and this names the triad it goes on as, which the
    /// notes given bear out.
    GoesOnAs(LetGo, NotesFound),
}

/// Why a reading is not offered from a hypothesis.
#[derive(Clone, Copy, Debug)]
pub enum LeftOut {
    /// Its key is not in play from the moment to the report point, the slice `until`, on the ways on which its chord goes on so.
    /// Only the keys on the tonics given are.
    KeyNotInPlay { in_play: Tonics, until: usize },
    /// The notes do not bear it out over the span of its chord.
    NotBorneOut { lacking: Lacking, over: ChordSpan },
    /// Its chord has let go of its root or seventh.
    LetGo(LetGo),
    /// A note sounding at the moment keeps it out.
    KeptOut(Stray),
}

/// What became of a reading of a hypothesis, or of one span of its chord.
pub type Outcome = Result<Offered, LeftOut>;

/// Returns the one outcome that tells what became of a reading, given that of each of its spans. One that offers it is
/// enough: the first that the notes bear out, or else the first of any kind. Where none does, it is the first of those that
/// passed the most tests.
pub fn telling<'a>(outcomes: impl IntoIterator<Item = &'a Outcome>) -> Option<Outcome> {
    let place = |outcome: &&Outcome| match outcome {
        Ok(offered) => (false, usize::from(!offered.is_borne_out())),
        Err(left_out) => (true, LeftOut::TESTS - left_out.tests_passed()),
    };
    outcomes.into_iter().min_by_key(place).copied()
}

impl Offered {
    pub fn is_borne_out(&self) -> bool {
        matches!(self, Offered::BorneOut { .. })
    }

    /// Reports whether the notes bear out `chord`, a dominant seventh, only without its third.
    pub fn lacks_third(&self, chord: Chord) -> bool {
        matches!(self, Offered::BorneOut { notes, .. } if notes.lack_third(chord))
    }
}

impl LeftOut {
    /// How many tests a reading faces.
    pub const TESTS: usize = 4;

    /// How many of them it had passed when it was left out.
    pub fn tests_passed(&self) -> usize {
        match self {
            LeftOut::KeyNotInPlay { .. } => 0,
            LeftOut::NotBorneOut { .. } => 1,
            LeftOut::LetGo(_) => 2,
            LeftOut::KeptOut(_) => 3,
        }
    }
}

impl Reason for Offered {
    fn rule(&self) -> &'static str {
        match self {
            Offered::BorneOut { bass: BassHeard::AtMoment, .. } => "pool.borne_out",
            Offered::BorneOut { bass: BassHeard::LedChord, .. } => "pool.borne_out.led_by_bass",
            Offered::BorneOut { bass: BassHeard::Leading, .. } => "pool.borne_out.over_leading_bass",
            Offered::BorneOut { bass: BassHeard::UnderFigure, .. } => "pool.borne_out.under_a_figure",
            Offered::BorneOut { bass: BassHeard::ToCome, .. } => "pool.borne_out.root_to_come",
            Offered::BorneOut { bass: BassHeard::Entering, .. } => "pool.borne_out.entering_bass",
            Offered::BorneOut { bass: BassHeard::Suspended, .. } => "pool.borne_out.suspended_bass",
            Offered::BorneOut { bass: BassHeard::UnderLine, .. } => "pool.borne_out.under_a_line",
            Offered::BorneOut { bass: BassHeard::TonicPedal, .. } => "pool.borne_out.tonic_pedal",
            Offered::LeftOpen(_) => "pool.left_open",
            Offered::NoneBorneOut => "pool.none_borne_out",
            Offered::InKeyHeld(..) => "pool.in_key_held",
            Offered::GoesOnAs(..) => "pool.goes_on_as",
        }
    }
}

impl Reason for LeftOut {
    fn rule(&self) -> &'static str {
        match self {
            LeftOut::KeyNotInPlay { .. } => "pool.key_not_in_play",
            LeftOut::NotBorneOut { .. } => "pool.not_borne_out",
            LeftOut::LetGo(_) => "pool.let_go",
            LeftOut::KeptOut(stray) => match stray.why() {
                Why::ChordNotSuggested => "pool.kept_out.chord_not_suggested",
                Why::FigureNote => "pool.kept_out.figure_note",
            },
        }
    }
}
