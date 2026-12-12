//! What one interpretation remembers of how it heard the music: the key it holds,
//! the items it has heard whose completion it has not heard yet, and the last cadence it heard.
//!
//! The memory is formed as each segment closes and is stored where the next segment begins,
//! so the slices that continue a segment share it. Only what is final once a segment closes,
//! such as its bass, goes into it.

use super::kind::MemoryKind;
use crate::engine::model::{KeySegment, Reading};
use crate::engine::rule::Citation;
use crate::pitch::Tpc;
use crate::rules::sources::{CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::Key;

pub const KEY_HELD: MemoryKind = MemoryKind {
    id: "memory.key_held",
    summary: "The key an interpretation holds: where its area began, how long the area has lasted, \
              whether its tonic chord has sounded, the cadences heard in it (a root-position V–I, \
              kept at the metric level of the tonic's arrival, or a cadential six-four resolving to \
              V), whether a chord that the key before lacks has sounded in it, whether a chord whose notes all lie in \
              its scale has sounded in it, the strongest beat on \
              which its tonic arrived over its root straight after a root-position dominant, whether \
              the area opened the piece, the key before it and the home key heard at the opening. It lasts until another key replaces it; the home key lasts the whole piece.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 23 (the role of a cadential progression is to confirm a tonal center)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 299 (a cadential I64–V or V/V in the new key, the time spent in it and the consistent use of its accidentals, among the factors that may convince a listener of a modulation)",
        },
    ],
    params: &[],
};

pub const OPEN_ITEMS: MemoryKind = MemoryKind {
    id: "memory.open_items",
    summary: "Chords heard whose completion has not been heard yet: a root-position dominant waiting \
              for its tonic, and a cadential six-four waiting for its dominant, both in the key held; \
              and any dominant chord, in its key or applied to another degree, waiting for the chord \
              it points to, whatever key that chord is then heard in. An item closes with the next \
              chord, which either completes it or is heard instead of its completion; a dominant's \
              goal stays awaited while dominants on the same root follow it.",
    citations: &[
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 135 (the cadential six-four resolving to V); pp. 145–147 (V–I as an authentic cadence)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "pp. 256–260 (a secondary dominant is followed by the chord it tonicizes, though it may also resolve otherwise)",
        },
    ],
    params: &[],
};

pub const CADENCES_HEARD: MemoryKind = MemoryKind {
    id: "memory.cadences_heard",
    summary: "The last cadence an interpretation heard, whatever key it holds now: a root-position \
              V–I, kept with the metric level at which the tonic arrived, or a cadential six-four \
              resolving to V; the key it was heard in, and where its last chord arrived. It lasts \
              until another cadence is heard.",
    citations: &[
        Citation {
            source: CAPLIN_2024,
            locator: "p. 23 (the role of a cadential progression is to confirm a tonal center)",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 135 (the cadential six-four resolving to V); pp. 145–147 (V–I as an authentic cadence)",
        },
    ],
    params: &[],
};

/// The key area that an interpretation holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyHeld {
    pub key: Key,
    /// The first slice of the area.
    pub start: u32,
    /// The summed duration of the area's segments remembered, in quarter notes.
    pub heard: f64,
    /// Whether the key's tonic chord sounded in the area, in any inversion.
    pub tonic_heard: bool,
    /// The authentic cadence of the area whose tonic arrived at the strongest metric level,
    /// the first of any that tie.
    pub cadence: Option<Arrival>,
    /// The first slice of the dominant that resolved a cadential six-four in the area, if one did.
    pub six_four: Option<u32>,
    /// Whether a chord that the key before lacks, one with a note outside its scale, sounded in the area.
    pub own_chord_heard: bool,
    /// Whether a chord whose notes all lie in the key's scale sounded in the area.
    pub diatonic_heard: bool,
    /// The strongest metric level at which the tonic chord arrived straight after a root-position dominant,
    /// with the tonic lowest on the slice where it arrived, if it ever did.
    pub tonic_arrival: Option<u8>,
    /// Whether the area began with the piece.
    pub opens_piece: bool,
    /// The key of the area before, if any.
    pub before: Option<Key>,
    /// The key of the first area of the piece.
    pub home: Key,
    /// The passage the area is hearing as a tonicization of another degree, if one is under way.
    pub tonicization: Option<Tonicization>,
}

