//! What a listener holds at a moment (docs/design/listener-state.md, "What a listener state holds"): two
//! hypotheses that leave the same state are one, whatever their pasts.
//!
//! The state holds what the design's conditions test: the chord with the members heard, the members that may be
//! its bass and the one held as its bass (`search::listener::bass`), the answer the hypothesis gives to the open
//! question of the bass, with a bass held under it, the notes outside
//! the chord whose kind is not yet shown, and a change of chord in play;
//! how the chord functions, the answer the hypothesis gives to the open question of the key the chord is named in,
//! which two histories may differ in and still be one state (`without_answers`, `search::listener::answers`), as
//! they may in which chord holding the notes of a line is the harmony it implies;
//! the keys in play (`memory::key::play`), which name the key a return goes back to while another is in play;
//! the dominant heard before the chord while the chord may be its goal (an expectation the design names: "a
//! dominant whose goal has not yet been heard"); and the expectations the chord leaves open. The keys in play at
//! each slice follow from those at the slice before and the notes, so how they came to be in play is no part of it.
//! It leaves out where the chord began, how long an area has lasted and the chord before.

use crate::engine::chord::listening::ChordListening;
use crate::engine::fast_hash::FastHashMap;
use crate::engine::layers::Layers;
use crate::engine::model::{ChordSegment, Function, HeldBass, KeyHypothesisId, KeySegment};
use crate::engine::search::listener::chord_kind::{ChordKind, kind_of};
use crate::engine::search::listener::fires;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::memory::key::KeyMemory;
use crate::memory::key::play::change::Change;
use crate::memory::key::play::{Heeded, KeyPlay, KeysNow, Locals};
use crate::pitch::Tpc;
use crate::rules::key::in_play::{Lead, lead_of};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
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
    /// The pitch classes sounding, where the notes state no chord and the chord is one they imply, holding them
    /// all (`chord_kind::ChordKind::Implied`): which of those chords is held is an open question (decision 13).
    pub implied: Option<u16>,
}

/// What the chord leaves expected, as the notes show it, whatever key the chord is named in: the tonic a
/// root-position dominant leads to, the chord on the bass of a triad heard over its fifth (a six-four, whose
/// dominant is expected), and the tonic any dominant leads to. Every answer to the key a chord is named in leaves the
/// same expectations: a span heard as a tonicization of G within C or as a modulation to G leaves "the same
/// expectations for the music after it" (principle 3 of docs/design/listener-state.md), so they are read from the
/// chord, not from the key it is named in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Expectations {
    pub tonic: bool,
    pub dominant: bool,
    pub goal: Option<Tpc>,
}

/// Returns the state of a listener who hears `segment` now, with the keys in play at the slice before, and those
/// keys.
pub fn state_of(segment: &KeySegment, before: KeysNow, slices: &[Slice]) -> (ListenerState, KeyPlay) {
    state_with(segment, (before, before.after(segment, slices)), slices)
}

/// Returns what `state_of` returns, given the keys in play now as well.
fn state_with(
    segment: &KeySegment,
    (before, now): (KeysNow, KeysNow),
    slices: &[Slice],
) -> (ListenerState, KeyPlay) {
    let heard = segment.heard;
    let lead = lead_of(heard.chord, heard.bass_tpc(), heard.members_heard);
    let expectations = Expectations {
        tonic: lead.is_some_and(|lead| lead.cadential),
        dominant: is_six_four(heard.chord, heard.bass_tpc()),
        goal: lead.map(|lead| lead.goal),
    };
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
        implied: implied_notes(&heard, slices),
    };
    (state, before.play)
}

/// Returns the pitch classes sounding at the last slice the segment has reached, where its chord is held there as
/// one the notes imply.
fn implied_notes(segment: &ChordSegment, slices: &[Slice]) -> Option<u16> {
    let at = slice_reached(segment, slices);
    let notes = slices.get(at)?.notes.iter();
    let classes = notes.fold(0u16, |set, note| set | 1 << note.midi.rem_euclid(12));
    (kind_of(segment, slices, at) == ChordKind::Implied).then_some(classes)
}

