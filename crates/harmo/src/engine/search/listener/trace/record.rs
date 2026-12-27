//! What a trace records (`search::listener::trace`).

use crate::engine::key::account::{KeyEvent, KeyStanding};
use crate::engine::key::hooks::Admitted;
use crate::engine::model::KeyHypothesisId;
use crate::engine::parents::opens::{GivesWay, KeptOut, Opens};
use crate::engine::search::audit::Outcome;
use crate::engine::search::listener::keys::OutOfPlay;
use crate::engine::search::listener::merge::{MergedInto, Stands};
use crate::engine::search::listener::opening::OutOfOpening;
use crate::memory::key::key_set::KeySet;
use crate::memory::key::play::KeyPlay;
use crate::offers::offer::pool::reasons::LeftOut;
use crate::offers::offered::reasons::{LetIn, NotOffered};
use crate::pitch::Tpc;
use crate::rules::chord::condition::unresolved::NoKind;
use crate::rules::chord::condition::{Ruled, RuledBy};
use crate::rules::chord::nonchord_tone::{Motion, NoteLine};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::rules::grounds::ChordHeld;
use crate::rules::grounds::NoteInLine;
use crate::rules::key::given_up::Left;
use crate::rules::key::in_play::Signed;
use crate::rules::key::sign::SignTest;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::key::Key;
use crate::theory::label::Label;
use std::collections::{HashMap, HashSet};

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

impl From<RuledBy> for Fate {
    fn from(why: RuledBy) -> Fate {
        Fate::Ruled(why.ruled())
    }
}

impl From<OutOfOpening> for Fate {
    fn from(why: OutOfOpening) -> Fate {
        match why {
            OutOfOpening::OutsideScale(_) => Fate::OpeningScale,
            OutOfOpening::SettledElsewhere(_) => Fate::OpeningSettled,
        }
    }
}

impl From<OutOfPlay> for Fate {
    fn from(why: OutOfPlay) -> Fate {
        match why {
            OutOfPlay::OpeningKeyLacks(_) => Fate::OpeningKeyLacks,
            OutOfPlay::NotInPlay(_) => Fate::KeyOutOfPlay,
            OutOfPlay::PivotUnborne(_) => Fate::PivotUnborne,
        }
    }
}

impl From<Stands> for Fate {
    fn from(why: Stands) -> Fate {
        match why {
            Stands::ForState => Fate::Held,
            Stands::AsAnswer(_) => Fate::Answer,
        }
    }
}

impl From<MergedInto> for Fate {
    fn from(_: MergedInto) -> Fate {
        Fate::Merged
    }
}

/// How many interpretations met a fate at a slice, by the reading they give the moment, the chord they hold now and
/// the note that ruled that chord out, where one did.
#[derive(Clone, Debug)]
pub struct FateCount {
    pub slice: usize,
    pub fate: Fate,
    pub reading: Label,
    pub now: Label,
    pub culprit: Option<Culprit>,
    pub count: usize,
    /// The other fates that the same step would have given them, had it not been this one, each set with how many
    /// interpretations it goes for.
    pub also: Vec<(Vec<Fate>, usize)>,
}

/// A note outside a chord whose line rules the chord out, as the chord conditions judged it.
#[derive(Clone, Copy, Debug)]
pub struct Culprit {
    /// The slice where the note was struck.
    pub onset: usize,
    pub note: SliceNote,
    /// How its line approaches it and leaves it, as far as the listener has heard.
    pub approach: Motion,
    pub departure: Motion,
    pub why: NoKind,
}

impl Culprit {
    /// Returns a note that keeps a chord from giving way or rules it out at slice `index`, with its line as the
    /// listener heard it there.
    pub fn of((outside, why): (NoteInLine, NoKind), (slices, index): (&[Slice], usize)) -> Culprit {
        let (onset, note) = (outside.note.slice(), *outside.note.note(slices));
        let line = NoteLine::heard_by_listener(slices, onset, &note, slices[index].start + LOOK_AHEAD);
        Culprit { onset, note, approach: line.approach(), departure: line.departure(), why }
    }
}

