//! What makes two held states one reading in the count: they differ only in what the notes have not yet told
//! apart, or in the answers of an open question that both are kept to offer (docs/design/listener-state.md).
//!
//! Counted as one:
//! - chords with the same pitch classes heard, which leave the same chords open ("a chord on D, third not
//!   yet heard");
//! - a chord with a seventh heard for part of it, as a member or as a passing tone (KPA pp. 219, 247);
//! - the dominant and the leading-tone chord of a key, in turn or without the dominant's root (decision 11;
//!   Condit-Schultz et al. 2018, p. 67), and the cadential six-four, written I64 or V64 (KPA p. 135);
//! - the bass among the members that may be the bass (KPA p. 134; `search::listener::bass`);
//! - all keys of the opening reading, and a local tonic heard as modulated to or tonicized.
//!
//! A state that hears its chord going on through a change in play is counted with the reading of the other
//! chord, whose two levels of detail are one open question (B&S p. 331), so it adds no reading of its own.

use super::state::ListenerState;
use crate::engine::model::ChordSegment;
use crate::pitch::{Tpc, pitch_class};
use crate::theory::chord::Quality;
use crate::theory::key::Key;

/// The chord part of a reading.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum ChordReading {
    /// The pitch classes heard, leaving out a seventh.
    Heard(Vec<u8>),
    /// The dominant of a key: V, V7, vii°, vii°7 or viiø7, or the cadential six-four.
    Dominant(Key),
}

/// A reading in the count: its chord, its bass or rival basses as pitch classes, and the keys in play, none
/// for the opening reading.
pub type Reading = (ChordReading, Vec<u8>, Option<(Key, Option<Key>)>);

/// The reading a held state counts as, or `None` where it is counted with another.
pub fn reading_of(state: &ListenerState, segment: &ChordSegment) -> Option<Reading> {
    if state.listening.change.is_some() {
        return None;
    }
    let keys = (!state.play.opening).then_some((state.play.established, local_of(state)));
    Some((chord_reading(state), bass_reading(state, segment), keys))
}

/// Returns the local tonic the state's reading is paired with: the one in play, or, with the local tonics held as
/// one set, the one the chord reading points to, named in it or applied to it.
pub fn local_of(state: &ListenerState) -> Option<Key> {
    if !super::merge::is_key_set() {
        return state.play.in_play();
    }
    let pointed = state.function.tonicized.unwrap_or(state.function.key);
    state.play.locals.keys().find(|key| key.tonic == pointed.tonic)
}

fn chord_reading(state: &ListenerState) -> ChordReading {
    let key = state.function.tonicized.unwrap_or(state.function.key);
    let (root, quality) = (state.chord.root, state.chord.quality);
    let is_dominant = root == key.tonic + 1 && matches!(quality, Quality::Major | Quality::DominantSeventh);
    let is_leading = root == key.tonic + 5
        && matches!(
            quality,
            Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh
        );
    let is_cadential = root == key.tonic && state.bass == key.tonic + 1 && quality.template().len() == 3;
    if is_dominant || is_leading || is_cadential {
        return ChordReading::Dominant(key);
    }
    let mut heard: Vec<u8> = state
        .chord
        .members()
        .enumerate()
        .filter(|&(i, _)| i < 3 && state.members_heard & (1 << i) != 0)
        .map(|(_, member)| pitch_class(member))
        .collect();
    heard.sort_unstable();
    heard.dedup();
    ChordReading::Heard(heard)
}

/// Returns the bass part of a reading: the members that may be the bass, where any may, or the bass.
fn bass_reading(state: &ListenerState, segment: &ChordSegment) -> Vec<u8> {
    let is_possible = |&(index, _): &(usize, Tpc)| state.basses & (1 << index) != 0;
    let mut basses: Vec<u8> =
        segment.chord.members().enumerate().filter(is_possible).map(|(_, tpc)| pitch_class(tpc)).collect();
    if basses.is_empty() {
        return vec![pitch_class(state.bass)];
    }
    basses.sort_unstable();
    basses.dedup();
    basses
}