/// A passage heard as tonicizing another degree of the key held: the key it tonicizes, and when its first
/// applied chord began, in quarter notes. It lasts until a diatonic chord of the key held other than the tonicized
/// key's tonic, as the music goes on "in the key of D" after the Bm chord an F# chord tonicizes (Kostka, Payne and
/// Almén 2023, p. 256).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tonicization {
    pub target: Key,
    pub since: f64,
}

impl Tonicization {
    /// Returns the tonicization under way once a chord heard as `reading`, beginning at `start`, has sounded in
    /// the key held: a new one at an applied chord to another degree, none after a chord whose notes lie in the
    /// key held's scale on another root than the tonicized key's tonic, and otherwise the one before.
    pub fn after(before: Option<Tonicization>, reading: &Reading, start: f64) -> Option<Tonicization> {
        let (chord, function) = (reading.chord, reading.function);
        if let Some(target) = function.tonicized {
            let goes_on = before.filter(|t| t.target == target);
            return Some(goes_on.unwrap_or(Tonicization { target, since: start }));
        }
        let before = before?;
        let supports = is_diatonic(chord, function.key) && chord.root != before.target.tonic;
        (!supports).then_some(before)
    }
}

/// Where a cadential chord arrived: its first slice and that slice's metric level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrival {
    pub at: u32,
    pub level: u8,
}

/// The chords heard whose completion has not been heard, each by its first slice.
/// The dominant and the six-four belong to the key held; the goal outlasts a change of key.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OpenItems {
    /// A root-position dominant, whose tonic in root position would complete an authentic cadence.
    pub dominant: Option<u32>,
    /// A tonic six-four, whose dominant would complete a cadential six-four.
    pub six_four: Option<u32>,
    /// A dominant chord, in its key or applied to another degree, waiting for the chord it points to.
    pub goal: Option<Awaited>,
}

/// A dominant chord heard and the chord it points to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Awaited {
    /// The first slice of the dominant, or of the first of a run of dominants on the same root
    /// pointing to the same goal.
    pub at: u32,
    /// The dominant's root.
    pub root: Tpc,
    /// The key the dominant points to, whose tonic chord is its goal.
    pub key: Key,
    /// The key the dominant was heard in.
    pub heard_in: Key,
    /// Whether the dominant was heard as applied to another degree.
    pub applied: bool,
}

/// How a key area was confirmed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Confirmation {
    /// A phrase ended within the area.
    PhraseEnding,
    /// An authentic cadence, whose tonic arrived at the slice given.
    AuthenticCadence(u32),
    /// A cadential six-four, whose dominant arrived at the slice given.
    CadentialSixFour(u32),
}

/// A cadence heard: how its last chord completed it, and the key it was heard in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CadenceHeard {
    pub completion: Completion,
    pub key: Key,
}

/// What one interpretation remembers at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyMemory {
    pub held: KeyHeld,
    pub open: OpenItems,
    /// The last cadence heard, in any key.
    pub cadence: Option<CadenceHeard>,
}

impl KeyMemory {
    /// Returns what is remembered as the piece's first segment opens: its key, held from its start.
    pub fn opening(segment: &KeySegment) -> KeyMemory {
        let key = segment.function.key;
        let held = KeyHeld::begun(key, segment.heard.start, None, key);
        KeyMemory { held, open: OpenItems::default(), cadence: None }
    }

    /// Returns what is remembered once a segment heard in the key held closes,
    /// given this memory as the segment opened.
    pub fn after(&self, segment: &KeySegment, slices: &[Slice]) -> KeyMemory {
        let mut held = self.held;
        held.heard += segment.heard.duration;
        held.tonic_heard |= is_tonic(segment);
        held.own_chord_heard |= held.before.is_some_and(|before| !is_diatonic(segment.heard.chord, before));
        held.diatonic_heard |= is_diatonic(segment.heard.chord, held.key);
        let start = slices.get(segment.heard.start as usize).map_or(0.0, |slice| slice.start);
        held.tonicization = Tonicization::after(held.tonicization, &segment.reading(), start);
        if let Some(level) =
            slices.get(segment.heard.start as usize).and_then(|s| self.tonic_arrives(&segment.reading(), s))
        {
            held.tonic_arrival = held.tonic_arrival.max(Some(level));
        }
        let completion = self.open.completed_by(segment, slices);
        let heard = completion.map(|completion| CadenceHeard { completion, key: held.key });
        match completion {
            Some(Completion::AuthenticCadence(arrival)) => {
                if held.cadence.is_none_or(|strongest| arrival.level > strongest.level) {
                    held.cadence = Some(arrival);
                }
            }
            Some(Completion::CadentialSixFour(at)) => held.six_four = held.six_four.or(Some(at)),
            None => {}
        }
        let cadence = heard.or(self.cadence);
        KeyMemory { held, open: OpenItems::left_by(segment, self.open.goal), cadence }
    }

