//! What a listener holds at a moment (docs/design/listener-state.md, "What a listener state holds"): two
//! hypotheses that leave the same state are one, whatever their pasts.
//!
//! The state holds what the design's conditions test: the chord with the members heard, the members that may be
//! its bass and the one held as its bass (`search::listener::bass`), with a bass held under it, the notes outside
//! the chord whose kind is not yet shown, and a change of chord in play;
//! how the chord functions, so that a span heard as a modulation and as a tonicization stay two hypotheses;
//! the keys in play (`memory::key::play`), which name the key a return goes back to while another is in play;
//! the dominant heard before the chord while the chord may be its goal (an expectation the design names: "a
//! dominant whose goal has not yet been heard"); and the expectations the chord leaves open. The keys in play at
//! each slice follow from those at the slice before and the notes, so how they came to be in play is no part of it.
//! It leaves out where the chord began, how long an area has lasted and the chord before.

use crate::engine::chord::listening::ChordListening;
use crate::engine::layers::Layers;
use crate::engine::model::{Function, HeldBass, KeyHypothesisId, KeySegment};
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::memory::key::play::{KeyPlay, KeysNow};
use crate::memory::key::{KeyMemory, OpenItems};
use crate::pitch::Tpc;
use crate::rules::key::in_play::Lead;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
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
    /// What the dominant heard before the chord leads to, while the chord may be its goal. The events that bring
    /// keys into play and out are tested again at each slice of the chord, as its members and bass sound, and
    /// they read it.
    pub awaited: Option<Lead>,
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

/// Returns the state of a listener who hears `segment` now, with the keys in play at the slice before, and those
/// keys.
pub fn state_of(segment: &KeySegment, before: KeysNow, slices: &[Slice]) -> (ListenerState, KeyPlay) {
    let now = before.after(segment, slices);
    let open = OpenItems::left_by(segment, None);
    let expectations = Expectations {
        tonic: open.dominant.is_some(),
        dominant: open.six_four.is_some(),
        goal: open.goal.map(|goal| goal.key),
    };
    let heard = segment.heard;
    let state = ListenerState {
        chord: heard.chord,
        members_heard: heard.members_heard,
        bass: heard.bass_tpc(),
        basses: heard.bass.possible,
        held_bass: pedal_of(heard.held_bass, heard.chord),
        listening: heard.listening,
        function: segment.function,
        play: now.play,
        awaited: now.awaited,
        expectations,
    };
    (state, before.play)
}

impl ListenerState {
    /// The keys in play in the state, which the next slice's keys follow from.
    pub fn keys_now(&self) -> KeysNow {
        KeysNow { play: self.play, awaited: self.awaited }
    }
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

    /// Returns the state of a proposed hypothesis, with the keys in play at the slice before.
    pub fn state(
        &mut self,
        pending: &Pending,
        hypothesis: &PendingKeyHypothesis,
    ) -> (ListenerState, KeyPlay) {
        let segment = pending.segment(hypothesis);
        let before = self.keys_before(hypothesis, &segment);
        state_of(&segment, before, self.slices)
    }

    /// Returns the keys in play at the slice before the hypothesis's: those of the hypothesis it extends, or, where
    /// its segment opens, those the hypothesis before it left.
    fn keys_before(&mut self, hypothesis: &PendingKeyHypothesis, segment: &KeySegment) -> KeysNow {
        let (parent, layers, slices) = (hypothesis.parent, self.layers, self.slices);
        if parent == KeyHypothesisId::NONE {
            return KeysNow::opening(KeyMemory::opening(segment).play, segment.heard.chord);
        }
        if parent != hypothesis.previous
            && let Some(now) = layers.key_memory.keys_now(parent)
        {
            return now;
        }
        if parent != hypothesis.previous {
            let memory = layers.key_memory.get(parent);
            return KeysNow::opening(memory.play, segment.heard.chord);
        }
        let closed = self.closed.entry(parent).or_insert_with(|| layers.closed_memory(parent, slices));
        KeysNow::opening(closed.play, segment.heard.chord)
    }
}
