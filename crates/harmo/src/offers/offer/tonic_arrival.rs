//! Offers the first reading's chord as the tonic of its own key where the first reading heard the chord before it
//! as a dominant applied to it: the music has just tonicized the chord, and a listener may hear the same arrival as
//! a change to the chord's key. The line between tonicization and modulation is not clearly defined and is left to
//! the analyst, and a V in the new key is evidence of a modulation (Kostka, Payne and Almén 2023, pp. 298–299).

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::offer::pool::OfferPool;
use crate::theory::chord::Quality;
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;

/// Returns the best-scoring reading held, whatever its gap, of the first reading's chord as the tonic of its own
/// key, where the first reading's chord is a major or minor triad that is not already its key's tonic and the
/// segment before it, in the first reading's interpretation, is that triad's dominant or leading-tone chord applied
/// to it.
pub fn tonic_arrival_reading(
    heard: &Heard,
    pool: &OfferPool,
    offered: &[(KeyHypothesisId, Label)],
) -> Option<(KeyHypothesisId, Label)> {
    let &(holder, first) = offered.first()?;
    let key = own_key(&first)?;
    let segment = heard.segment_covering(holder, heard.now())?;
    let before = heard.segment_covering(holder, segment.slices.0.checked_sub(1)?)?;
    if before.label.tonicized.is_none() || !is_dominant_of(&before.label, first.root) {
        return None;
    }
    let earlier = heard.segment_covering(holder, before.slices.0.checked_sub(1)?)?;
    let slice = heard.slices().get(segment.slices.0)?;
    let cadence = before.label.inversion == 0
        && matches!(before.label.quality, Quality::Major | Quality::DominantSeventh)
        && first.inversion == 0
        && slice.metric_level >= 3;
    let six_four = earlier.label.root == first.root && earlier.label.inversion == 2;
    let applied_to_dominant = is_dominant_of(&earlier.label, before.label.root);
    if !(cadence || six_four || applied_to_dominant) {
        return None;
    }
    let is_arrival = |label: &Label| {
        label.key == key
            && label.tonicized.is_none()
            && label.root == first.root
            && label.quality == first.quality
            && label.inversion == first.inversion
    };
    let held = pool.hypotheses.iter().filter(|&&n| !pool.is_merged(n));
    let found =
        held.filter_map(|&n| Some((n, heard.reading_at(n, heard.now())?))).find(|(_, l)| is_arrival(l))?;
    let is_new = !offered.iter().any(|(_, seen)| *seen == found.1);
    is_new.then_some(found)
}

/// The key whose tonic the reading's triad is, where the triad is major or minor and not already the tonic of the
/// key it is read in.
fn own_key(first: &Label) -> Option<Key> {
    let mode = match first.quality {
        Quality::Major => Mode::Major,
        Quality::Minor => Mode::Minor,
        _ => return None,
    };
    let is_tonic = first.reference_key().tonic == first.root;
    (!is_tonic).then(|| Key::new(first.root, mode))
}

/// Reports whether `label` is a dominant of the triad on `root`: a major triad or dominant seventh a fifth above
/// it, or a diminished triad or seventh chord on its leading tone.
fn is_dominant_of(label: &Label, root: i32) -> bool {
    let fifth_above = root + 1;
    let leading_tone = root + 5;
    match label.quality {
        Quality::Major | Quality::DominantSeventh => label.root == fifth_above,
        Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh => {
            label.root == leading_tone
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::Chord;

    fn label(key: &str, tonicized: Option<&str>, root: &str, quality: Quality) -> Label {
        let chord = Chord::new(tpc_from_name(root).unwrap(), quality);
        let key = Key::parse(key, "major").unwrap();
        Label::new(key, tonicized.and_then(|t| Key::parse(t, "major")), chord, chord.root)
    }

    #[test]
    fn the_dominant_of_the_dominant_points_to_the_dominant() {
        let v7_of_v = label("C", Some("G"), "D", Quality::DominantSeventh);
        assert!(is_dominant_of(&v7_of_v, tpc_from_name("G").unwrap()));
    }

    #[test]
    fn the_leading_tone_seventh_points_to_the_chord_a_semitone_above() {
        let vii7 = label("C", Some("G"), "F#", Quality::DiminishedSeventh);
        assert!(is_dominant_of(&vii7, tpc_from_name("G").unwrap()));
    }

    #[test]
    fn a_minor_triad_a_fifth_above_is_no_dominant() {
        let ii = label("C", None, "D", Quality::Minor);
        assert!(!is_dominant_of(&ii, tpc_from_name("G").unwrap()));
    }

    #[test]
    fn the_dominant_triad_has_the_key_of_its_root() {
        assert_eq!(own_key(&label("C", None, "G", Quality::Major)), Key::parse("G", "major"));
    }

    #[test]
    fn the_tonic_has_no_other_key_of_its_own() {
        assert_eq!(own_key(&label("C", None, "C", Quality::Major)), None);
    }
}
