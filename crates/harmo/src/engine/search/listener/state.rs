//! What a listener holds at a moment (docs/design/listener-state.md, "What a listener state holds"): two
//! hypotheses that leave the same state are one, whatever their pasts.
//!
//! The state holds what the design's conditions test: the chord with the members heard, the members that may be
//! its bass and the one held as its bass (`search::listener::bass`), with a bass held under it, the notes outside
//! the chord whose kind is not yet shown, and a change of chord in play;
//! how the chord functions, so that a span heard as a modulation and as a tonicization stay two hypotheses;
//! the keys in play (`memory::key::play`), which name the key a return goes back to while another is in play;
//! the keys in play before the chord, which the events of the keys read at each slice of it, with the dominant
//! before it if the chord may be its goal (an expectation the design names: "a dominant whose goal has not yet been
//! heard"); and the expectations the chord leaves open.
//! It leaves out where the chord began, how long an area has lasted and the chord before.

use crate::engine::chord::listening::ChordListening;
use crate::engine::layers::Layers;
use crate::engine::model::{Function, HeldBass, KeyHypothesisId, KeySegment};
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::memory::key::play::KeyPlay;
use crate::memory::key::{KeyMemory, OpenItems};
use crate::pitch::Tpc;
use crate::rules::key::in_play::Lead;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::Key;
use std::collections::HashMap;

/// A listener's state at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ListenerState {
    pub chord: Chord,
    /// Bit i is set once chord member i has sounded.
    pub members_heard: u8,
    /// The bass held, one answer among the members that may be the bass.
    pub bass: Tpc,
    /// Bit i is set once chord member i may be the bass (`Bass::possible`).
    pub basses: u8,
    /// The bass held under the chord, by pitch class, while the chord leaves it out (`pedal_of`).
    pub held_bass: Option<HeldBass>,
    /// The notes outside the chord whose kind is not yet shown, and a change of chord in play.
    pub listening: ChordListening,
    pub function: Function,
    pub play: KeyPlay,
    /// The keys in play before the chord began, with the dominant heard before it if the chord may be that
    /// dominant's goal. The events that bring keys into play and out are tested again at each slice of the chord,
    /// as its members and bass sound, and they read these.
    pub before: KeyPlay,
    pub expectations: Expectations,
}

/// What the chord leaves expected: a root-position dominant's tonic, a tonic six-four's dominant, and the key
/// a dominant points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Expectations {
    pub tonic: bool,
    pub dominant: bool,
    pub goal: Option<Key>,
}

/// Returns the state of a listener who hears `segment` now and remembered `memory` as it began, with the keys
/// in play before it.
pub fn state_of(segment: &KeySegment, memory: &KeyMemory, slices: &[Slice]) -> (ListenerState, KeyPlay) {
    let play = memory.play.after(segment, slices);
    let open = OpenItems::left_by(segment, None);
    let expectations = Expectations {
        tonic: open.dominant.is_some(),
        dominant: open.six_four.is_some(),
        goal: open.goal.map(|goal| goal.key),
    };
    let heard = segment.heard;
    let before =
        KeyPlay { lead: memory.play.lead.filter(|lead| may_be_goal(lead, heard.chord)), ..memory.play };
    let state = ListenerState {
        chord: heard.chord,
        members_heard: heard.members_heard,
        bass: heard.bass_tpc(),
        basses: heard.bass.possible,
        held_bass: pedal_of(heard.held_bass, heard.chord),
        listening: heard.listening,
        function: segment.function,
        play,
        before,
        expectations,
    };
    (state, memory.play)
}

/// Returns the held bass as the conditions read it: by pitch class (a pedal "may be struck again", Kostka, Payne
/// and Almén 2023, pp. 210–211), and only while the chord leaves it out. Under a chord that has it as a member,
/// the pedal has ended "as a chord tone" (p. 210): the conditions judge only notes outside the chord by it, and a
/// note held on into the next chord begins as a chord tone of this one whatever came before
/// (`held_bass_by_pitch_class`).
fn pedal_of(held: Option<HeldBass>, chord: Chord) -> Option<HeldBass> {
    let held = held.filter(|held| chord.member_index_enharmonic(held.tpc).is_none())?;
    Some(HeldBass { midi: held.midi.rem_euclid(12), ..held })
}

/// Reports whether the chord may be the goal of the dominant before it: a major or minor triad on the tonic the
/// dominant leads to. Only such a chord completes the events that read a dominant (`rules::key::in_play`).
fn may_be_goal(lead: &Lead, chord: Chord) -> bool {
    lead.goal == chord.root && matches!(chord.quality, Quality::Major | Quality::Minor)
}

/// Forms what proposed hypotheses remembered as their last segment began, sharing the work among the
/// hypotheses that open after the same one.
pub struct Memories<'a> {
    pub layers: &'a Layers,
    pub slices: &'a [Slice],
    closed: HashMap<KeyHypothesisId, KeyMemory>,
}

impl<'a> Memories<'a> {
    pub fn new(layers: &'a Layers, slices: &'a [Slice]) -> Memories<'a> {
        Memories { layers, slices, closed: HashMap::new() }
    }

    /// Returns the state of a proposed hypothesis, with the keys in play before its last segment.
    pub fn state(
        &mut self,
        pending: &Pending,
        hypothesis: &PendingKeyHypothesis,
    ) -> (ListenerState, KeyPlay) {
        let segment = pending.segment(hypothesis);
        let memory = self.at_opening(hypothesis, &segment);
        state_of(&segment, &memory, self.slices)
    }

    /// Returns what the hypothesis remembered as its last segment began.
    fn at_opening(&mut self, hypothesis: &PendingKeyHypothesis, segment: &KeySegment) -> KeyMemory {
        let (parent, layers, slices) = (hypothesis.parent, self.layers, self.slices);
        if parent != hypothesis.previous {
            return *layers.key_memory.get(parent);
        }
        if parent == KeyHypothesisId::NONE {
            return KeyMemory::opening(segment);
        }
        let closed = self
            .closed
            .entry(parent)
            .or_insert_with(|| layers.key_memory.get(parent).after(&layers.segment(parent), slices));
        closed.entering(segment.function.key, segment.heard.start)
    }
}
