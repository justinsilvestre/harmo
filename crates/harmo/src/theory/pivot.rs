//! Pivot chords: the chords common to two keys, through which a modulation can pass
//! as a chord of both (Kostka, Payne and Almén 2023, pp. 302–304; Burstein and Straus 2016, pp. 371–372).

use super::chord::Chord;
use super::diatonic::is_diatonic;
use super::key::Key;

/// Reports whether the chord can serve as a pivot in a modulation between the two keys:
/// the keys have different tonics and the chord is diatonic to both.
/// A change of mode keeps the tonic, so it is not a modulation (Kostka, Payne and Almén 2023, p. 300),
/// and Burstein and Straus require a pivot chord to be "diatonic in both keys" (2016, p. 371).
/// Altered chords, which can also serve (Kostka, Payne and Almén 2023, pp. 313–314, 370), are left out.
pub fn can_pivot(chord: Chord, from: Key, to: Key) -> bool {
    from.tonic != to.tonic && is_diatonic(chord, from) && is_diatonic(chord, to)
}
