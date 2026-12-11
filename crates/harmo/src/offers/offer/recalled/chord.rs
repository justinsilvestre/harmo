//! Offers, at the end of any list offered once the moment has settled that has room, the chord heard there at the
//! time: the best reading among those offered two quarter notes after the moment, in the first reading's key, that
//! hears the same harmony at another level of detail. Three such pairs are recalled:
//! - the triad, where the first reading is its seventh chord over the same bass: a seventh that sounds for only
//!   part of a chord's span may be heard as a nonchord tone, and either reading is correct (Kostka, Payne and Almén
//!   2023, p. 219), so a listener who heard the triad before the seventh sounded can still hear it so;
//! - the chord on the bass of a six-four, where the first reading is a triad in second inversion: cadential and
//!   pedal six-fours embellish the chord on their bass (pp. 135, 139–140);
//! - the dominant and the leading-tone chord over the same bass, which spell one dominant function (p. 102).
//!
//! The search keeps, for each new chord, only the interpretations so far that hear the music since best, so a
//! hearing offered at the time is merged away once the next chord opens, even where it is an expert's. Only what is
//! offered changes: the search, the reading ranked first at the end and the reading at the time stay the same.

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::recalled::key::offered_at_the_time;
use crate::theory::chord::Quality;
use crate::theory::label::Label;
use crate::theory::label::equivalence::is_dominant_and_leading_tone_chord;

/// Returns the best reading among those offered `config.recall_lag` quarter notes after the moment that hears
/// `first`'s harmony at another level of detail, where readings are offered later than that.
pub fn recalled_chord_reading(
    heard: &Heard,
    config: &OfferConfig,
    first: &Label,
) -> Option<(KeyHypothesisId, Label)> {
    offered_at_the_time(heard, config)?.into_iter().find(|(_, label)| is_same_harmony_in_detail(label, first))
}

/// Reports whether `label`, in `first`'s key and tonicization, is one of the three pairs the module names.
fn is_same_harmony_in_detail(label: &Label, first: &Label) -> bool {
    let same_key = label.key == first.key && label.tonicized == first.tonicized;
    same_key
        && label != first
        && (is_triad_before_seventh(label, first)
            || is_chord_on_six_four_bass(label, first)
            || is_dominant_and_leading_tone_over_bass(label, first))
}

fn is_triad_before_seventh(label: &Label, first: &Label) -> bool {
    label.root == first.root && first.quality.triad() == Some(label.quality) && label.bass() == first.bass()
}

fn is_chord_on_six_four_bass(label: &Label, first: &Label) -> bool {
    let is_triad =
        |q: Quality| matches!(q, Quality::Major | Quality::Minor | Quality::Diminished | Quality::Augmented);
    is_triad(first.quality) && first.inversion == 2 && label.inversion == 0 && label.root == first.bass()
}

fn is_dominant_and_leading_tone_over_bass(label: &Label, first: &Label) -> bool {
    label.bass() == first.bass() && is_dominant_and_leading_tone_chord(label, first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::Chord;
    use crate::theory::key::Key;

    /// The chord of `quality` on `root` over `bass`, in the major key on `tonic`.
    fn chord(tonic: &str, root: &str, quality: Quality, bass: &str) -> Label {
        let key = Key::parse(tonic, "major").unwrap();
        Label::new(key, None, Chord::new(tpc_from_name(root).unwrap(), quality), tpc_from_name(bass).unwrap())
    }

    #[test]
    fn the_triad_before_its_seventh_is_recalled() {
        let first = chord("C", "G", Quality::DominantSeventh, "G");
        assert!(is_same_harmony_in_detail(&chord("C", "G", Quality::Major, "G"), &first));
    }

    #[test]
    fn the_triad_over_another_bass_is_not_recalled() {
        let first = chord("C", "G", Quality::DominantSeventh, "D");
        assert!(!is_same_harmony_in_detail(&chord("C", "G", Quality::Major, "G"), &first));
    }

    #[test]
    fn a_seventh_chord_beside_its_triad_is_not_recalled() {
        let first = chord("C", "G", Quality::Major, "G");
        assert!(!is_same_harmony_in_detail(&chord("C", "G", Quality::DominantSeventh, "G"), &first));
    }

    #[test]
    fn the_dominant_on_a_cadential_six_four_s_bass_is_recalled() {
        let first = chord("C", "C", Quality::Major, "G");
        assert!(is_same_harmony_in_detail(&chord("C", "G", Quality::DominantSeventh, "G"), &first));
    }

    #[test]
    fn the_six_four_beside_the_chord_on_its_bass_is_not_recalled() {
        let first = chord("C", "G", Quality::Major, "G");
        assert!(!is_same_harmony_in_detail(&chord("C", "C", Quality::Major, "G"), &first));
    }

    #[test]
    fn the_leading_tone_chord_over_the_dominant_s_bass_is_recalled() {
        let first = chord("C", "G", Quality::DominantSeventh, "D");
        assert!(is_same_harmony_in_detail(&chord("C", "B", Quality::Diminished, "D"), &first));
    }

    #[test]
    fn a_chord_in_another_key_is_not_recalled() {
        let first = chord("C", "G", Quality::DominantSeventh, "G");
        assert!(!is_same_harmony_in_detail(&chord("G", "G", Quality::Major, "G"), &first));
    }
}
