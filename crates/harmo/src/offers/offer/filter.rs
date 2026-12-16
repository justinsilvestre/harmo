//! The rule that leaves out of the readings offered an alternative that does not fit the music heard by the time
//! it is offered: from round 33, an alternative whose chord is the first reading's triad with a seventh added, while
//! its segment has not heard that seventh; from round 40, also a seventh chord other than the dominant and diminished
//! sevenths whose segment has not heard its root or its seventh. Other forms were tried in rounds 31 to 33 and 40
//! and rejected. Only what is offered changes: the search, the reading ranked first at the end and the reading at
//! the time stay the same.

use crate::engine::model::{ChordSegment, KeyHypothesisId};
use crate::heard::Heard;
use crate::pitch::pitch_class;
use crate::theory::chord::Quality;
use crate::theory::label::Label;

/// Whether alternatives are left out of the readings offered after the first.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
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

/// Which member of an alternative's chord, not yet heard, leaves it out of the readings offered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unheard {
    Root,
    Seventh,
}

/// An alternative that may be offered after the readings already chosen at slice `at`.
pub struct Candidate<'a> {
    pub hypothesis: KeyHypothesisId,
    pub label: &'a Label,
    pub at: usize,
}

/// Where the offer filter leaves a reading out of the joint list.
pub const FILTER_CODE: &str = concat!(file!(), ":", line!());

/// Reports whether the filter leaves the candidate out, given the readings already offered, the first first.
pub fn is_left_out(
    heard: &Heard,
    filter: OfferFilter,
    candidate: &Candidate,
    offered: &[(KeyHypothesisId, Label)],
) -> bool {
    left_out_for(heard, filter, candidate, offered).is_some()
}

/// Returns the unheard member for which the filter leaves the candidate out, if it does.
pub fn left_out_for(
    heard: &Heard,
    filter: OfferFilter,
    candidate: &Candidate,
    offered: &[(KeyHypothesisId, Label)],
) -> Option<Unheard> {
    let (_, first_label) = offered.first()?;
    if filter == OfferFilter::Off {
        return None;
    }
    let unheard =
        heard.segment_at(candidate.hypothesis, candidate.at).map_or(0, |s| unheard_members(&s.heard));
    let lacks = |member: u8| unheard & member != 0;
    if lacks(SEVENTH) && adds_seventh_to_chord(first_label, candidate.label) {
        return Some(Unheard::Seventh);
    }
    if filter != OfferFilter::UnheardRootOrSeventhInPlace || !needs_root_and_seventh(candidate.label.quality)
    {
        return None;
    }
    if lacks(ROOT) {
        Some(Unheard::Root)
    } else if lacks(SEVENTH) {
        Some(Unheard::Seventh)
    } else {
        None
    }
}

/// Reports whether a reading lacks a member without which its chord is not yet in play, whatever else is offered:
/// a seventh chord whose segment has not heard its seventh, or one other than the dominant and diminished sevenths
/// whose segment has not heard its root, since "neither root nor 7th can be omitted" (Kostka, Payne and Almén 2023,
/// p. 224). The search that holds a listener state tests every reading so, the first as well, under either form of
/// the filter.
pub fn lacks_identifying_member(heard: &Heard, filter: OfferFilter, candidate: &Candidate) -> bool {
    if filter == OfferFilter::Off || candidate.label.quality.triad().is_none() {
        return false;
    }
    let unheard =
        heard.segment_at(candidate.hypothesis, candidate.at).map_or(0, |s| unheard_members(&s.heard));
    lacks(candidate.label, unheard)
}

/// Reports whether a reading lacks a member without which its chord is not yet in play, as
/// `lacks_identifying_member` does, given the members of its chord heard (one bit each from the root).
pub fn lacks_identifying_member_heard(filter: OfferFilter, label: &Label, members_heard: u8) -> bool {
    if filter == OfferFilter::Off || label.quality.triad().is_none() {
        return false;
    }
    let members = label.chord().members().count() as u32;
    lacks(label, !members_heard & ((1u16 << members) - 1) as u8)
}

fn lacks(label: &Label, unheard: u8) -> bool {
    unheard & SEVENTH != 0 || (needs_root_and_seventh(label.quality) && unheard & ROOT != 0)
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

/// Reports whether `alternative`'s chord is `first`'s triad, on the same root, with a seventh added,
/// in whatever key and tonicization.
fn adds_seventh_to_chord(first: &Label, alternative: &Label) -> bool {
    let pitch_classes =
        |label: &Label| label.chord().members().fold(0u16, |set, tpc| set | 1 << pitch_class(tpc));
    let (triad, seventh) = (pitch_classes(first), pitch_classes(alternative));
    pitch_class(first.root) == pitch_class(alternative.root)
        && !first.quality.is_seventh()
        && alternative.quality.is_seventh()
        && triad & seventh == triad
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};

    fn label(tonic: i32, root: i32, quality: Quality) -> Label {
        Label::new(Key::new(tonic, Mode::Major), None, Chord::new(root, quality), root)
    }

    #[test]
    fn a_seventh_chord_that_has_heard_only_its_triad_lacks_its_seventh() {
        let segment = ChordSegment {
            members_heard: 0b0111,
            ..crate::engine::test_layers::chord_segment(Chord::new(1, Quality::DominantSeventh))
        };
        assert_eq!(unheard_members(&segment), 0b1000);
    }

    #[test]
    fn a_dominant_seventh_in_another_key_adds_a_seventh_to_the_first_readings_triad() {
        // V7/IV in E-flat (or V7 in A-flat) beside I in E-flat: the same triad with a seventh added.
        let applied =
            Label::new(Key::new(-4, Mode::Major), None, Chord::new(-3, Quality::DominantSeventh), -3);
        assert!(adds_seventh_to_chord(&label(-3, -3, Quality::Major), &applied));
    }

    #[test]
    fn a_dominant_seventh_need_not_have_heard_its_root_to_be_offered() {
        assert!(!needs_root_and_seventh(Quality::DominantSeventh));
    }

    #[test]
    fn a_supertonic_seventh_is_offered_only_once_its_root_and_seventh_sound() {
        assert!(needs_root_and_seventh(Quality::MinorSeventh));
    }

    #[test]
    fn a_seventh_chord_on_another_triad_adds_nothing_to_the_first_readings_chord() {
        assert!(!adds_seventh_to_chord(&label(0, 1, Quality::Minor), &label(1, 1, Quality::DominantSeventh)));
    }
}
