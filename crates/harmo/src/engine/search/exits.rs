//! What leaving each hypothesis held reads, and which of them a new segment opens after.

use crate::engine::model::{ChordHypothesisId, KeyHypothesisId, KeySegment};
use crate::engine::moment::Moment;
use crate::engine::parents::opens::Opens;
use crate::engine::search::proposals::Opening;
use crate::memory::key::KeyMemory;
use crate::theory::key::Key;

/// What a new segment opened after a hypothesis on the moment's slice reads of it.
pub struct KeyExit {
    /// The hypothesis, or `KeyHypothesisId::NONE` at the start of the piece.
    pub hypothesis: KeyHypothesisId,
    /// The chord hypothesis that the hypothesis interprets, or `ChordHypothesisId::NONE` at the start of the piece.
    pub chord_hypothesis: ChordHypothesisId,
    /// The hypothesis's last segment, or `None` at the start of the piece.
    pub segment: Option<KeySegment>,
    /// What the hypothesis remembers once its last segment closes, or `None` at the start of the piece.
    /// Every reading opened after the hypothesis shares it.
    pub memory: Option<KeyMemory>,
    /// The key the hypothesis holds once its last segment closes, as admission hooks read it,
    /// or `None` at the start of the piece.
    pub held: Option<Key>,
    /// Other keys that admission hooks and the sign of a new key read as held: in the search that holds a
    /// listener state, the keys in play in the history's state (`Exits::read_keys_in_play`).
    pub also_held: Vec<Key>,
}

impl KeyExit {
    /// The key the hypothesis holds, then each other key read as held.
    pub fn keys_read(&self) -> impl Iterator<Item = Option<Key>> + '_ {
        std::iter::once(self.held).chain(self.also_held.iter().map(|&key| Some(key)))
    }
}

/// The exits of every hypothesis held.
pub struct Exits {
    pub keys: Vec<KeyExit>,
    /// The exits grouped by what the tests of a new reading's key read of them, found once needed.
    pub key_classes: std::sync::OnceLock<crate::engine::parents::opens::KeyClasses>,
    /// The exits grouped by what the merge at an opening reads of them, found once needed.
    pub merge_classes: std::sync::OnceLock<crate::engine::parents::by_state::MergeClasses>,
    /// The states that the exits leave once a chord opens after them, as found so far.
    pub states_found: std::sync::Mutex<crate::engine::parents::by_state::StatesFound>,
    /// What the tests of a new reading's key that the history alone settles have found, by class and key.
    pub settled_keys: crate::engine::parents::opens::SettledKeys,
    /// The notes heard from the slice up to the look-ahead, which the searches for a sign read.
    pub notes_ahead: crate::rules::key::sign::NotesAhead,
    /// The lines of the notes pending at the slice, which the tests of whether a chord may give way read.
    pub pending_lines: crate::rules::chord::condition::unresolved::PendingLines,
    /// For each exit in `keys`, whether its history rehears its chord: the notes at the slice rule that chord out,
    /// so a new chord opens after it whatever the tests that keep a chord from giving way say
    /// (`listener::rehear`).
    pub rehearing: Vec<bool>,
}

/// A hypothesis that a new reading opens after.
#[derive(Clone, Copy)]
pub struct Predecessor {
    /// The position of the hypothesis's exit in `Exits::keys`.
    pub exit: usize,
    /// Why it opens after it.
    pub opens: Opens,
}

impl Exits {
    /// Returns the exits of the hypotheses held,
    /// or the exit from the start of the piece when none is held.
    pub fn of(moment: &Moment, held: &[KeyHypothesisId]) -> Exits {
        let mut keys: Vec<KeyExit> = held.iter().map(|&hypothesis| key_exit(moment, hypothesis)).collect();
        if held.is_empty() {
            keys.push(key_exit_from_start());
        }
        Exits {
            keys,
            key_classes: std::sync::OnceLock::new(),
            merge_classes: std::sync::OnceLock::new(),
            states_found: Default::default(),
            settled_keys: Default::default(),
            notes_ahead: Default::default(),
            pending_lines: Default::default(),
            rehearing: Vec::new(),
        }
    }

    /// Returns the exits as the search reads them, with the keys in play in each history's state.
    pub fn held(moment: &Moment, held: &[KeyHypothesisId]) -> Exits {
        let mut exits = Exits::of(moment, held);
        exits.read_keys_in_play();
        exits
    }

    /// Marks the exits whose chord hypothesis the notes at the slice rule out (`listener::rehear::ruled_out`).
    pub fn set_rehearing(&mut self, ruled_out: &std::collections::HashSet<ChordHypothesisId>) {
        self.rehearing = self.keys.iter().map(|exit| ruled_out.contains(&exit.chord_hypothesis)).collect();
    }

    /// Reports whether the history of an exit rehears its chord (`rehearing`).
    pub fn rehears(&self, position: usize) -> bool {
        self.rehearing.get(position).copied().unwrap_or(false)
    }

    /// Returns the keys that the exits' hypotheses hold, as admission hooks read them, without repeats:
    /// `None` alone at the start of the piece.
    pub fn held_keys(&self) -> Vec<Option<Key>> {
        let mut keys: Vec<Option<Key>> = Vec::new();
        for exit in &self.keys {
            for held in exit.keys_read() {
                if !keys.contains(&held) {
                    keys.push(held);
                }
            }
        }
        keys
    }

    /// Has the tests of what may open after each exit read the keys in play in its history's state, the key
    /// established and the keys possibly in play beside it, as held, beside the key its history names its last chord in.
    /// In the search, the key a chord is named in is an answer to an open question
    /// (`search::listener::answers`), and a new reading enters after every answer to it as after any.
    pub fn read_keys_in_play(&mut self) {
        for exit in &mut self.keys {
            let Some(memory) = exit.memory else { continue };
            let locals = memory.play.locals.keys();
            exit.also_held = std::iter::once(memory.play.established).chain(locals).collect();
        }
    }
}

/// Reports whether a new reading would restate the last segment of the hypothesis it opens after:
/// the same chord, over the same bass, in the same key and function.
/// The two segments would be labelled as one, so the hypothesis carries the reading on instead.
pub(crate) fn restates(last: Option<&KeySegment>, opening: &Opening) -> bool {
    last.is_some_and(|last| last.reading() == opening.reading && last.heard.bass_tpc() == opening.bass)
}

/// Reports whether a new reading would begin again the chord the hypothesis it opens after holds. A chord begins
/// only where the chord changes: the chord held, restated, restruck, over a new bass or in another key, goes on,
/// and the new bass and key are answers of the state that carries it (docs/design/listener-state.md, "Where the
/// chord changes", decision 20).
pub(crate) fn begins_again(last: Option<&KeySegment>, opening: &Opening) -> bool {
    restates(last, opening) || last.is_some_and(|last| last.heard.chord == opening.reading.chord)
}

fn key_exit(moment: &Moment, hypothesis: KeyHypothesisId) -> KeyExit {
    let segment = moment.layers.segment(hypothesis);
    let memory = moment.history(hypothesis).remembered_if_any();
    KeyExit {
        hypothesis,
        chord_hypothesis: moment.layers.key.get(hypothesis).reads,
        segment: Some(segment),
        memory,
        held: memory.map(|memory| memory.held.key),
        also_held: Vec::new(),
    }
}

fn key_exit_from_start() -> KeyExit {
    KeyExit {
        hypothesis: KeyHypothesisId::NONE,
        chord_hypothesis: ChordHypothesisId::NONE,
        segment: None,
        memory: None,
        held: None,
        also_held: Vec::new(),
    }
}
