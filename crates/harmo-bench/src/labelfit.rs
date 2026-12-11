//! Checks ground-truth labels against the notes, independently of the engine.
//!
//! For each label, the fit is the share of the notes' sounding time, summed over voices,
//! that belongs to the label's chord tones.
//! Runs of labels that fit markedly better when moved by a bar or a beat,
//! or when read in another key, point to misnumbered measures or a wrong key in the analysis.
//! Runs of labels whose chords all belong to the parallel mode point to a change of mode left out.
//! Runs of labels whose figured bass never sounds lowest point to a wrong inversion.

pub mod bass_line;
pub mod candidates;
pub mod inversion;
pub mod mode;
pub mod piece;
pub mod rekey;
pub mod report;
pub mod sounding;
