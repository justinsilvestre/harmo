//! `harmo probe-stretches`.

use super::{Setup, print_json_lines, setup};
use crate::args::Args;
use harmo::rules::default_rules;

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "tune", default_rules())?;
    if std::env::var("ARRIVALS").is_ok() {
        return print_json_lines(harmo_bench::stretch_probe::arrivals(&pieces));
    }
    print_json_lines(harmo_bench::stretch_probe::probe(&pieces, &rules, &config))
}
