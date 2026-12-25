//! Where the change of key is placed (docs/design/listener-state.md, "Pivot chords and where the change is placed",
//! decision 6). In the search, a chord is named only in a key in play, so a common chord
//! heard before the sign of a new key is named in the key held; the change "is placed somewhere among the common
//! chords before the sign", and where no sign follows within the look-ahead, the common chord's reading in the new
//! key "appears only in what is offered once the moment has settled". This rule adds that reading.
//!
//! A common chord is "first interpreted in one way ... and then in another way, in light of the following context"
//! (Temperley 2001, p. 217); "pivot chords must be diatonic in both keys" (Burstein and Straus 2016, p. 371); and
//! where the change is placed is "open to differing interpretations" (Kostka, Payne and Almén 2023, p. 304).

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::offer::pool::OfferPool;
use crate::pitch::Tpc;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, QUALITIES};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::Key;
use crate::theory::label::Label;

/// Why a common chord is named in another key than the one it is heard in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pivot {
    /// The music turns to the key and goes on in it until it is a key area (`offer::pool::key_to_come`).
    ToKeyArea,
    /// The chord leads into the sign of a key whose tonic follows (`offer::pool::extended_tonicization`).
    BeforeSign,
    /// The key's tonic has been heard, and nothing has told the key held from it since.
    AfterTonic,
}

/// How near the moment, in quarter notes, a single history must hear the other key for a reading of its chord in that key to be
/// offered (`common_chord_reading`). Along the futures no distance is set.
const PIVOT_WINDOW: f64 = 8.0;

/// Returns the first reading's chord named in the key that its interpretation turns to after the moment, by the
/// music heard so far: where the first chord after the moment heard in another key, as the key of the passage or
/// as the key an applied chord tonicizes, begins within `PIVOT_WINDOW` of the moment, and the moment's chord and
/// every chord between are diatonic in both keys. A seventh that sounds with the moment's chord counts as part of
/// it: over E♭–G–B♭ with D♭ sounding, the chord is the dominant seventh of A♭, which E♭ major lacks.
pub fn common_chord_reading(heard: &Heard, (holder, first): &(KeyHypothesisId, Label)) -> Option<Label> {
    if first.tonicized.is_some() {
        return None;
    }
    let chord = with_seventh_sounding(Chord::new(first.root, first.quality), &heard.slices()[heard.now()]);
    let moment = heard.slices()[heard.now()].start;
    let mut between: Vec<Chord> = Vec::new();
    for segment in heard.segments_ending_after(*holder, moment).iter().filter(|s| s.start > moment + 1e-6) {
        if segment.start >= moment + PIVOT_WINDOW {
            return None;
        }
        let label = segment.label;
        if let Some(key) = [Some(label.key), label.tonicized].into_iter().flatten().find(|k| *k != first.key)
        {
            let is_common = |chord: &Chord| is_diatonic(*chord, key) && is_diatonic(*chord, first.key);
            return (is_common(&chord) && between.iter().all(is_common)).then(|| named_in(first, key));
        }
        between.push(segment.reading.chord);
    }
    None
}

/// Returns the chord of a reading of the pool named in each key to come in which it may be heard again: a key that a future of
/// the holder's history turns to and goes on in, before the key of the reading is heard again (`offer::pool::key_to_come`), and
/// to which the moment's chord belongs as it does to its own; and in each key that it is part of an extended tonicization of
/// (`offer::pool::extended_tonicization`). Each comes with why it is named so.
pub fn common_chord_readings(
    heard: &Heard,
    pool: &OfferPool,
    (holder, first): &(KeyHypothesisId, Label),
) -> Vec<(Label, Pivot)> {
    if !pool.has_futures() {
        let reading = common_chord_reading(heard, &(*holder, *first));
        return reading.map(|label| (label, Pivot::ToKeyArea)).into_iter().collect();
    }
    let chord = with_seventh_sounding(Chord::new(first.root, first.quality), &heard.slices()[heard.now()]);
    if first.tonicized.is_some() || !is_diatonic(chord, first.key) {
        return Vec::new();
    }
    let keys = pool.keys_to_come(heard, *holder, first.key).into_iter();
    let common = keys.filter(|&(key, _)| is_diatonic(chord, key));
    common.map(|(key, why)| (named_in(first, key), why)).collect()
}

/// Returns the seventh chord on a triad whose seventh sounds in the slice, spelled as the chord spells it, or the
/// chord itself.
fn with_seventh_sounding(chord: Chord, slice: &Slice) -> Chord {
    let is_sounding = |tpc: Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let sevenths = QUALITIES.iter().filter(|quality| quality.triad() == Some(chord.quality));
    let mut chords = sevenths.map(|&quality| Chord::new(chord.root, quality));
    chords.find(|seventh| seventh.members().nth(3).is_some_and(is_sounding)).unwrap_or(chord)
}

/// Returns the label naming the same chord, over the same bass, as a diatonic chord of `key`.
pub fn named_in(label: &Label, key: Key) -> Label {
    Label { key, tonicized: None, degree: key.degree_of(label.root), secondary: None, ..*label }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::score::slicing::SliceNote;
    use crate::theory::chord::Quality;

    fn slice(names: &[&str]) -> Slice {
        let note = |name: &&str| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi: 60,
            attacked: true,
            onset_level: 0,
            part: 0,
            voice: 1,
            melody: false,
        };
        Slice {
            start: 0.0,
            duration: 1.0,
            notes: names.iter().map(note).collect(),
            measure: 0,
            metric_level: 0,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        }
    }

    #[test]
    fn a_triad_whose_seventh_sounds_is_heard_as_its_seventh_chord() {
        let triad = Chord::new(tpc_from_name("Eb").unwrap(), Quality::Major);
        let heard = with_seventh_sounding(triad, &slice(&["Eb", "G", "Bb", "Db"]));
        assert_eq!(heard.quality, Quality::DominantSeventh);
    }
}
