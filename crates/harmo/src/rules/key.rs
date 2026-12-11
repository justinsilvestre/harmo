//! The rules of the key layer: what the music heard so far says about the key, and where it changes.

pub mod area_evidence;
pub mod cadence;
pub mod context;
pub mod entry;
#[cfg(test)]
mod melody_scale;
pub mod modal_minor;
pub mod modulation;
pub mod opening_tonic;
pub mod phrase_close;
pub mod proposal;
pub mod raised_fourth;
pub mod segment_profile;
pub mod signature;
pub mod tonic_rival;
