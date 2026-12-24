//! `harmo probe-differing-chords`.

use super::{Setup, print_json_lines, setup};
use crate::args::Args;
use harmo::rules::default_rules;

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "tune", default_rules())?;
    print_json_lines(harmo_probes::differing_chords::probe(&pieces, &rules, &config))
}