/// Returns the slice the segment has reached: the last slice that begins within it.
fn slice_reached(segment: &ChordSegment, slices: &[Slice]) -> usize {
    let start = segment.start as usize;
    let Some(first) = slices.get(start) else { return start };
    let end = first.start + segment.duration;
    start + slices[start..].partition_point(|slice| slice.start < end - 1e-6).saturating_sub(1)
}

/// Reports whether a major or minor triad is heard over its fifth.
fn is_six_four(chord: Chord, bass: Tpc) -> bool {
    matches!(chord.quality, Quality::Major | Quality::Minor) && bass == chord.root + 1
}

impl ListenerState {
    /// Returns the state with the answers to its open questions left out, which is what keeps two histories apart
    /// (decision 1 of docs/design/listener-state.md). The key a chord is named in is one: a local tonic X heard
    /// within K, as modulated to or tonicized (decision 5), and the other keys in play that name the chord; the
    /// function is set to the key established, diatonic, in its place. The bass is another, "chord X, bass C or
    /// E" (`search::listener::bass`): the bass held, the members that may be the bass, and what the bass leaves
    /// expected (a root-position dominant's tonic, a six-four's dominant) are left out, the bass set to the root.
    /// The chord a line implies is a third, where the notes state no chord (decision 13): the chords that hold the
    /// notes sounding are its answers. The state keeps the notes sounding and the keys in play; the chord, what
    /// is held of it and what it leaves expected are left out, as is what a dominant before it awaits of it.
    /// The local tonics, held as one set (decision 18), are left out too: which local tonic, if any, is held by the
    /// set within each answer, and answers whose sets differ are one state.
    pub fn without_answers(&self) -> ListenerState {
        let expectations = Expectations { tonic: false, dominant: false, ..self.expectations };
        let play = self.play.with_locals(Locals::none());
        let state = ListenerState {
            function: Function::diatonic(self.play.established),
            play,
            bass: self.chord.root,
            basses: 0,
            expectations,
            ..*self
        };
        match self.implied {
            Some(_) => ListenerState {
                chord: Chord { root: 0, quality: Quality::Major },
                members_heard: 0,
                bass: 0,
                held_bass: None,
                listening: ChordListening::default(),
                awaited: None,
                expectations: Expectations { tonic: false, dominant: false, goal: None },
                ..state
            },
            None => state,
        }
    }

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
    /// The keys in play once a chord is heard at the slice, by all that they follow from: those before, and where the chord
    /// began, the chord, its bass and the members heard. How the chord is named has no part in them.
    after: FastHashMap<(KeysNow, u32, Chord, Tpc, u8), KeysNow>,
}

impl<'a> Memories<'a> {
    pub fn new(layers: &'a Layers, slices: &'a [Slice]) -> Memories<'a> {
        Memories { layers, slices, closed: HashMap::new(), after: FastHashMap::default() }
    }

    /// Returns the state of a proposed hypothesis, with the keys in play at the slice before.
    pub fn state(
        &mut self,
        pending: &Pending,
        hypothesis: &PendingKeyHypothesis,
    ) -> (ListenerState, KeyPlay) {
        let segment = pending.segment(hypothesis);
        let before = self.keys_before(hypothesis, &segment);
        let heard = &segment.heard;
        let made_of = (before, heard.start, heard.chord, heard.bass_tpc(), heard.members_heard);
        let now = match self.after.get(&made_of) {
            Some(&found) if !fires::is_on() => found,
            _ => {
                let now = before.after(&segment, self.slices);
                self.after.insert(made_of, now);
                now
            }
        };
        state_with(&segment, (before, now), self.slices)
    }

    /// Returns what the slice does to the keys of a proposed hypothesis, and why, as `state` hears it.
    pub fn heeded(&mut self, pending: &Pending, hypothesis: &PendingKeyHypothesis) -> Heeded<Vec<Change>> {
        let segment = pending.segment(hypothesis);
        self.keys_before(hypothesis, &segment).hear(&segment, self.slices).1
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
