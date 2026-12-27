//! `harmo probe-main-line`.

use super::{Setup, print_json_lines, setup};
use crate::args::Args;
use harmo::rules::default_rules;

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "tune", default_rules())?;
    print_json_lines(harmo_probes::main_line::probe(&pieces, &rules, &config))
}