impl PartialEq for Culprit {
    fn eq(&self, other: &Culprit) -> bool {
        let note = |c: &Culprit| (c.onset, c.note.midi, c.note.tpc, c.note.part, c.note.voice);
        note(self) == note(other) && self.why == other.why
    }
}

impl Eq for Culprit {}

/// Whether the reading's chord could be proposed at a slice up to the moment.
#[derive(Clone, Debug)]
pub struct Proposal {
    pub slice: usize,
    /// Whether the notes proposed the reading's chord.
    pub chord: bool,
    /// Whether the vocabulary names that chord so in the reading's key.
    pub named: bool,
    /// Why the key held of some interpretation admits that reading there, where one does.
    pub admitted: Option<Admitted>,
    /// The ids of the rules that proposed the reading's chord there.
    pub by: Vec<&'static str>,
    /// Each rule that did not propose the reading's chord there, with the tests it failed.
    pub missed: Vec<(&'static str, Vec<crate::rules::chord::proposal::Unproposed>)>,
}

/// A new reading of the reading's chord in its key, proposed at a slice up to the moment.
#[derive(Clone, Debug)]
pub struct Opening {
    pub slice: usize,
    pub reading: Label,
    /// After how many held interpretations it opens.
    pub parents: usize,
    /// What became of it after the held interpretations, each kind with how many: whether a test kept it from
    /// opening after them, the keys they held, and the tests of a sign made.
    pub tried: Vec<(Tried, usize)>,
    /// Those held interpretations, stored at the slice before, in the order of `tried`.
    pub after: Vec<Vec<KeyHypothesisId>>,
}

impl Opening {
    /// How many held interpretations each test kept it from opening after (`None`: no test did).
    pub fn kept_from(&self) -> Vec<(Option<Outcome>, usize)> {
        let mut kept: Vec<(Option<Outcome>, usize)> = Vec::new();
        for (tried, count) in &self.tried {
            match kept.iter_mut().find(|(o, _)| *o == tried.outcome()) {
                Some(entry) => entry.1 += count,
                None => kept.push((tried.outcome(), *count)),
            }
        }
        kept
    }
}

/// A held interpretation that a new reading was tried after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tried {
    /// Why the reading opens after it, or why it does not.
    pub decision: Result<Opens, KeptOut>,
    /// The other reasons that would have kept the reading out, had the one that decided not.
    pub also: Vec<KeptOut>,
    /// The keys it holds, or `None` at the start of the piece.
    pub keys: Option<KeysHeld>,
    /// The reading of its last segment.
    pub previous: Option<Label>,
    /// The slice where its last segment began.
    pub previous_start: Option<usize>,
    /// Where no sign was heard: for each key it holds, the tests of a sign of the reading's key made from it and
    /// whether each passed (`rules::key::sign::sign_found`).
    pub signs: Vec<(Key, Vec<(SignTest, bool)>)>,
    /// Where a pedal point under its chord keeps that chord from giving way: that note.
    pub pedal: Option<Culprit>,
}

impl Tried {
    /// The test that kept the reading from opening after it, or `None` where none did.
    pub fn outcome(&self) -> Option<Outcome> {
        self.decision.err().map(Outcome::from)
    }

    /// Whether the notes rule out the chord it holds, so that the reading opens as its chord reheard
    /// (`listener::rehear`).
    pub fn is_reheard(&self) -> bool {
        matches!(self.decision, Ok(Opens { before: GivesWay::Reheard, .. }))
    }
}

/// The keys an interpretation holds. How each came to stand so is told by its account (`engine::key::account`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeysHeld {
    /// The key established, or the opening reading while `opening` holds.
    pub established: Key,
    pub opening: bool,
    /// The local tonics held possible beside it.
    pub locals: KeySet,
}

