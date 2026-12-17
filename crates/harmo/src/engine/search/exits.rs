//! What leaving each hypothesis in the beam scores, and which of them a new segment opens after.

use crate::engine::chord::hooks::{
    ChordCloseContext, ChordHistory, ChordRivalContext, ChordTransitionContext, Rival,
};
use crate::engine::key::contexts::{KeyCloseContext, KeyDepartureContext, KeyHistory, KeyTransitionContext};
use crate::engine::key::hooks::HeldKey;
use crate::engine::model::{ChordHypothesisId, ChordSegment, KeyHypothesisId, KeySegment, Reading};
use crate::engine::moment::Moment;
use crate::engine::parents::Level;
use crate::engine::parents::hearing::TextureAnalysis;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::proposals::{LayerScores, Opening, ProposedChord};
use crate::memory::key::KeyMemory;
use crate::theory::key::Key;
use std::collections::HashMap;

/// What leaving a chord hypothesis on the moment's slice scores in the chord layer.
pub struct ChordExit {
    /// The chord hypothesis, or `ChordHypothesisId::NONE` at the start of the piece.
    pub chord_hypothesis: ChordHypothesisId,
    /// The chord hypothesis's score before it is left.
    pub score: f32,
    /// The chord close rules' score of the chord hypothesis's last segment.
    pub close: f32,
    /// The chord transition rules' score of opening each proposed chord after the chord hypothesis,
    /// in the order of `Proposals::chords`.
    pub transitions: Vec<f32>,
    /// The chord rival hooks' groups for the last segment, in rule order.
    pub rivals: Vec<Option<Rival>>,
    /// Whether the last segment follows its bass rather than a rival bass.
    pub follows_bass: bool,
}

/// What leaving a hypothesis on the moment's slice scores in the key layer.
/// Its departure scores count only for new readings in another key.
pub struct KeyExit {
    /// The hypothesis, or `KeyHypothesisId::NONE` at the start of the piece.
    pub hypothesis: KeyHypothesisId,
    /// The position in `Exits::chords` of the exit of the chord hypothesis that the hypothesis interprets.
    pub chord_exit: usize,
    /// The hypothesis's own score before it is left, in the key layer alone.
    pub score: f32,
    /// The hypothesis's last segment, or `None` at the start of the piece.
    pub segment: Option<KeySegment>,
    /// The key close rules' score of the last segment.
    pub close: f32,
    pub departures: Vec<f32>,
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

/// The exits of every hypothesis held, and one exit for each chord hypothesis that they interpret.
pub struct Exits {
    pub chords: Vec<ChordExit>,
    pub keys: Vec<KeyExit>,
    /// The position in `keys` of the first exit of a hypothesis held at another level of detail
    /// than the beam's: those before it are the beam's.
    pub detail_start: usize,
    /// For each exit in `keys`, a fingerprint of how its hypothesis reads the recent music
    /// (see `Config::merged_margin`), or empty when no hearings are merged.
    pub histories: Vec<u64>,
    /// For each exit in `keys`, a fingerprint of where its hypothesis's segments begin over the recent music
    /// (see `Config::merged_spans`), or empty when merged hearings are not limited by it.
    pub spans: Vec<u64>,
    /// For each exit in `keys`, what its hypothesis has heard once its last segment closes
    /// (see `Config::hearing_parent_margin`), or empty when no parents are kept apart by it.
    pub hearings: Vec<TextureAnalysis>,
    /// For each exit in `keys`, how its hypothesis hears the sevenths of the recent music
    /// (see `Config::seventh_parent_margin`), or empty when no parents are kept apart by it.
    pub seventh_hearings: Vec<crate::engine::parents::seventh::SeventhHearing>,
    /// The exits grouped by what tests whether a sign brings a reading's key into play, found once needed.
    pub sign_classes: std::sync::OnceLock<crate::engine::parents::by_state::SignClasses>,
    /// For each exit in `keys`, what the test of a new chord's entry reads of its history, found once needed.
    pub entries: std::sync::OnceLock<Vec<crate::engine::search::listener::chord::EntryRead>>,
    /// The exits grouped by what the merge at an opening reads of them, found once needed.
    pub merge_classes: std::sync::OnceLock<crate::engine::parents::by_state::MergeClasses>,
    /// What tests of a sign that the history alone settles have found, by exit and what they read of the opening.
    pub settled_signs: crate::engine::parents::by_state::SettledSigns,
}

/// A hypothesis that a new reading opens after.
#[derive(Clone, Copy)]
pub struct Predecessor {
    /// The position of the hypothesis's exit in `Exits::keys`.
    pub exit: usize,
    /// The score of the path up to the new segment in each layer, closing and transition scores included.
    pub score: LayerScores,
    /// The level of detail at which the new segment is held.
    pub level: Level,
}

/// The exits of the chord hypotheses that the hypotheses in the beam interpret,
/// before the hypotheses' own exits are scored.
pub struct ChordExits {
    chords: Vec<ChordExit>,
    /// The position in `chords` of the exit of each hypothesis's chord hypothesis, in beam order.
    positions: Vec<usize>,
}

impl ChordExits {
    /// Returns one exit for each chord hypothesis that the hypotheses in the beam interpret,
    /// or the exit from the start of the piece when the beam is empty.
    pub fn of(
        moment: &Moment,
        beam: &[KeyHypothesisId],
        proposed: &[ProposedChord],
        rules: &RuleSet,
    ) -> ChordExits {
        if beam.is_empty() {
            let start = chord_exit_from_start(moment, proposed, rules);
            return ChordExits { chords: vec![start], positions: Vec::new() };
        }
        let mut chords = Vec::new();
        let mut seen: HashMap<ChordHypothesisId, usize> = HashMap::new();
        let mut position = |hypothesis: &KeyHypothesisId| {
            let chord_hypothesis = moment.layers.key.get(*hypothesis).reads;
            *seen.entry(chord_hypothesis).or_insert_with(|| {
                chords.push(chord_exit(moment, chord_hypothesis, proposed, rules));
                chords.len() - 1
            })
        };
        let positions = beam.iter().map(&mut position).collect();
        ChordExits { chords, positions }
    }

