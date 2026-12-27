//! The `probe-slices-again` command: whether each slice of a piece, heard again, gives what the search kept and dropped, a
//! line of JSON for each piece.

use super::{Setup, setup};
use crate::args::Args;
use harmo::rules::default_rules;
use harmo_probes::slices_again::probe;
use rayon::prelude::*;

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "tune", default_rules())?;
    pieces.par_iter().try_for_each(|piece| {
        let checked = probe((&piece.id, &piece.slices), (&rules, &config.offers.engine));
        println!("{}", serde_json::to_string(&checked).map_err(|e| e.to_string())?);
        Ok(())
    })
}
