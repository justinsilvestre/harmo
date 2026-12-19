//! What leaving each hypothesis held reads, and which of them a new segment opens after.

use crate::engine::key::hooks::HeldKey;
use crate::engine::model::{ChordHypothesisId, KeyHypothesisId, KeySegment, Reading};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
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
    pub held: Option<HeldKey>,
    /// Other keys that admission hooks and the sign of a new key read as held: in the search that holds a
    /// listener state, the keys in play in the history's state (`Exits::read_keys_in_play`).
    pub also_held: Vec<HeldKey>,
}

impl KeyExit {
    /// The key the hypothesis holds, then each other key read as held.
    pub fn keys_read(&self) -> impl Iterator<Item = Option<HeldKey>> + '_ {
        std::iter::once(self.held).chain(self.also_held.iter().map(|&key| Some(key)))
    }
}

/// The exits of every hypothesis held.
pub struct Exits {
    pub keys: Vec<KeyExit>,
    /// The exits grouped by what tests whether a sign brings a reading's key into play, found once needed.
    pub sign_classes: std::sync::OnceLock<crate::engine::parents::by_state::SignClasses>,
    /// For each exit in `keys`, what the test of a new chord's entry reads of its history, found once needed.
    pub entries: std::sync::OnceLock<Vec<crate::engine::search::listener::chord::EntryRead>>,
    /// The exits grouped by what the merge at an opening reads of them, found once needed.
    pub merge_classes: std::sync::OnceLock<crate::engine::parents::by_state::MergeClasses>,
    /// What tests of a sign that the history alone settles have found, by exit and what they read of the opening.
    pub settled_signs: crate::engine::parents::by_state::SettledSigns,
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
            sign_classes: std::sync::OnceLock::new(),
            entries: std::sync::OnceLock::new(),
            merge_classes: std::sync::OnceLock::new(),
            settled_signs: Default::default(),
            rehearing: Vec::new(),
        }
    }

    /// Marks the exits whose chord hypothesis the notes at the slice rule out (`listener::rehear::ruled_out`), and
    /// those whose chord was carried unheard through the slice before, which is not held (`listener::key_held`).
    pub fn set_rehearing(&mut self, ruled_out: &std::collections::HashSet<ChordHypothesisId>) {
        let unheard = |exit: &KeyExit| exit.segment.is_some_and(|s| s.heard.listening.unheard);
        self.rehearing = self
            .keys
            .iter()
            .map(|exit| ruled_out.contains(&exit.chord_hypothesis) || unheard(exit))
            .collect();
    }

    /// Reports whether the history of an exit rehears its chord (`rehearing`).
    pub fn rehears(&self, position: usize) -> bool {
        self.rehearing.get(position).copied().unwrap_or(false)
    }

    /// Returns the keys that the exits' hypotheses hold, as admission hooks read them, without repeats:
    /// `None` alone at the start of the piece.
    pub fn held_keys(&self) -> Vec<Option<HeldKey>> {
        let mut keys: Vec<Option<HeldKey>> = Vec::new();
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
            let held_in = |key: Key| HeldKey { key, diatonic_heard: memory.held.diatonic_heard };
            let locals = memory.play.locals.keys();
            exit.also_held = std::iter::once(memory.play.established).chain(locals).map(held_in).collect();
        }
    }

    /// Reports whether the admission hooks let a reading open after the key, or another key, that an exit holds.
    pub fn admits(&self, position: usize, reading: &Reading, rules: &RuleSet) -> bool {
        self.keys[position].keys_read().any(|held| rules.key.admits(held, reading))
    }
}

impl Exits {
    /// Reports whether a new reading may open after the hypothesis of one exit: where it may open after the key
    /// held and does not restate the last segment. A reading whose chord is itself a sign of its key is admitted
    /// after any key (`entry::is_own_sign`).
    pub fn leads_in(&self, position: usize, opening: &Opening, rules: &RuleSet) -> bool {
        self.admits_listening(position, &opening.reading, rules)
            && !restates(self.keys[position].segment.as_ref(), opening)
    }

    /// Reports whether a reading may open after an exit: where the admission hooks let it, or where its chord is itself a sign of its key (`entry::is_own_sign`).
    pub fn admits_listening(&self, position: usize, reading: &Reading, rules: &RuleSet) -> bool {
        crate::rules::key::entry::is_own_sign(reading) || self.admits(position, reading, rules)
    }
}

/// Reports whether a new reading would restate the last segment of the hypothesis it opens after:
/// the same chord, over the same bass, in the same key and function.
/// The two segments would be labelled as one, so the hypothesis carries the reading on instead.
/// A chord carried unheard (`listener::key_held`) is not held, so a new reading never restates it.
pub(crate) fn restates(last: Option<&KeySegment>, opening: &Opening) -> bool {
    last.is_some_and(|last| {
        !last.heard.listening.unheard
            && last.reading() == opening.reading
            && last.heard.bass_tpc() == opening.bass
    })
}

/// Reports whether a new reading would begin again the chord the hypothesis it opens after holds. A chord begins
/// only where the chord changes: the chord held, restated, restruck, over a new bass or in another key, goes on,
/// and the new bass and key are answers of the state that carries it (docs/design/listener-state.md, "Where the
/// chord changes", decision 20).
pub(crate) fn begins_again(last: Option<&KeySegment>, opening: &Opening) -> bool {
    restates(last, opening)
        || last.is_some_and(|last| !last.heard.listening.unheard && last.heard.chord == opening.reading.chord)
}

fn key_exit(moment: &Moment, hypothesis: KeyHypothesisId) -> KeyExit {
    let segment = moment.layers.segment(hypothesis);
    let memory = moment.history(hypothesis).remembered_if_any();
    KeyExit {
        hypothesis,
        chord_hypothesis: moment.layers.key.get(hypothesis).reads,
        segment: Some(segment),
        memory,
        held: memory.map(held_key),
        also_held: Vec::new(),
    }
}

/// Returns the key held in what a hypothesis remembers, as admission hooks read it.
fn held_key(memory: KeyMemory) -> HeldKey {
    HeldKey { key: memory.held.key, diatonic_heard: memory.held.diatonic_heard }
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
