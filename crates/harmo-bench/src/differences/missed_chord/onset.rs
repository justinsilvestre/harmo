//! Describes where a missed chord (see `missed_chord`) begins: the metric level of its onset,
//! whether the bass moves there, how the notes sounding there fit the analyst's new chord,
//! and what the reading ranked first at the end holds instead.

use crate::differences::piece::context::PieceContext;
use harmo::pitch::pitch_class;
use harmo::score::slicing::Slice;
use harmo::theory::chord::Chord;
use harmo::theory::label::Label;
use serde::Serialize;

/// How the notes above the bass at a chord's onset fit the analyst's chord.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UpperFit {
    /// Every note above the bass is a member of the chord.
    Members,
    /// Some note outside the chord is held over from before the onset, as a suspension is.
    HeldOutside,
    /// Some note outside the chord is attacked at the onset, as an appoggiatura is, and none is held.
    AttackedOutside,
}

/// What sounds and what the reading ranked first at the end holds where a missed chord begins.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OnsetFeatures {
    pub metric_level: u8,
    /// The lowest note is attacked at the onset on another pitch class than the last bass before it.
    pub is_bass_moving: bool,
    /// The lowest note at the onset is a member of the analyst's chord.
    pub is_bass_in_analyst_chord: bool,
    /// The lowest note at the onset is a member of the first-ranked reading's chord.
    pub is_bass_in_top_chord: bool,
    /// The first-ranked reading's root at the onset is the analyst's root before it,
    /// so the engine holds the previous harmony through the change.
    pub is_top_previous_root: bool,
    pub upper: UpperFit,
}

/// Counts of missed chords by their onset features.
#[derive(Clone, Debug, Default, Serialize)]
pub struct OnsetTally {
    pub chords: u64,
    pub bass_moving: u64,
    pub bass_in_analyst_chord: u64,
    pub bass_in_top_chord: u64,
    /// The bass moves to a member of the analyst's chord that the first-ranked reading's chord lacks.
    pub new_bass_against_top: u64,
    pub top_previous_root: u64,
    /// Chords by `UpperFit`: members, held outside, attacked outside.
    pub upper: [u64; 3],
}

/// Reads the onset features of a missed chord whose analyst label begins at frame `onset`.
pub fn onset_features(context: &PieceContext, onset: usize) -> Option<OnsetFeatures> {
    let main = context.main_frames();
    let (label, top) = (main[onset]?, context.top[onset]?);
    let previous_root = main[..onset].iter().rev().find_map(|l| l.map(|l| l.root));
    let slices = &context.piece.slices;
    let at = context.frame_slices[onset];
    let slice = &slices[at];
    let bass = slice.bass()?;
    let is_member = |chord: Chord| chord.member_index_enharmonic(bass.tpc).is_some();
    Some(OnsetFeatures {
        metric_level: slice.metric_level,
        is_bass_moving: bass.attacked && last_bass_class(&slices[..at]) != Some(pitch_class(bass.tpc)),
        is_bass_in_analyst_chord: is_member(chord_of(&label)),
        is_bass_in_top_chord: is_member(chord_of(&top)),
        is_top_previous_root: previous_root == Some(top.root),
        upper: upper_fit(slice, chord_of(&label)),
    })
}

fn chord_of(label: &Label) -> Chord {
    Chord::new(label.root, label.quality)
}

/// Returns the pitch class of the lowest note of the last slice that sounds any.
pub fn last_bass_class(before: &[Slice]) -> Option<u8> {
    before.iter().rev().find_map(|s| s.bass()).map(|n| pitch_class(n.tpc))
}

fn upper_fit(slice: &Slice, chord: Chord) -> UpperFit {
    let outside: Vec<_> =
        slice.notes.iter().skip(1).filter(|n| chord.member_index_enharmonic(n.tpc).is_none()).collect();
    if outside.iter().any(|n| !n.attacked) {
        UpperFit::HeldOutside
    } else if outside.is_empty() {
        UpperFit::Members
    } else {
        UpperFit::AttackedOutside
    }
}

impl OnsetTally {
    pub fn add(&mut self, features: &OnsetFeatures) {
        self.chords += 1;
        self.bass_moving += features.is_bass_moving as u64;
        self.bass_in_analyst_chord += features.is_bass_in_analyst_chord as u64;
        self.bass_in_top_chord += features.is_bass_in_top_chord as u64;
        self.new_bass_against_top += (features.is_bass_moving
            && features.is_bass_in_analyst_chord
            && !features.is_bass_in_top_chord) as u64;
        self.top_previous_root += features.is_top_previous_root as u64;
        self.upper[features.upper as usize] += 1;
    }

    pub fn merge(&mut self, other: &OnsetTally) {
        self.chords += other.chords;
        self.bass_moving += other.bass_moving;
        self.bass_in_analyst_chord += other.bass_in_analyst_chord;
        self.bass_in_top_chord += other.bass_in_top_chord;
        self.new_bass_against_top += other.new_bass_against_top;
        self.top_previous_root += other.top_previous_root;
        (0..3).for_each(|i| self.upper[i] += other.upper[i]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmo::pitch::tpc_from_name;
    use harmo::score::slicing::SliceNote;
    use harmo::theory::chord::Quality;

    /// A slice of named notes, lowest first; a name ending in `~` is held from before.
    fn slice(names: &[&str]) -> Slice {
        let note = |name: &&str| SliceNote {
            tpc: tpc_from_name(name.trim_end_matches('~')).unwrap(),
            midi: 60,
            attacked: !name.ends_with('~'),
            onset_level: 4,
            part: 0,
            voice: 1,
            melody: false,
        };
        Slice {
            start: 0.0,
            duration: 1.0,
            notes: names.iter().map(note).collect(),
            measure: 0,
            metric_level: 4,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        }
    }

    fn c_major() -> Chord {
        Chord::new(tpc_from_name("C").unwrap(), Quality::Major)
    }

    #[test]
    fn a_held_note_outside_the_chord_is_a_held_outside_fit() {
        assert_eq!(upper_fit(&slice(&["C", "F~", "G"]), c_major()), UpperFit::HeldOutside);
    }

    #[test]
    fn attacked_notes_outside_the_chord_are_an_attacked_outside_fit() {
        assert_eq!(upper_fit(&slice(&["C", "D", "F#"]), c_major()), UpperFit::AttackedOutside);
    }

    #[test]
    fn a_bass_outside_the_chord_does_not_count_above_it() {
        assert_eq!(upper_fit(&slice(&["D", "E", "G"]), c_major()), UpperFit::Members);
    }
}
