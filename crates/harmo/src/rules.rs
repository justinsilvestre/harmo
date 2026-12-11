//! The rule catalog. Each file holds the rules of one topic, and its name is prefixed by the topic.

pub mod chord;
pub mod function;
pub mod key;
pub mod sources;

use crate::engine::rule::Rule;

/// Returns every rule in the catalog with its default weight.
pub fn default_rules() -> Vec<Rule> {
    [
        chord::proposal::RULES,
        chord::cadential::dominant::RULES,
        function::cadential_rival::RULES,
        key::tonic_rival::RULES,
        chord::fit::RULES,
        chord::implied_harmony::RULES,
        chord::rhythm::RULES,
        chord::attack::RULES,
        chord::completeness::RULES,
        chord::unheard_member::RULES,
        chord::struck_triad::RULES,
        chord::bass::RULES,
        chord::bass::note::RULES,
        chord::bass::restruck::RULES,
        chord::bass::rivals::RULES,
        chord::seventh::sonority::RULES,
        key::proposal::RULES,
        chord::seventh::delay::RULES,
        chord::seventh::rival::RULES,
        chord::added_sixth_rival::RULES,
        chord::segmentation_rival::RULES,
        key::profile::RULES,
        key::context::RULES,
        key::segment_profile::RULES,
        key::signature::RULES,
        key::modulation::RULES,
        key::held::departure::RULES,
        key::entry::RULES,
        key::unentered_area::RULES,
        key::nested_return::RULES,
        key::pivot::RULES,
        key::cadence::RULES,
        key::six_four_tonicization::RULES,
        key::held::dominant::RULES,
        key::raised_fourth::RULES,
        key::confirmation::RULES,
        key::absent_tonic::RULES,
        key::phrase_close::RULES,
        key::opening_tonic::RULES,
        function::vocabulary::RULES,
        function::progression::RULES,
        function::goal::RULES,
        chord::augmented_sixth::RULES,
        function::picardy_third::RULES,
        function::seventh_style::RULES,
        function::rare_mediant::RULES,
        chord::six_four::RULES,
        chord::cadential::bass::RULES,
    ]
    .concat()
}
