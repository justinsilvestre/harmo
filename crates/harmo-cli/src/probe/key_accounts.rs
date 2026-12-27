//! The `probe-key-accounts` command: whether the keys that the search kept, and the events told of them, are given again by
//! its own steps, a line of JSON for each piece.

use super::{Setup, setup};
use crate::args::Args;
use harmo::rules::default_rules;
use harmo_probes::key_accounts::probe;
use rayon::prelude::*;

/// How many slices apart the moments are whose readings' keys are told.
const MOMENTS_APART: usize = 24;

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "tune", default_rules())?;
    pieces.par_iter().try_for_each(|piece| {
        let checked = probe((&piece.id, &piece.slices), (&rules, &config.offers), MOMENTS_APART);
        println!("{}", serde_json::to_string(&checked).map_err(|e| e.to_string())?);
        Ok(())
    })
}
