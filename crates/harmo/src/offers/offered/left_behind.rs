//! The readings withheld because their key has been left behind (docs/design/listener-state.md, "A key left behind"): the
//! music has gone on in the key of a cadence, and nothing heard by the report point shows the key again.
//!
//! It acts on the finished list and ends no history, so a history that holds the key may still be offered from once the key
//! shows itself again.

use crate::engine::decision::{Decided, Kept, Reason, stops};
use crate::engine::model::KeyHypothesisId;
use crate::engine::rule::Citation;
use crate::heard::Heard;
use crate::offers::beat::BEAT_LEVEL;
use crate::offers::offered::by_states::Given;
use crate::offers::order::cost::Removal;
use crate::rules::grounds::{ChordHeld, HeardNote, HeardNotes};
use crate::rules::key::left_behind::ChordsStated;
use crate::rules::key::sign::is_dominant_of;
use crate::rules::sources::{ALDWELL_SCHACHTER_CADWALLADER_2019, KOSTKA_PAYNE_ALMEN_2023};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};

/// The test that withholds a reading, with its sources.
pub const LEFT_BEHIND: Removal = Removal {
    id: "offers.key_left_behind",
    summary: "Withholds a reading in a key that the music has left behind. Once a cadence has arrived in another key, a key held \
              before is left behind where the new key's own dominant leads to its tonic again, by a seventh chord, a \
              leading-tone chord, or a triad that the old key lacks. It stays so until its own dominant sounds as a seventh \
              chord, a leading-tone chord or a triad with a leading tone that the new key lacks, its augmented sixth sounds, \
              its tonic follows its dominant, or its tonic sounds in root position where the new key lacks it. The chords \
              before such a sign are offered in it again, back to the last one on a beat that it lacks. A key a fifth from the \
              new one is not left behind, and nothing is withheld where no reading in the new key is offered.",
    citations: &[
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 248 (\"no temporary tonic can long function as such without the participation of its own dominant\"); \
                      p. 252 (the return, by the I chord \"in a place of some prominence\" or by the dominant seventh, whose 4 \
                      \"helps to neutralize the temporary key\"; \"a double meaning: I of V and V of I\")",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 304 (the change placed by backing up from the first chord of the new key); p. 383 (the augmented sixth \
                      makes a modulation clear)",
        },
    ],
    provenance: "measured by the bench on tune, 975 pieces, against main b5fde37d: 4.20 doubtful readings a moment against 4.26, an \
                 acceptable whole reading lost at 0.004 points of the music, and both experts' keys as often",
};

/// Why a reading is withheld: the music has left its key for the key of a cadence, in which another reading is offered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeftBehind {
    pub key: Key,
    pub cadence: Key,
    /// The slice since which the key is left behind: the chord there told that the music goes on in the key of the cadence.
    pub since: usize,
    /// The slice up to which the key was looked for again: the report point, or a chord on a beat before it that the key lacks.
    pub until: usize,
}

impl Reason for LeftBehind {
    fn rule(&self) -> &'static str {
        LEFT_BEHIND.id
    }
}

/// How the music left a key behind.
#[derive(Clone, Debug, PartialEq)]
pub struct HowLeft {
    /// The cadence after which it did.
    pub cadence: CadenceHeard,
    /// The dominant of the cadence's key that sounded after it and tells that key from the one left behind, and then the tonic.
    pub dominant: ChordSounding,
    pub tonic: ChordSounding,
    /// Whether that tonic arrives as a cadence in the key again.
    pub is_cadence: bool,
    /// A later cadence in another key and the slice where it arrived, where there is one: the last such.
    pub later: Option<(Key, usize)>,
}

/// A cadence as the search heard it for all interpretations at once.
#[derive(Clone, Debug, PartialEq)]
pub struct CadenceHeard {
    pub key: Key,
    /// The tonic with which it arrives.
    pub tonic: ChordSounding,
    /// The dominant before it, as most of the interpretations that hear the cadence hold it.
    pub dominant: Option<ChordHeld>,
}

/// A chord that the notes of a slice state, with those of its notes that sound there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChordSounding {
    pub chord: Chord,
    pub at: usize,
    pub notes: HeardNotes,
}

impl ChordSounding {
    fn at(slices: &[Slice], at: usize, chord: Chord) -> ChordSounding {
        let sounding = |member| HeardNote::find(slices, at, |note| note.tpc == member);
        ChordSounding { chord, at, notes: HeardNotes::found(chord.members().filter_map(sounding)) }
    }
}