    /// Returns the metric level of the slice on which a reading opens, if the reading is the tonic chord of the
    /// key held arriving straight after a root-position dominant, with the tonic lowest on that slice.
    pub fn tonic_arrives(&self, reading: &Reading, slice: &Slice) -> Option<u8> {
        let (chord, function) = (reading.chord, reading.function);
        let is_tonic =
            function.key == self.held.key && function.tonicized.is_none() && chord.root == function.key.tonic;
        let over_tonic = slice.bass().is_some_and(|note| note.tpc == function.key.tonic);
        (self.open.dominant.is_some() && is_tonic && over_tonic).then_some(slice.metric_level)
    }

    /// Returns what is remembered as a segment in `key` opens on slice `start`, after this memory:
    /// the same memory if the key is held, or else a new area in `key`.
    pub fn entering(&self, key: Key, start: u32) -> KeyMemory {
        if key == self.held.key {
            return *self;
        }
        let held = KeyHeld::begun(key, start, Some(self.held.key), self.held.home);
        let open = OpenItems { goal: self.open.goal, ..OpenItems::default() };
        KeyMemory { held, open, cadence: self.cadence }
    }
}

impl KeyHeld {
    fn begun(key: Key, start: u32, before: Option<Key>, home: Key) -> KeyHeld {
        let (heard, tonic_heard, cadence, six_four) = (0.0, false, None, None);
        let opens_piece = before.is_none();
        let (own_chord_heard, diatonic_heard, tonic_arrival) = (false, false, None);
        KeyHeld {
            key,
            start,
            heard,
            tonic_heard,
            cadence,
            six_four,
            own_chord_heard,
            diatonic_heard,
            tonic_arrival,
            opens_piece,
            before,
            home,
            tonicization: None,
        }
    }

    /// Returns what confirmed the area by the given slice, if anything did: a phrase ending since
    /// it began, a cadential six-four, or an authentic cadence whose tonic arrived at `strong_beat`
    /// or a stronger metric level.
    pub fn confirmation(&self, slices: &[Slice], slice: &Slice, strong_beat: u8) -> Option<Confirmation> {
        let start = slices.get(self.start as usize);
        if start.is_some_and(|start| start.phrase != slice.phrase) {
            return Some(Confirmation::PhraseEnding);
        }
        if let Some(arrival) = self.cadence.filter(|arrival| arrival.level >= strong_beat) {
            return Some(Confirmation::AuthenticCadence(arrival.at));
        }
        self.six_four.map(Confirmation::CadentialSixFour)
    }
}

/// A cadence that a segment completes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Completion {
    AuthenticCadence(Arrival),
    CadentialSixFour(u32),
}

impl Completion {
    /// Reports whether the cadence confirms the key, its tonic arriving at `strong_beat`
    /// or a stronger metric level if it is authentic.
    pub fn confirms(&self, strong_beat: u8) -> bool {
        match self {
            Completion::AuthenticCadence(arrival) => arrival.level >= strong_beat,
            Completion::CadentialSixFour(_) => true,
        }
    }
}

impl OpenItems {
    /// Returns the cadence that a segment completes, if any.
    pub fn completed_by(&self, segment: &KeySegment, slices: &[Slice]) -> Option<Completion> {
        let start = segment.heard.start;
        if self.dominant.is_some() && is_tonic(segment) && is_in_root_position(segment) {
            let level = slices.get(start as usize)?.metric_level;
            return Some(Completion::AuthenticCadence(Arrival { at: start, level }));
        }
        (self.six_four.is_some() && is_dominant(segment)).then_some(Completion::CadentialSixFour(start))
    }

