//! `harmo probe-cadences`, and with `--lone` the cadences heard on their own.

use super::{Setup, print_json_lines, setup};
use crate::args::Args;
use harmo::rules::default_rules;

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "tune", default_rules())?;
    if args.has("lone") {
        return print_json_lines(harmo_probes::lone::probe(&pieces, &rules, &config));
    }
    print_json_lines(harmo_probes::cadences::probe(&pieces, &rules, &config))
}
