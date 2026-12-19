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
        chord::bass::note::RULES,
        chord::bass::restruck::RULES,
        chord::bass::rivals::RULES,
        key::proposal::RULES,
        key::entry::RULES,
        function::vocabulary::RULES,
        function::minor_scale::RULES,
    ]
    .concat()
}
