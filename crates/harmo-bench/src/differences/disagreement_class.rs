//! Sorts the frames where two analysts disagree by what their labels differ on.

use super::chord_relation::{RootInterval, adds_seventh, root_interval};
use super::key::relation::is_tonicization_of;
use harmo::theory::label::Label;
use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize)]
pub enum DisagreementClass {
    /// A cadential six-four read as a tonic six-four by one analyst and as a dominant by the other.
    CadentialSixFour,
    TonicizationVsModulation,
    DifferentKeySameChord,
    /// The same key and chord, read as an applied chord by one analyst only.
    AppliedVsDiatonic,
    SeventhVsTriad,
    Inversion,
    RootAThirdApart,
    Other,
}

impl DisagreementClass {
    pub fn name(self) -> &'static str {
        match self {
            DisagreementClass::CadentialSixFour => "I64 vs V (cadential six-four)",
            DisagreementClass::TonicizationVsModulation => "tonicization vs modulation",
            DisagreementClass::DifferentKeySameChord => "different key, same chord",
            DisagreementClass::AppliedVsDiatonic => "applied vs diatonic",
            DisagreementClass::SeventhVsTriad => "seventh vs triad",
            DisagreementClass::Inversion => "same chord, different inversion",
            DisagreementClass::RootAThirdApart => "roots a third apart",
            DisagreementClass::Other => "other",
        }
    }
}

/// Classifies how two analysts' differing labels differ, testing the classes in declaration order.
pub fn classify_disagreement(a: &Label, b: &Label) -> DisagreementClass {
    let same_chord = a.root == b.root && a.quality == b.quality && a.inversion == b.inversion;
    if is_cadential_pair(a, b) || is_cadential_pair(b, a) {
        DisagreementClass::CadentialSixFour
    } else if is_tonicization_of(a, b) || is_tonicization_of(b, a) {
        DisagreementClass::TonicizationVsModulation
    } else if a.key != b.key && same_chord {
        DisagreementClass::DifferentKeySameChord
    } else if same_chord {
        DisagreementClass::AppliedVsDiatonic
    } else if a.root == b.root && (adds_seventh(a.quality, b.quality) || adds_seventh(b.quality, a.quality)) {
        DisagreementClass::SeventhVsTriad
    } else if a.root == b.root && a.quality == b.quality {
        DisagreementClass::Inversion
    } else if root_interval(a, b) == RootInterval::Third {
        DisagreementClass::RootAThirdApart
    } else {
        DisagreementClass::Other
    }
}

/// Reports whether `six_four` is a tonic triad over its fifth
/// and `dominant` a dominant chord in the same key, the two usual readings of a cadential six-four.
fn is_cadential_pair(six_four: &Label, dominant: &Label) -> bool {
    let tonic = six_four.key.tonic;
    let is_tonic_six_four =
        six_four.root == tonic && six_four.inversion == 2 && !six_four.quality.is_seventh();
    let is_dominant = dominant.root == tonic + 1 && dominant.secondary.is_none();
    six_four.key == dominant.key && six_four.secondary.is_none() && is_tonic_six_four && is_dominant
}
