//! The layer on which each class of disagreement is judged:
//! the readings that are compared are keys, chords or whole readings,
//! as the search offers them (see `bench::offer::layer`).

use super::disagreement_class::DisagreementClass;
use crate::offer::layer::OfferLayer;
use harmo::engine::model::Reading;
use harmo::theory::label::Label;

impl OfferLayer {
    /// Reports whether a reading proposed for a new segment gives the label's reading of the layer.
    /// A proposed reading has no bass yet, so the inversion is not compared.
    pub fn is_proposal_of(self, label: &Label, reading: &Reading) -> bool {
        let function = reading.function;
        let proposed = Label::new(function.key, function.tonicized, reading.chord, reading.chord.root);
        self.is_same(label, &Label { inversion: label.inversion, ..proposed })
    }
}

impl DisagreementClass {
    /// Returns the layer on which the analysts of the class differ:
    /// the key, the chord, or only whole readings,
    /// which alone carry a tonicization and a chord's function in a key.
    pub fn layer(self) -> OfferLayer {
        match self {
            DisagreementClass::DifferentKeySameChord | DisagreementClass::TonicizationVsModulation => {
                OfferLayer::Key
            }
            DisagreementClass::Inversion
            | DisagreementClass::SeventhVsTriad
            | DisagreementClass::RootAThirdApart => OfferLayer::Chord,
            DisagreementClass::CadentialSixFour
            | DisagreementClass::AppliedVsDiatonic
            | DisagreementClass::Other => OfferLayer::Joint,
        }
    }
}
