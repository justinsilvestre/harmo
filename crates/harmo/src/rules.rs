//! The rule catalog. Each file holds the rules of one topic, and its name is prefixed by the topic.

pub mod chord;
pub mod function;
pub mod key;
pub mod sources;

use crate::engine::rule::Rule;

/// The fixed look-aheads of the rules and conditions, in quarter notes, which the search records at every slice.
/// A rule whose look-ahead varies records instead the last slice it listened to, with `Listened::extend`
/// (`Layers::listened`).
pub const LOOK_AHEADS: [f64; 3] =
    [chord::ornament_figure::LOOK_AHEAD, key::sign::LOOK_AHEAD, key::group_boundary::LOOK_AHEAD];

/// Returns every rule in the catalog.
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
