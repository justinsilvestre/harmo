//! What the listener remembers of the music heard so far.
//!
//! Some of it depends only on the notes, and every interpretation remembers it alike:
//! the pitch memory (`pitch.rs`) and the bass held (`bass.rs`), kept once per slice.
//! The rest depends on how the music was heard, so each interpretation keeps its own:
//! the key it holds and the items it has heard but whose completion it has not (`key.rs`).
//! Rules read what they need from the memory instead of computing it from the earlier music.

pub mod bass;
pub mod key;
pub mod kind;
pub mod pace;
pub mod pitch;

pub use kind::{KINDS, MemoryKind, MemoryParams};
