//! The chords that belong to a key: one definition shared by the rules about changes of key, the pivot
//! chords, the notes that the explanations call foreign to a key, and the diatonic entries of the
//! vocabulary of readings.
//!
//! A chord belongs to a key when every note of it lies in the key's scale: the major scale or,
//! in minor, the natural minor scale with the sixth and seventh degrees either lowered or raised,
//! as in the descending and ascending melodic minor scales.
//! In minor, scale degrees 6 and 7 are variable (Kostka, Payne and Almén 2023, p. 65), and a pivot chord
//! may use any note of either melodic minor scale (Burstein and Straus 2016, p. 384).

use super::chord::{Chord, Quality};
use super::key::Key;

/// Reports whether every note of the chord belongs to the key's scale:
/// the major scale, or in minor the ascending or descending melodic minor scale,
/// so that III, minor v, IV and the subtonic VII are diatonic in minor.
pub fn is_diatonic(chord: Chord, key: Key) -> bool {
    chord.quality != Quality::Other && chord.members().all(|member| key.is_scale_tone(member))
}
