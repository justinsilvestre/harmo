//! The keys a listener holds in play, told apart from how one interpretation names its chords: the key
//! established, and another key in play as a local tonic while no cadence has confirmed it.
//!
//! A history that hears a span as a modulation to X and one that hears it as a tonicization of X within K
//! name its chords differently, but both hold "a local tonic X, heard within K" (Kostka, Payne and Almén 2023,
//! p. 298: whether such a span modulates or tonicizes is left to the listener). So the keys in play are
//! derived from the chords each history hears, the same way for both:
//! - **a key comes into play** where a chord is applied to it, whose accidentals "create a leading tone to the
//!   root of the chord being tonicized" (p. 256), or where a chord outside the key established is heard in
//!   another key; a chord of the key established points nowhere else (Temperley 2007, p. 83);
//! - **a cadence in the key in play confirms it**, and the key before is dropped: a modulation's new tonic
//!   is "confirmed as such by cadential function" (Caplin 2024, p. 588);
//! - **its span ends** where a chord of the key established that the key in play lacks sounds, or a cadence
//!   in the key established (Kostka, Payne and Almén 2023, pp. 256, 304); another key coming into play
//!   replaces it.
//!
//! Before any key is established, the key a history holds is its opening reading, one of the keys whose
//! scale holds the notes so far (Temperley 2001, p. 169), until a sign of it settles it: its tonic after its
//! dominant (Kostka, Payne and Almén 2023, p. 298; Caplin 2024, p. 588).

use super::OpenItems;
use crate::engine::model::{Category, KeySegment};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, Mode};

/// The weakest metric level at which a cadence's tonic arrival confirms a key, as `rules::key::sign` takes it.
const STRONG_BEAT: u8 = 3;

/// The keys in play for a listener at a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyPlay {
    /// The key established, or the opening reading while `opening` holds.
    pub established: Key,
    /// Another key in play as a local tonic, unconfirmed.
    pub in_play: Option<Key>,
    /// Whether the key established is still an opening reading that no sign has settled.
    pub opening: bool,
}

impl KeyPlay {
    /// The keys in play before the first chord of a history whose opening reading is `key`.
    pub fn opening(key: Key) -> KeyPlay {
        KeyPlay { established: key, in_play: None, opening: true }
    }

    /// Returns the keys in play once `segment` is heard, given the items left open as it began.
    pub fn after(self, open: &OpenItems, segment: &KeySegment, slices: &[Slice]) -> KeyPlay {
        let mut play = self;
        if play.opening && settles(open, segment, play.established) {
            play.opening = false;
        }
        match cadence_in(open, segment, slices) {
            Some(key) if Some(key) == play.in_play => {
                play = KeyPlay { established: key, in_play: None, opening: false };
            }
            Some(key) if key == play.established => play.in_play = None,
            _ => {}
        }
        play.pointed_by(segment)
    }

    /// Returns the keys in play once a chord points to another key, or leaves the key in play.
    fn pointed_by(self, segment: &KeySegment) -> KeyPlay {
        let (chord, function) = (segment.heard.chord, segment.function);
        let of_established = function.tonicized.is_none() && is_diatonic(chord, self.established);
        if of_established {
            let ends = self.in_play.is_some_and(|local| !is_diatonic(chord, local));
            return KeyPlay { in_play: self.in_play.filter(|_| !ends), ..self };
        }
        let pointed = function.tonicized.unwrap_or(function.key);
        if pointed == self.established {
            return self;
        }
        KeyPlay { in_play: Some(pointed), ..self }
    }
}

/// Reports whether the segment settles the opening reading on `key`: its tonic after a dominant of it.
fn settles(open: &OpenItems, segment: &KeySegment, key: Key) -> bool {
    is_tonic_of(segment, key) && open.goal.is_some_and(|goal| goal.key == key)
}

/// Reports whether the segment is heard as the key's own tonic chord, neither applied nor borrowed.
fn is_tonic_of(segment: &KeySegment, key: Key) -> bool {
    let function = segment.function;
    let is_own = function.tonicized.is_none() && function.category == Category::Diatonic;
    is_own && segment.heard.chord.root == key.tonic
}

/// Returns the key of the authentic cadence that the segment completes, however its chords are named: a
/// root-position dominant of the key, then its tonic in root position on a strong beat.
fn cadence_in(open: &OpenItems, segment: &KeySegment, slices: &[Slice]) -> Option<Key> {
    let goal = open.goal.filter(|goal| goal.in_root_position && goal.is_reached_by(segment.heard.chord))?;
    let in_root_position = segment.heard.bass_tpc() == segment.heard.chord.root;
    let level = slices.get(segment.heard.start as usize).map_or(0, |slice| slice.metric_level);
    let own = is_tonic_of(segment, goal.key) || segment.function.key != goal.key;
    let is_tonic = own && is_tonic_triad(segment.heard.chord, goal.key);
    (is_tonic && segment.function.tonicized.is_none() && in_root_position && level >= STRONG_BEAT)
        .then_some(goal.key)
}

/// Reports whether the chord is the key's tonic triad, major or minor as its mode is.
fn is_tonic_triad(chord: Chord, key: Key) -> bool {
    let quality = match key.mode {
        Mode::Major => Quality::Major,
        Mode::Minor => Quality::Minor,
    };
    chord.root == key.tonic && chord.quality == quality
}
