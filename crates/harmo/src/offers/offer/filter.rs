//! The rule that leaves out of the readings offered a seventh chord not yet in play: one whose segment has not heard
//! its seventh, or, for one other than the dominant and diminished sevenths, its root. Only what is offered changes: the
//! search and the main line stay the same.

use crate::engine::model::{ChordSegment, KeyHypothesisId};
use crate::heard::Heard;
use crate::pitch::Tpc;
use crate::theory::chord::Quality;
use crate::theory::label::Label;

/// Whether alternatives are left out of the readings offered after the first.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum OfferFilter {
    Off,
    /// An alternative whose chord is the first reading's triad with a seventh added, in any key and tonicization,
    /// while its segment has not heard that seventh, as V7/IV in E-flat beside I in E-flat before the D-flat sounds.
    /// A chord is heard as an applied dominant seventh only once its seventh sounds
    /// (Kostka, Payne and Almén 2023, p. 219: a seventh chord is named where the seventh sounds).
    /// A reading left out keeps its place in the list, so that the reading after it does not take its place:
    /// the list offers fewer readings rather than others.
    UnheardSeventhOnFirstChordInPlace,
    /// As `UnheardSeventhOnFirstChordInPlace`, and also any alternative seventh chord, other than a dominant or
    /// diminished seventh, while its segment has not heard its root or its seventh, as ii65 beside IV before the
    /// supertonic sounds. Neither the root nor the seventh of a seventh chord can be omitted
    /// (Kostka, Payne and Almén 2023, p. 224; p. 237: an incomplete seventh chord keeps at least its root and
    /// seventh). The dominant seventh is left to the first form, since a dominant seventh without its root is the
    /// leading-tone chord, which experts also name as the dominant (Burstein and Straus 2016, ch. 13), and so is the
    /// diminished seventh, whose four notes lie a minor third apart, so that which of them is its root is told only
    /// by its spelling.
    UnheardRootOrSeventhInPlace,
}

/// Which member of an alternative's chord, not yet heard, leaves it out of the readings offered, with the note it is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unheard {
    Root(Tpc),
    Seventh(Tpc),
}

/// An alternative that may be offered after the readings already chosen at slice `at`.
pub struct Candidate<'a> {
    pub hypothesis: KeyHypothesisId,
    pub label: &'a Label,
    pub at: usize,
}

/// Returns the member that a reading lacks without which its chord is not yet in play, if any, whatever else is offered:
/// a seventh chord whose segment has not heard its seventh, or one other than the dominant and diminished sevenths
/// whose segment has not heard its root, since "neither root nor 7th can be omitted" (Kostka, Payne and Almén 2023,
/// p. 224). The search tests every reading so, the first as well, under either form of
/// the filter.
pub fn lacks_identifying_member(
    heard: &Heard,
    filter: OfferFilter,
    candidate: &Candidate,
) -> Option<Unheard> {
    if filter == OfferFilter::Off || candidate.label.quality.triad().is_none() {
        return None;
    }
    let unheard =
        heard.segment_at(candidate.hypothesis, candidate.at).map_or(0, |s| unheard_members(&s.heard));
    lacks(candidate.label, unheard)
}

/// Returns the member that a reading lacks without which its chord is not yet in play, as
/// `lacks_identifying_member` does, given the members of its chord heard (one bit each from the root).
pub fn lacks_identifying_member_heard(
    filter: OfferFilter,
    label: &Label,
    members_heard: u8,
) -> Option<Unheard> {
    if filter == OfferFilter::Off || label.quality.triad().is_none() {
        return None;
    }
    let members = label.chord().members().count() as u32;
    lacks(label, !members_heard & ((1u16 << members) - 1) as u8)
}

fn lacks(label: &Label, unheard: u8) -> Option<Unheard> {
    let chord = label.chord();
    if unheard & SEVENTH != 0 {
        return chord.members().nth(3).map(Unheard::Seventh);
    }
    (needs_root_and_seventh(label.quality) && unheard & ROOT != 0).then_some(Unheard::Root(chord.root))
}

const ROOT: u8 = 0b0001;
const SEVENTH: u8 = 0b1000;

/// Reports whether a chord of this quality is offered only once its root and its seventh have sounded:
/// every seventh chord but the dominant and diminished sevenths, and no augmented sixth.
fn needs_root_and_seventh(quality: Quality) -> bool {
    matches!(
        quality,
        Quality::MajorSeventh
            | Quality::MinorSeventh
            | Quality::HalfDiminishedSeventh
            | Quality::MinorMajorSeventh
    )
}

/// Returns the members of the segment's chord, one bit each from the root, that the segment has not heard.
fn unheard_members(segment: &ChordSegment) -> u8 {
    let members = segment.chord.members().count() as u32;
    !segment.members_heard & ((1u16 << members) - 1) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::chord::{Chord, Quality};

    #[test]
    fn a_seventh_chord_that_has_heard_only_its_triad_lacks_its_seventh() {
        let segment = ChordSegment {
            members_heard: 0b0111,
            ..crate::engine::test_layers::chord_segment(Chord::new(1, Quality::DominantSeventh))
        };
        assert_eq!(unheard_members(&segment), 0b1000);
    }

    #[test]
    fn a_dominant_seventh_need_not_have_heard_its_root_to_be_offered() {
        assert!(!needs_root_and_seventh(Quality::DominantSeventh));
    }

    #[test]
    fn a_supertonic_seventh_is_offered_only_once_its_root_and_seventh_sound() {
        assert!(needs_root_and_seventh(Quality::MinorSeventh));
    }
}
