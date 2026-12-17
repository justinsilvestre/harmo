//! What a trace records (`search::listener::trace`).

use crate::engine::model::KeyHypothesisId;
use crate::engine::search::audit::Outcome;
use crate::engine::search::pending::PendingKeyHypothesis;
use crate::memory::key::play::KeyPlay;
use crate::rules::chord::condition::Ruled;
use crate::rules::key::in_play::Sign;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use crate::theory::label::Label;
use std::collections::HashSet;

/// The moment and reading traced, and the slices over which the trace follows it.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub reading: Label,
    /// The slice that holds the moment.
    pub at: usize,
    /// The first slice at which the reading's chord is followed: the first of the measure before the moment's.
    pub from: usize,
    /// The report point: the last slice heard when the readings of the moment are offered.
    pub until: usize,
}

impl Target {
    /// Reports whether a label is the reading's chord in its key, over any bass.
    pub fn holds_chord(&self, label: &Label) -> bool {
        let wanted = &self.reading;
        label.key == wanted.key
            && label.tonicized == wanted.tonicized
            && label.root == wanted.root
            && label.quality == wanted.quality
    }
}

/// What became of an interpretation the trace follows at a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// Held for its listener state.
    Held,
    /// Carried beside the interpretation held for its state, as another answer to an open question of that state.
    Answer,
    /// Kept as a past of the interpretation held for the same state.
    Merged,
    /// A chord condition rules its chord out.
    Ruled(Ruled),
    /// Its new chord does not enter: the notes do not point away from the chord before; `line` where they state
    /// no chord.
    NoEntry { line: bool },
    /// Its opening key leaves play: a note sounds outside the key's scale.
    OpeningScale,
    /// Its opening key leaves play: a sign settled the opening reading on another key.
    OpeningSettled,
    /// It names its chord in a key whose scale does not hold the notes heard, while the opening reading is held.
    OpeningKeyLacks,
    /// It names its chord in a key not in play.
    KeyOutOfPlay,
    /// It begins a chord in another key while the key it named the chord before in is still out of play.
    PivotUnborne,
}

/// How many interpretations met a fate at a slice, by the reading they give the moment and the chord they hold now.
#[derive(Clone, Debug)]
pub struct FateCount {
    pub slice: usize,
    pub fate: Fate,
    pub reading: Label,
    pub now: Label,
    pub count: usize,
}

/// Whether the reading's chord could be proposed at a slice up to the moment.
#[derive(Clone, Copy, Debug)]
pub struct Proposal {
    pub slice: usize,
    /// Whether the notes proposed the reading's chord.
    pub chord: bool,
    /// Whether the vocabulary names that chord so in the reading's key.
    pub named: bool,
    /// Whether the key held of some interpretation admits that reading there.
    pub admitted: bool,
}

/// A new reading of the reading's chord in its key, proposed at a slice up to the moment.
#[derive(Clone, Debug)]
pub struct Opening {
    pub slice: usize,
    pub reading: Label,
    /// After how many held interpretations it opens.
    pub parents: usize,
    /// For the held interpretations, how many each test kept it from opening after (`None`: no test did).
    pub kept_from: Vec<(Option<Outcome>, usize)>,
}

/// The keys in play before and after an interpretation opens the reading's chord.
#[derive(Clone, Copy, Debug)]
pub struct KeyAtEntry {
    pub slice: usize,
    pub before: KeyPlay,
    pub after: KeyPlay,
    pub reading: Label,
}

/// The interpretations stored after a slice from the moment on that follow its reading on.
#[derive(Clone, Copy, Debug)]
pub struct Onward {
    pub slice: usize,
    /// How many follow the reading on, in their own history or among their pasts.
    pub states: usize,
    /// How many give the moment the reading's chord in their own history.
    pub own: usize,
    /// How many were stored in all.
    pub held: usize,
}

/// A sign that brought a key into play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SignHeard {
    /// The slice at which the sign was heard.
    pub slice: usize,
    /// Where the chord it is heard in began.
    pub start: usize,
    pub key: Key,
    pub sign: Sign,
    pub chord: Chord,
}

/// How a sign settled an interpretation's opening reading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Settle {
    /// The key's tonic triad after its dominant.
    TonicAfterDominant,
    /// A cadence in a local tonic heard beside the opening reading.
    CadenceInLocal,
    /// A cadence in the opening reading's own key.
    Cadence,
}

/// What the offering found of a reading of the moment in the reading's key and chord.
#[derive(Clone, Debug)]
pub struct OfferEntry {
    pub label: Label,
    /// The spans of its chord, from where it began to where it ended on a way the music went on, each with whether
    /// its key is in play there and whether the notes bear it out.
    pub spans: Vec<(usize, usize, bool, bool)>,
    /// Whether it is left out as a seventh chord whose root or seventh has not sounded.
    pub lacks_member: Option<bool>,
}

/// Everything a trace recorded.
#[derive(Debug)]
pub struct Record {
    pub target: Target,
    pub fates: Vec<FateCount>,
    pub proposals: Vec<Proposal>,
    pub openings: Vec<Opening>,
    pub keys: Vec<KeyAtEntry>,
    pub onward: Vec<Onward>,
    /// Where the chord began in each interpretation stored after the moment's slice that gives the moment the
    /// reading's chord in its key, each slice once, in order.
    pub entry_starts: Vec<usize>,
    pub signs: Vec<SignHeard>,
    pub settle_ways: Vec<(usize, Key, Settle)>,
    /// The keys that signs settled the opening reading on, each with the slice where it was first settled.
    pub settled: Vec<(usize, Key)>,
    pub confirmed: Vec<(usize, Key)>,
    pub offer_entries: Vec<OfferEntry>,
    /// Whether the notes bear out any reading of the moment, as the offering judged.
    pub any_borne_out: Option<bool>,
    /// The hypotheses stored after the last slice recorded that follow the reading on.
    pub(super) carriers: HashSet<KeyHypothesisId>,
    /// Whether each hypothesis held at the slice being recorded follows the reading on, until it is stored.
    pub(super) pending_carriers: Vec<bool>,
    /// The fates that the tests of the listener state noted for the hypotheses they drop at the slice.
    pub(super) noted: Vec<(PendingKeyHypothesis, Fate)>,
}

impl Record {
    pub(super) fn new(target: Target) -> Record {
        Record {
            target,
            fates: Vec::new(),
            proposals: Vec::new(),
            openings: Vec::new(),
            keys: Vec::new(),
            onward: Vec::new(),
            entry_starts: Vec::new(),
            signs: Vec::new(),
            settle_ways: Vec::new(),
            settled: Vec::new(),
            confirmed: Vec::new(),
            offer_entries: Vec::new(),
            any_borne_out: None,
            carriers: HashSet::new(),
            pending_carriers: Vec::new(),
            noted: Vec::new(),
        }
    }

    pub(super) fn count(&mut self, slice: usize, (fate, reading, now): (Fate, Label, Label)) {
        let same =
            |f: &&mut FateCount| f.slice == slice && f.fate == fate && f.reading == reading && f.now == now;
        match self.fates.iter_mut().rev().take_while(|f| f.slice == slice).find(same) {
            Some(found) => found.count += 1,
            None => self.fates.push(FateCount { slice, fate, reading, now, count: 1 }),
        }
    }

    /// The fates recorded at a slice.
    pub fn fates_at(&self, slice: usize) -> impl Iterator<Item = &FateCount> {
        self.fates.iter().filter(move |f| f.slice == slice)
    }
}
