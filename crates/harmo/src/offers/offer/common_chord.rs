//! Where the change of key is placed (docs/design/listener-state.md, "Pivot chords and where the change is placed",
//! decision 6). In the search that holds a listener state, a chord is named only in a key in play, so a common chord
//! heard before the sign of a new key is named in the key held; the change "is placed somewhere among the common
//! chords before the sign", and where no sign follows within the look-ahead, the common chord's reading in the new
//! key "appears only in what is offered once the moment has settled". This rule adds that reading.
//!
//! A common chord is "first interpreted in one way ... and then in another way, in light of the following context"
//! (Temperley 2001, p. 217); "pivot chords must be diatonic in both keys" (Burstein and Straus 2016, p. 371); and
//! where the change is placed is "open to differing interpretations" (Kostka, Payne and Almén 2023, p. 304).

use super::related_keys::PIVOT_WINDOW;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::theory::chord::Chord;
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::Key;
use crate::theory::label::Label;

/// Returns the first reading's chord named in the key that its interpretation turns to after the moment, by the
/// music heard so far: where the first chord after the moment heard in another key, as the key of the passage or
/// as the key an applied chord tonicizes, begins within `PIVOT_WINDOW` of the moment, and the moment's chord and
/// every chord between are diatonic in both keys.
pub fn common_chord_reading(heard: &Heard, (holder, first): &(KeyHypothesisId, Label)) -> Option<Label> {
    if first.tonicized.is_some() {
        return None;
    }
    let chord = Chord::new(first.root, first.quality);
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

/// Returns the label naming the same chord, over the same bass, as a diatonic chord of `key`.
fn named_in(label: &Label, key: Key) -> Label {
    Label { key, tonicized: None, degree: key.degree_of(label.root), secondary: None, ..*label }
}
