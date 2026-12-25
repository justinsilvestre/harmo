//! The name of the rule by which a reading passed a step, for counts of the readings that each lets in.

use super::Passed;
use crate::engine::decision::Reason;
use crate::engine::parents::opens::{KeyLetIn, Opens};
use crate::engine::search::listener::keys::NamedIn;
use crate::rules::key::sign::Sign;

impl Passed {
    /// The name of the rule that let the reading pass, the same wherever it decides. Where several suggest a chord, it is
    /// the first.
    pub fn rule(&self) -> &'static str {
        match self {
            Passed::Suggested { by, since } => match (by.first(), since) {
                (Some(rule), _) => rule,
                (None, Some(_)) => "chord.goes_on",
                (None, None) => "chord.named_later",
            },
            Passed::LetIn { why, .. } if why.named == NamedIn::BroughtIn => "key.brought_in",
            Passed::LetIn { why, .. } => key_rule(&why.began.opens),
            Passed::Opens(opens) => key_rule(opens),
            Passed::Survives { .. } => "survives",
            Passed::BorneOut(why) => why.rule(),
            Passed::Offered { why, .. } => why.rule(),
        }
    }
}

fn key_rule(opens: &Opens) -> &'static str {
    match opens.key {
        KeyLetIn::FirstChord => "key.first_chord",
        KeyLetIn::Held => "key.held",
        KeyLetIn::InPlay => "key.in_play",
        KeyLetIn::Sign(sign) => match sign {
            Sign::Held => "key.held",
            Sign::Opening => "key.sign.opening",
            Sign::PointOfModulation => "key.sign.point_of_modulation",
            Sign::TonicSixFour => "key.sign.tonic_six_four",
            Sign::TonicAfterDominant => "key.sign.tonic_after_dominant",
            Sign::CommonChordBeforeAccidental => "key.sign.common_chord",
            Sign::AugmentedSixth => "key.sign.augmented_sixth",
        },
        #[cfg(test)]
        KeyLetIn::SwitchedOff => "key.switched_off",
    }
}