    /// Adds the exits of the hypotheses in the beam,
    /// or the exit from the start of the piece when the beam is empty.
    pub fn with_keys(self, moment: &Moment, beam: &[KeyHypothesisId], rules: &RuleSet) -> Exits {
        let exit = |(&hypothesis, &chord_exit): (&KeyHypothesisId, &usize)| {
            key_exit(moment, hypothesis, chord_exit, rules)
        };
        let mut keys: Vec<KeyExit> = beam.iter().zip(&self.positions).map(exit).collect();
        if beam.is_empty() {
            keys.push(key_exit_from_start());
        }
        let detail_start = keys.len();
        Exits {
            chords: self.chords,
            keys,
            detail_start,
            histories: Vec::new(),
            spans: Vec::new(),
            hearings: Vec::new(),
            seventh_hearings: Vec::new(),
            sign_classes: std::sync::OnceLock::new(),
            entries: std::sync::OnceLock::new(),
            merge_classes: std::sync::OnceLock::new(),
            settled_signs: Default::default(),
        }
    }
}

fn chord_exit_from_start(moment: &Moment, proposed: &[ProposedChord], rules: &RuleSet) -> ChordExit {
    let transitions = chord_transitions(moment, ChordHypothesisId::NONE, proposed, rules);
    let none = ChordHypothesisId::NONE;
    let rivals = Vec::new();
    ChordExit { chord_hypothesis: none, score: 0.0, close: 0.0, transitions, rivals, follows_bass: true }
}

fn key_exit_from_start() -> KeyExit {
    let departures = Vec::new();
    let none = KeyHypothesisId::NONE;
    KeyExit {
        hypothesis: none,
        chord_exit: 0,
        score: 0.0,
        segment: None,
        close: 0.0,
        departures,
        memory: None,
        held: None,
        also_held: Vec::new(),
    }
}

/// Returns a fingerprint of how a hypothesis reads the music from `window` quarter notes before the moment's
/// slice: where each of its segments that sounds in that span begins, and its chord and bass.
pub fn history_print(moment: &Moment, hypothesis: KeyHypothesisId, window: f64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let since = moment.slice().start - window;
    let mut last = hypothesis;
    while last != KeyHypothesisId::NONE {
        let segment = moment.layers.segment(last);
        let start = moment.slices[segment.heard.start as usize].start;
        segment.heard.chord.hash(&mut hasher);
        segment.heard.bass_tpc().hash(&mut hasher);
        if start <= since {
            break;
        }
        segment.heard.start.hash(&mut hasher);
        last = moment.layers.key.get(last).previous;
    }
    hasher.finish()
}

impl Exits {
    /// Returns the exits of the hypotheses in the beam,
    /// or the exit from the start of the piece when the beam is empty.
    pub fn of(
        moment: &Moment,
        beam: &[KeyHypothesisId],
        proposed: &[ProposedChord],
        rules: &RuleSet,
    ) -> Exits {
        ChordExits::of(moment, beam, proposed, rules).with_keys(moment, beam, rules)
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
    /// In the search that holds a listener state, the key a chord is named in is an answer to an open question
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

    /// Returns the rival groups of the last segment of the chord hypothesis that a hypothesis reads.
    pub(in crate::engine) fn rivals_of(&self, position: usize) -> &[Option<Rival>] {
        &self.chords[self.keys[position].chord_exit].rivals
    }

    /// Scores opening a new reading after the hypothesis of one exit, or scores it at minus infinity
    /// where the admission hooks do not let the reading open after it.
    pub fn lead_in(
        &self,
        position: usize,
        opening: &Opening,
        moment: &Moment,
        rules: &RuleSet,
    ) -> Predecessor {
        let exit = &self.keys[position];
        if !self.admits(position, &opening.reading, rules) || restates(exit.segment.as_ref(), opening) {
            let barred = LayerScores { chord: f32::NEG_INFINITY, key: f32::NEG_INFINITY };
            return Predecessor { exit: position, score: barred, level: Level::Beam };
        }
        let chord_exit = &self.chords[exit.chord_exit];
        let chord_transition = chord_exit.transitions[opening.chord_index];
        let (slice, history) = (moment.slice(), moment.history(exit.hypothesis));
        let (previous, next, memory) = (exit.segment.as_ref(), &opening.reading, exit.memory);
        let context = KeyTransitionContext { previous, next, slice, history, memory };
        let chord = chord_exit.score + chord_exit.close + chord_transition;
        let key = exit.score + exit.close + rules.key.score_transition(&context, &exit.departures);
        Predecessor { exit: position, score: LayerScores { chord, key }, level: Level::Beam }
    }
}

impl Exits {
    /// Reports whether a new reading may open after the hypothesis of one exit, as `lead_in` does without scoring
    /// it: in the search that holds a listener state, which computes no score.
    /// A reading whose chord is itself a sign of its key is admitted after any key (`entry::is_own_sign`).
    pub fn leads_in(&self, position: usize, opening: &Opening, rules: &RuleSet) -> bool {
        self.admits_listening(position, &opening.reading, rules)
            && !restates(self.keys[position].segment.as_ref(), opening)
    }

