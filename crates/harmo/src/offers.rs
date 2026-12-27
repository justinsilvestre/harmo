//! What the analysis offers at each moment: the readings a listener might hold, chosen from the beam.
//!
//! The analysis document, the viewer and the benchmark all read the readings offered from here.

pub mod added;
pub mod beat;
pub mod beat_figure;
pub mod committed_key;
pub mod config;
pub mod evidence;
pub mod interpretive_spans;
pub mod key_status;
pub mod keys_since_opening;
pub mod label_relation;
pub mod layer;
pub mod main_line;
pub mod offer;
pub mod offered;
pub mod order;
pub mod preferred;
pub mod settings;
pub mod told;
