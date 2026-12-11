//! The rules of the key layer: what the music heard so far says about the key, and where it changes.

pub mod absent_tonic;
pub mod cadence;
pub mod confirmation;
pub mod context;
pub mod entry;
pub mod held;
#[cfg(test)]
mod melody_scale;
pub mod modal_minor;
pub mod modulation;
pub mod nested_return;
pub mod opening_tonic;
pub mod phrase_close;
pub mod pivot;
pub mod profile;
pub mod proposal;
pub mod raised_fourth;
pub mod segment_profile;
pub mod signature;
pub mod six_four_tonicization;
pub mod tonic_rival;
pub mod unentered_area;
