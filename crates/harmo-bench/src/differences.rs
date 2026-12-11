//! Breaks the engine's errors on a benchmark set down by kind, to show where it loses the most.
//!
//! Every frame that the reading ranked first at the end gets wrong is assigned exactly one error kind.
//! Frames where a piece's analysts disagree are set apart
//! and classified by what the analysts differ on.

pub mod alternative_kinds;
pub mod alternatives_run;
pub mod bass_change_sites;
pub mod beam;
pub mod best_offered;
pub mod chord_relation;
pub mod class_layer;
pub mod descent;
pub mod disagreement_class;
pub mod error_kind;
pub mod flow_shape;
pub mod flows;
pub mod frame_runs;
pub mod gap_trajectory;
pub mod key;
pub mod layer;
pub mod line;
pub mod missed_chord;
pub mod missing_reading;
pub mod offered_summary;
pub mod piece;
pub mod producibility;
pub mod report_text;
pub mod settled_offers;
pub mod spans;
pub mod summary;
pub mod surface_tally;
pub mod tally;