impl KeysHeld {
    pub fn of(play: &KeyPlay) -> KeysHeld {
        let locals = play.locals.keys().filter(|key| *key != play.established).collect();
        KeysHeld { established: play.established, opening: play.opening, locals }
    }

    /// The key established, then the local tonics.
    pub fn keys(&self) -> impl Iterator<Item = Key> + use<> {
        std::iter::once(self.established).chain(self.locals.iter())
    }
}

/// How the reading's key stands in the interpretations that hear its chord, from their accounts
/// (`engine::key::account`), which the record gets once the search is done.
#[derive(Clone, Debug, Default)]
pub struct KeysTold {
    /// In those that begin its chord, by the slice where they do.
    pub begun: Vec<Standings>,
    /// In those that give the moment the reading, or later come to name its chord so.
    pub given: Option<Standings>,
    /// The keys that signs settled the opening reading on up to the report point.
    pub settled: Vec<KeyEvent>,
    /// Every key of the interpretations after which the reading was tried, by the keys they hold.
    pub tried: Vec<KeysTried>,
}

/// How each key stands in the interpretations that hold the same keys and after which the reading was tried at a slice.
#[derive(Clone, Debug)]
pub struct KeysTried {
    pub slice: usize,
    pub held: KeysHeld,
    pub each: Vec<KeyStanding>,
}

/// How a key stands in some interpretations after a slice.
#[derive(Clone, Debug)]
pub struct Standings {
    pub slice: usize,
    pub each: Vec<KeyStanding>,
    /// Whether every interpretation held after the slice holds the same key established.
    pub in_all: bool,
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

/// Why the reading's key, a local key of an interpretation, is not among its keys in play after a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalLeft {
    /// A sign of a third key brought that key in in its place, beside the key held, in the chord given.
    Replaced { key: Key, by: Signed, held: Key, heard: ChordHeld },
    /// It lapsed as a chord that is not its own began after its applied chord's resolution (decision 17).
    Lapsed,
    /// The music went on in the key held, or a cadence in the key held ended it.
    GoesOn,
}

/// Where the reading's key last left, as a local key, the interpretations that lead to a hypothesis: the slice, and
/// why it left each of them that left it there.
pub type LeftAt = (usize, Vec<LocalLeft>);

/// What the offering decided of a reading of the moment in the reading's key and chord, as one hypothesis gives it.
#[derive(Clone, Debug)]
pub struct OfferEntry {
    /// The hypothesis, or for another answer to an open question, the first that holds a reading it answers.
    pub hypothesis: KeyHypothesisId,
    pub label: Label,
    pub outcome: Result<LetIn, NotOffered>,
    /// The reading held to which it is another answer, where no hypothesis gives it itself.
    pub answers: Option<Label>,
    /// The other tests of the pool that would have left it out, where the pool did.
    pub also: Vec<LeftOut>,
}

/// How the reading's key stands among the interpretations kept after a slice: the opening key of some, their
/// established key, or a local key beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    pub opening: bool,
    pub established: bool,
    pub local: bool,
}

impl Standing {
    /// Whether the key stands in any interpretation kept.
    pub fn any(self) -> bool {
        self.opening || self.established || self.local
    }
}

/// A key that every history gave up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GivenUp {
    /// The slice where it was given up.
    pub at: usize,
    pub key: Key,
    /// The key it was given up for.
    pub to: Key,
    pub why: Left,
}