/// Finds the chords by which the music left a key behind, from what was remembered after each slice: back from the slice where
/// the key was gone, the tonic there, the dominant that told the keys apart before it, and the cadence before both.
pub fn how_left(heard: &Heard, why: &LeftBehind) -> Option<HowLeft> {
    let (slices, left) = (heard.slices(), why.key.tonic);
    let is_gone = |&at: &usize| heard.keys_behind(at).is_some_and(|behind| behind.is_gone(why.key));
    let gone = (0..=why.since).rev().take_while(is_gone).last()?;
    let cadence_before =
        |end: usize| (0..end).rev().find_map(|at| heard.cadence_arriving(at).map(|key| (key, at)));
    let (key, arrived) = cadence_before(gone)?;
    let stated = |at: usize| ChordsStated::by(&slices[at].notes);
    let triad = Chord::new(key.tonic, if key.mode == Mode::Major { Quality::Major } else { Quality::Minor });
    // Where a cadence arrives, its tonic may sound with notes that state no chord.
    let is_cadence = heard.cadence_arriving(gone).is_some();
    let tonic = stated(gone).tonic_triad(key.tonic).or(is_cadence.then_some(triad))?;
    let tonic = ChordSounding::at(slices, gone, tonic);
    // The tonic itself tells nothing apart, though its notes may also be heard as another chord.
    let dominant = (arrived..gone).rev().find_map(|at| {
        let chords = stated(at);
        let chord = chords.approaching(key, left).filter(|_| !chords.have_tonic(key.tonic));
        chord.map(|chord| ChordSounding::at(slices, at, chord))
    })?;
    let last = cadence_before(heard.now() + 1).filter(|(last, _)| last.tonic != key.tonic);
    let cadence = CadenceHeard {
        key,
        tonic: ChordSounding::at(slices, arrived, triad),
        dominant: dominant_before(heard, (key, arrived)),
    };
    Some(HowLeft { cadence, dominant, tonic, is_cadence, later: last })
}

/// The dominant that most of the interpretations which hear a cadence arrive at a slice hold before its tonic, or where the search
/// kept none of them, most of those that hear the tonic there with the key in play.
fn dominant_before(heard: &Heard, (key, at): (Key, usize)) -> Option<ChordHeld> {
    let first = at.checked_sub(1).map_or(0, |before| heard.first_stored_after(before));
    let is_open = |id: KeyHypothesisId| {
        let keys = heard.keys_in_play(id).filter(|_| id != KeyHypothesisId::NONE);
        keys.is_some_and(|keys| keys.play.cadence_open && keys.play.in_play() == Some(key))
    };
    let mut held: Vec<(ChordHeld, (usize, usize))> = Vec::new();
    for id in (first..heard.first_stored_after(at)).map(KeyHypothesisId::new) {
        let previous = heard.previous_of(id);
        let is_in_play = heard.keys_in_play(id).is_some_and(|keys| keys.play.holds(key));
        let hears_tonic = heard.segment(id).heard.chord.root == key.tonic && is_in_play;
        if !hears_tonic || previous == KeyHypothesisId::NONE {
            continue;
        }
        let arrives = usize::from(is_open(id) && !is_open(heard.parent_of(id)));
        let before = ChordHeld::of(&heard.segment(previous).heard);
        match held.iter_mut().find(|(other, _)| *other == before) {
            Some((_, (arriving, all))) => {
                *arriving += arrives;
                *all += 1;
            }
            None => held.push((before, (arrives, 1))),
        }
    }
    held.retain(|(before, _)| is_dominant_of(before.chord, key));
    held.into_iter().rev().max_by_key(|(_, count)| *count).map(|(before, _)| before)
}

/// Withholds the readings whose key has been left behind, where a reading in the key of the cadence is offered beside them.
pub fn withhold<K>(heard: &Heard, listed: Kept<Given, K>) -> Decided<Given, (K, ()), LeftBehind> {
    let behind = heard.keys_behind(heard.now()).unwrap_or_default();
    let is_heard_on =
        |cadence: &Key| listed.iter().any(|(given, _)| given.label().key.tonic == cadence.tonic);
    let cadence = behind.cadence.filter(is_heard_on);
    let left = |key: Key| if behind.has_left(key) { stays_left_until(heard, key) } else { None };
    let decide = |given: &Given| {
        let key = given.label().key;
        match cadence {
            Some(cadence) => {
                let left = left(key);
                stops(left.map(|until| LeftBehind { key, cadence, since: left_since(heard, key), until }))
            }
            None => Ok(()),
        }
    };
    listed.then(decide, None)
}

/// Returns the slice since which a key that is left behind at the moment has been so.
fn left_since(heard: &Heard, key: Key) -> usize {
    let is_left = |&at: &usize| heard.keys_behind(at).is_some_and(|behind| behind.has_left(key));
    (0..=heard.now()).rev().take_while(is_left).last().unwrap_or(heard.now())
}

/// Returns the slice up to which the key left behind does not show itself again: the report point, or the first chord on a beat
/// that it lacks. `None` where it shows itself again by then, with no chord on a beat from the moment up to there that it lacks.
/// Off the beat, passing notes often make a chord by chance.
/// The chords before its sign are then common chords, and the change is placed by backing up from the sign (Kostka, Payne
/// and Almén 2023, p. 304).
fn stays_left_until(heard: &Heard, key: Key) -> Option<usize> {
    for at in heard.now()..=heard.last() {
        if at > heard.now() && heard.keys_behind(at).is_some_and(|behind| behind.is_back(key)) {
            return None;
        }
        let slice = &heard.slices()[at];
        if slice.metric_level >= BEAT_LEVEL && ChordsStated::by(&slice.notes).contradict(key.tonic) {
            return Some(at);
        }
    }
    Some(heard.last())
}