    /// Reports whether a reading may open after an exit in the search that holds a listener state: where the
    /// admission hooks let it, or where its chord is itself a sign of its key (`entry::is_own_sign`).
    pub fn admits_listening(&self, position: usize, reading: &Reading, rules: &RuleSet) -> bool {
        crate::rules::key::entry::is_own_sign(reading) || self.admits(position, reading, rules)
    }
}

/// Reports whether a new reading would restate the last segment of the hypothesis it opens after:
/// the same chord, over the same bass, in the same key and function.
/// The two segments would be labelled as one, so the hypothesis carries the reading on instead.
pub(crate) fn restates(last: Option<&KeySegment>, opening: &Opening) -> bool {
    last.is_some_and(|last| last.reading() == opening.reading && last.heard.bass_tpc() == opening.bass)
}

/// Reports whether a new reading would begin again the chord the hypothesis it opens after holds. In the search
/// that holds a listener state a chord begins only where the chord changes: the chord held, restated, restruck,
/// over a new bass or in another key, goes on, and the new bass and key are answers of the state that carries it
/// (docs/design/listener-state.md, "Where the chord changes", decision 20). Otherwise only a restatement goes on
/// (`restates`).
pub(crate) fn begins_again(last: Option<&KeySegment>, opening: &Opening, listener: bool) -> bool {
    restates(last, opening)
        || (listener && last.is_some_and(|last| last.heard.chord == opening.reading.chord))
}

/// Returns the best of the predecessors at the given positions, the last of any that tie.
/// Of equally good predecessors, one that follows its segment's bass is kept over one that
/// follows a rival bass, so that a rival leads only where some rule prefers it.
#[track_caller]
pub(in crate::engine) fn best_of(
    scored: &[Predecessor],
    positions: &mut dyn Iterator<Item = usize>,
    follows_bass: &dyn Fn(&Predecessor) -> bool,
) -> Option<usize> {
    crate::engine::unscored::touched("best predecessor by score");
    let order = |&a: &usize, &b: &usize| {
        let (a, b) = (&scored[a], &scored[b]);
        a.score.total().total_cmp(&b.score.total()).then(follows_bass(a).cmp(&follows_bass(b)))
    };
    positions.max_by(order)
}

fn chord_exit(
    moment: &Moment,
    chord_hypothesis: ChordHypothesisId,
    proposed: &[ProposedChord],
    rules: &RuleSet,
) -> ChordExit {
    let heard = moment.layers.chord.get(chord_hypothesis);
    let close = chord_close(moment.history(chord_hypothesis), &heard.unit, moment.index, rules);
    let transitions = chord_transitions(moment, chord_hypothesis, proposed, rules);
    let start = heard.unit.start as usize;
    let rival = ChordRivalContext {
        segment: &heard.unit,
        slices: &moment.slices[start..moment.index],
        previous_slice: start.checked_sub(1).map(|i| &moment.slices[i]),
    };
    let rivals = rules.chord.rival_groups(&rival);
    let follows_bass = heard.unit.bass.follows == 0;
    ChordExit { chord_hypothesis, score: heard.score, close, transitions, rivals, follows_bass }
}

/// Scores, in the chord layer, opening each proposed chord after a chord hypothesis,
/// or after nothing at the start of the piece.
fn chord_transitions(
    moment: &Moment,
    chord_hypothesis: ChordHypothesisId,
    proposed: &[ProposedChord],
    rules: &RuleSet,
) -> Vec<f32> {
    let previous = (chord_hypothesis != ChordHypothesisId::NONE)
        .then(|| &moment.layers.chord.get(chord_hypothesis).unit);
    let (slice, history) = (moment.slice(), moment.history(chord_hypothesis));
    let score = |next: &ProposedChord| {
        let context = ChordTransitionContext { previous, next: next.chord, slice, history };
        rules.chord.score_transition(&context)
    };
    proposed.iter().map(score).collect()
}

fn key_exit(moment: &Moment, hypothesis: KeyHypothesisId, chord_exit: usize, rules: &RuleSet) -> KeyExit {
    let segment = moment.layers.segment(hypothesis);
    let departure = KeyDepartureContext::new(&segment, moment.slice(), moment.history(hypothesis));
    KeyExit {
        hypothesis,
        chord_exit,
        score: moment.layers.key.get(hypothesis).score,
        segment: Some(segment),
        close: key_close(moment.history(hypothesis), &segment, moment.index, rules),
        departures: rules.key.score_departures(&departure),
        memory: departure.memory,
        held: departure.memory.map(held_key),
        also_held: Vec::new(),
    }
}

/// Returns the key held in what a hypothesis remembers, as admission hooks read it.
fn held_key(memory: KeyMemory) -> HeldKey {
    HeldKey { key: memory.held.key, diatonic_heard: memory.held.diatonic_heard }
}

/// Returns the chord close rules' score of a segment whose last slice is the one before `end`,
/// given the history that the segment ends.
pub fn chord_close(history: ChordHistory, segment: &ChordSegment, end: usize, rules: &RuleSet) -> f32 {
    let slices = history.slices;
    let (span, next_slice) = (&slices[segment.start as usize..end], slices.get(end));
    rules.chord.score_close(&ChordCloseContext { segment, slices: span, next_slice, history })
}

/// Returns the key close rules' score of a segment whose last slice is the one before `end`,
/// given the history that the segment ends.
pub fn key_close(history: KeyHistory, segment: &KeySegment, end: usize, rules: &RuleSet) -> f32 {
    let slices = history.slices;
    let (span, next_slice) = (&slices[segment.heard.start as usize..end], slices.get(end));
    rules.key.score_close(&KeyCloseContext { segment, slices: span, next_slice, history })
}
