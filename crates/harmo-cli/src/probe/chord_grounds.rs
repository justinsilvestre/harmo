//! The `probe-chord-grounds` command: whether each rule for chords and offers decides the same from the notes it reports
//! alone, a line of JSON for each piece.

use super::{Setup, setup};
use crate::args::Args;
use harmo::rules::default_rules;
use harmo_probes::chord_grounds::probe;
use rayon::prelude::*;

/// How many slices apart the slices are whose reasons are checked.
const SLICES_APART: usize = 5;

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "tune", default_rules())?;
    pieces.par_iter().try_for_each(|piece| {
        let checked = probe((&piece.id, &piece.slices), (&rules, &config.offers), SLICES_APART);
        println!("{}", serde_json::to_string(&checked).map_err(|e| e.to_string())?);
        Ok(())
    })
}
