//! The voices the notes are found in, before any chord (docs/design/listener-state.md, "Texture"): the lines as
//! written, the voices a line implies by leaping back and forth, where a turn of such a figure ends,
//! and, where asked, a single chord skip over notes that hold.
//! It is read from the notes alone, the same for every history, and what it finds at a slice reads no note after
//! the slice's report point.

pub mod analysis;
pub mod chord_skip;
pub mod figure;
pub mod line_notes;

pub use analysis::{TextureAnalysis, TextureNote, Why};