    /// Returns the items that a segment leaves open, given the goal awaited as it opened.
    fn left_by(segment: &KeySegment, awaited: Option<Awaited>) -> OpenItems {
        let start = segment.heard.start;
        OpenItems {
            dominant: (is_dominant(segment) && is_in_root_position(segment)).then_some(start),
            six_four: is_tonic_six_four(segment).then_some(start),
            goal: Awaited::left_by(segment, awaited),
        }
    }
}

impl Awaited {
    /// Returns the goal that a segment leaves awaited if it is a dominant chord,
    /// remembered from the first of a run of dominants on its root pointing to the same goal.
    fn left_by(segment: &KeySegment, awaited: Option<Awaited>) -> Option<Awaited> {
        if !has_dominant_function(segment) {
            return None;
        }
        let (root, key) = (segment.heard.chord.root, pointed_to(segment));
        let continued = awaited.filter(|a| a.root == root && a.key == key);
        let (at, heard_in) = (continued.map_or(segment.heard.start, |a| a.at), segment.function.key);
        Some(Awaited { at, root, key, heard_in, applied: segment.function.tonicized.is_some() })
    }

    /// Reports whether a chord is the goal: a chord on the tonic of the key pointed to,
    /// however it is heard.
    pub fn is_reached_by(&self, chord: Chord) -> bool {
        chord.root == self.key.tonic
    }
}

/// Reports whether the segment is the tonic chord of its key, in any inversion.
pub fn is_tonic(segment: &KeySegment) -> bool {
    let (chord, function) = (segment.heard.chord, segment.function);
    function.tonicized.is_none() && chord.root == function.key.tonic
}

fn is_tonic_six_four(segment: &KeySegment) -> bool {
    let key = segment.function.key;
    is_tonic(segment) && segment.heard.bass_tpc() == key.tonic + 1
}

fn is_dominant(segment: &KeySegment) -> bool {
    let (chord, function) = (segment.heard.chord, segment.function);
    function.tonicized.is_none()
        && chord.root == function.key.tonic + 1
        && matches!(chord.quality, Quality::Major | Quality::DominantSeventh)
}

/// Returns the key a segment's chord points to: the key it is applied to, or else its own key.
fn pointed_to(segment: &KeySegment) -> Key {
    segment.function.tonicized.unwrap_or(segment.function.key)
}

/// Reports whether the segment is a dominant chord of the key it points to: a major triad or
/// dominant seventh on its fifth degree, or a diminished triad, diminished seventh or half-diminished
/// seventh on its leading tone.
fn has_dominant_function(segment: &KeySegment) -> bool {
    let (chord, key) = (segment.heard.chord, pointed_to(segment));
    match chord.quality {
        Quality::Major | Quality::DominantSeventh => chord.root == key.tonic + 1,
        Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh => {
            chord.root == key.tonic + 5
        }
        _ => false,
    }
}

fn is_in_root_position(segment: &KeySegment) -> bool {
    segment.heard.bass_tpc() == segment.heard.chord.root
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::model::{Category, Function};
    use crate::pitch::tpc_from_name;

    fn c_major() -> Key {
        Key::parse("C", "major").unwrap()
    }

    fn g_major() -> Key {
        Key::parse("G", "major").unwrap()
    }

    fn in_c(root: &str, quality: Quality, tonicized: Option<Key>) -> Reading {
        let category = if tonicized.is_some() { Category::Applied } else { Category::Diatonic };
        let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
        Reading { chord, function: Function { key: c_major(), tonicized, category } }
    }

    #[test]
    fn an_applied_chord_begins_a_tonicization_that_its_tonic_keeps() {
        let begun = Tonicization::after(None, &in_c("D", Quality::DominantSeventh, Some(g_major())), 2.0);
        assert_eq!(begun, Some(Tonicization { target: g_major(), since: 2.0 }));
        assert_eq!(Tonicization::after(begun, &in_c("G", Quality::Major, None), 3.0), begun);
    }

    #[test]
    fn another_chord_of_the_key_held_ends_the_tonicization() {
        let begun = Tonicization::after(None, &in_c("D", Quality::DominantSeventh, Some(g_major())), 2.0);
        assert_eq!(Tonicization::after(begun, &in_c("C", Quality::Major, None), 3.0), None);
    }
}
