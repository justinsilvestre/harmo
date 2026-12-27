//! The `probe-accounts` command: the time and memory to explain every moment of whole pieces, a line of JSON for each. The
//! pieces are explained one after another, since the memory measured is that of the process.

use super::{Setup, setup};
use crate::args::Args;
use harmo::rules::default_rules;
use harmo_probes::accounts::probe;

/// The gigabytes at which it stops explaining a piece, unless `--gigabytes` gives another number.
const MOST_GB: f64 = 12.0;

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "tune", default_rules())?;
    let limits = (args.has("refused"), args.number("gigabytes")?.unwrap_or(MOST_GB));
    let offers = config.offers.settled();
    pieces.iter().try_for_each(|piece| {
        let cost = probe((&piece.id, &piece.slices), (&rules, &offers), limits);
        println!("{}", serde_json::to_string(&cost).map_err(|e| e.to_string())?);
        Ok(())
    })
}