/// Everything a trace recorded.
#[derive(Debug)]
pub struct Record {
    pub target: Target,
    pub fates: Vec<FateCount>,
    pub proposals: Vec<Proposal>,
    pub openings: Vec<Opening>,
    pub onward: Vec<Onward>,
    /// Where the chord began in each interpretation stored after the moment's slice that gives the moment the
    /// reading's chord in its key, each slice once, in order.
    pub entry_starts: Vec<usize>,
    /// How the reading's key stands, and by which events.
    pub keys: KeysTold,
    /// The keys given up.
    pub given_up: Vec<GivenUp>,
    /// The slices whose notes fit no chord that an interpretation held or could hear begin, where each went on with the
    /// chord it held.
    pub unfitted: Vec<usize>,
    pub offer_entries: Vec<OfferEntry>,
    /// Each change in how the reading's key stands, from the first slice to the moment, with the slice after which
    /// it holds.
    pub standing: Vec<(usize, Standing)>,
    /// The keys possible from the start that the interpretations held at the moment's slice hold, each once.
    pub possible_keys: Vec<Key>,
    /// Where the reading's key last left, as a local key, the interpretations that lead to those held at the moment's
    /// slice, and why; none where it never left them so, or stands in them there.
    pub local_left: Option<LeftAt>,
    /// The same for each hypothesis stored after the last slice recorded, up to the moment.
    pub(super) left_by: HashMap<KeyHypothesisId, LeftAt>,
    /// The same for each hypothesis held at the slice being recorded, until it is stored.
    pub(super) pending_left: Vec<Option<LeftAt>>,
    /// The hypotheses stored after the last slice recorded that follow the reading on.
    pub(super) carriers: HashSet<KeyHypothesisId>,
    /// Whether each hypothesis held at the slice being recorded follows the reading on, until it is stored.
    pub(super) pending_carriers: Vec<bool>,
    /// Each key that left the opening reading because a note sounded outside its scale, with the slice and those
    /// notes, the first time at each slice.
    pub opening_out: Vec<(usize, Key, Vec<Tpc>)>,
}

impl Record {
    /// Why the offering left the reading out: of the hypotheses that give it, the reason of the first of those from which it
    /// passed the most tests.
    pub fn not_offered(&self) -> Option<&NotOffered> {
        let entries = self.offer_entries.iter().filter(|entry| entry.label == self.target.reading);
        let reasons = entries.filter_map(|entry| entry.outcome.as_ref().err());
        reasons.min_by_key(|why| std::cmp::Reverse(why.tests_passed()))
    }

    pub(super) fn new(target: Target) -> Record {
        Record {
            target,
            fates: Vec::new(),
            proposals: Vec::new(),
            openings: Vec::new(),
            onward: Vec::new(),
            entry_starts: Vec::new(),
            keys: KeysTold::default(),
            given_up: Vec::new(),
            unfitted: Vec::new(),
            offer_entries: Vec::new(),
            standing: Vec::new(),
            possible_keys: Vec::new(),
            local_left: None,
            left_by: HashMap::new(),
            pending_left: Vec::new(),
            carriers: HashSet::new(),
            pending_carriers: Vec::new(),
            opening_out: Vec::new(),
        }
    }

    pub(super) fn count(
        &mut self,
        slice: usize,
        (fate, reading, now): (Fate, Label, Label),
        culprit: Option<Culprit>,
        also: Vec<Fate>,
    ) {
        let same = |f: &&mut FateCount| {
            f.slice == slice && f.fate == fate && f.reading == reading && f.now == now && f.culprit == culprit
        };
        match self.fates.iter_mut().rev().take_while(|f| f.slice == slice).find(same) {
            Some(found) => {
                found.count += 1;
                match found.also.iter_mut().find(|(fates, _)| *fates == also) {
                    Some((_, count)) => *count += 1,
                    None => found.also.push((also, 1)),
                }
            }
            None => {
                let also = vec![(also, 1)];
                self.fates.push(FateCount { slice, fate, reading, now, culprit, count: 1, also });
            }
        }
    }

    /// The fates recorded at a slice.
    pub fn fates_at(&self, slice: usize) -> impl Iterator<Item = &FateCount> {
        self.fates.iter().filter(move |f| f.slice == slice)
    }
}
