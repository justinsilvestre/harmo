//! `harmo probe-both-chords`.

use crate::args::Args;
use crate::probe::{Setup, print_json_lines, setup};
use harmo::rules::default_rules;
use harmo_probes::both::chords::{print_summary, probe};

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "agreement-tune", default_rules())?;
    let missed = probe(&pieces, &rules, &config);
    if args.has("json") {
        return print_json_lines(&missed);
    }
    print_summary(&missed);
    Ok(())
}
