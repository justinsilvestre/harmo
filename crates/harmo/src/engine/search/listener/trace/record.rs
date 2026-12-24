//! What a trace records (`search::listener::trace`).

use crate::engine::key::hooks::Admitted;
use crate::engine::model::KeyHypothesisId;
use crate::engine::parents::opens::{GivesWay, KeptOut, Opens};
use crate::engine::search::audit::Outcome;
use crate::engine::search::evidence::Contradicted;
use crate::engine::search::listener::chord::NoEntry;
use crate::engine::search::listener::keys::{NamedIn, OutOfPlay};
use crate::engine::search::listener::merge::{MergedInto, Stands};
use crate::engine::search::listener::opening::OutOfOpening;
use crate::memory::key::play::KeyPlay;
use crate::pitch::Tpc;
use crate::rules::chord::condition::Ruled;
use crate::rules::chord::condition::stray::Stray;
use crate::rules::chord::condition::unresolved::{NoKind, NoteOutside};
use crate::rules::chord::nonchord_tone::{Motion, NoteLine};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::rules::key::in_play::Sign;
use crate::rules::key::sign::SignTest;
use crate::score::slicing::{Slice, SliceNote};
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
    /// Its new chord does not enter.
    NoEntry(NoEntry),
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

impl From<Contradicted> for Fate {
    fn from(why: Contradicted) -> Fate {
        match why {
            Contradicted::Ruled(by) => Fate::Ruled(by.ruled),
            Contradicted::NoEntry(why) => Fate::NoEntry(why),
        }
    }
}

impl From<OutOfOpening> for Fate {
    fn from(why: OutOfOpening) -> Fate {
        match why {
            OutOfOpening::OutsideScale => Fate::OpeningScale,
            OutOfOpening::SettledElsewhere => Fate::OpeningSettled,
        }
    }
}

impl From<OutOfPlay> for Fate {
    fn from(why: OutOfPlay) -> Fate {
        match why {
            OutOfPlay::OpeningKeyLacks => Fate::OpeningKeyLacks,
            OutOfPlay::NotInPlay => Fate::KeyOutOfPlay,
            OutOfPlay::PivotUnborne => Fate::PivotUnborne,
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
    pub fn of(outside: NoteOutside, (slices, index): (&[Slice], usize)) -> Culprit {
        let onset = outside.onset as usize;
        let note = slices[onset].notes[outside.note as usize];
        let line = NoteLine::heard_by_listener(slices, onset, &note, slices[index].start + LOOK_AHEAD);
        Culprit { onset, note, approach: line.approach(), departure: line.departure(), why: outside.why }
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
    /// Where a note outside its chord keeps that chord from giving way: that note.
    pub owed: Option<Culprit>,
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

/// The keys an interpretation holds, and since where, as its own history shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeysHeld {
    pub established: Key,
    /// Whether the key established is still an unsettled opening reading.
    pub opening: bool,
    /// The first slice since which it has held the key established, as it holds it now.
    pub since: usize,
    /// Whether it held the same key just before `since` as an unsettled opening reading: the slice where that reading
    /// was settled on it.
    pub settled_at_since: bool,
    /// The other keys in play as local tonics, each with the first slice since which it has been in play.
    pub locals: Vec<(Key, usize)>,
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

/// Why the reading's key, a local key of an interpretation, is not among its keys in play after a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalLeft {
    /// A sign of a third key brought that key in in its place, the key held then given with it.
    Replaced(SignHeard, Key),
    /// It lapsed as the chord after its applied chord's resolution began (decision 17).
    Lapsed,
    /// The music went on in the key held, or a cadence in the key held ended it.
    GoesOn,
}

/// Where the reading's key last left, as a local key, the interpretations that lead to a hypothesis: the slice, and
/// why it left each of them that left it there.
pub type LeftAt = (usize, Vec<LocalLeft>);

/// What stands for the bass of a chord at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BassHeard {
    /// Its bass is the bass heard, or a member of the chord heard below it since the chord began.
    AtMoment,
    /// The note that led the chord, though it no longer sounds (decision 52).
    LedChord,
    /// The lowest of the notes that stated the chord before a line went on alone (decision 55).
    UnderLine,
    /// None of its notes: a tonic pedal sounds below it (decision 54).
    TonicPedal,
}

/// What the offering found of a reading of the moment in the reading's key and chord.
#[derive(Clone, Debug)]
pub struct OfferEntry {
    pub label: Label,
    /// The spans of its chord, from where it began to where it ended on a way the music went on, each with whether
    /// its key is in play there and whether the notes bear it out.
    pub spans: Vec<(usize, usize, bool, bool)>,
    /// The note sounding at the moment that keeps its chord from being offered there.
    pub stray: Option<Stray>,
    /// Whether it is offered as a chord that the notes of the moment leave open, since every reading they bear out leaves
    /// one of them outside its chord.
    pub is_left_open: bool,
    /// What stands for the bass of its chord at the moment.
    pub bass: BassHeard,
    /// Whether it is left out as a seventh chord whose root or seventh has not sounded.
    pub lacks_member: Option<bool>,
    /// Why it is left out as too costly to believe beside the cheapest reading, where it is (`offers::order::cost`).
    pub too_costly: Option<String>,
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
    /// The keys given up, each with the slice where it was and the key it was given up for.
    pub given_up: Vec<(usize, Key, Key)>,
    /// The slices whose notes fit no chord that an interpretation held or could hear begin, where each went on with the
    /// chord it held.
    pub unfitted: Vec<usize>,
    pub offer_entries: Vec<OfferEntry>,
    /// Each change in how the reading's key stands, from the first slice to the moment, with the slice after which
    /// it holds.
    pub standing: Vec<(usize, Standing)>,
    /// Where the reading's key last left, as a local key, the interpretations that lead to those held at the moment's
    /// slice, and why; none where it never left them so, or stands in them there.
    pub local_left: Option<LeftAt>,
    /// The same for each hypothesis stored after the last slice recorded, up to the moment.
    pub(super) left_by: std::collections::HashMap<KeyHypothesisId, LeftAt>,
    /// The same for each hypothesis held at the slice being recorded, until it is stored.
    pub(super) pending_left: Vec<Option<LeftAt>>,
    /// Whether the notes bear out any reading of the moment, as the offering judged.
    pub any_borne_out: Option<bool>,
    /// The hypotheses stored after the last slice recorded that follow the reading on.
    pub(super) carriers: HashSet<KeyHypothesisId>,
    /// Whether each hypothesis held at the slice being recorded follows the reading on, until it is stored.
    pub(super) pending_carriers: Vec<bool>,
    /// Why each interpretation followed may name the chord it holds in the key it does, by the slice and the reading it
    /// gives that chord.
    pub named: Vec<(usize, Label, NamedIn)>,
    /// Each key that left the opening reading because a note sounded outside its scale, with the slice and those
    /// notes, the first time at each slice.
    pub opening_out: Vec<(usize, Key, Vec<Tpc>)>,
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
            given_up: Vec::new(),
            unfitted: Vec::new(),
            offer_entries: Vec::new(),
            standing: Vec::new(),
            local_left: None,
            left_by: std::collections::HashMap::new(),
            pending_left: Vec::new(),
            any_borne_out: None,
            carriers: HashSet::new(),
            pending_carriers: Vec::new(),
            named: Vec::new(),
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
