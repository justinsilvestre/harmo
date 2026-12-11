//! `harmo probe-lost`: how often an acceptable reading is lost, and with `--facts` or `--causes`, the places and why.

use super::{Setup, print_json_lines, setup};
use crate::args::Args;
use harmo::rules::default_rules;
use harmo_bench::manifest::Manifest;
use harmo_probes::lost;
use std::path::Path;

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "tune", default_rules())?;
    if args.has("facts") {
        return print_json_lines(lost::facts::probe(&pieces, &rules, &config));
    }
    if args.has("causes") {
        let found = lost::causes::probe(&pieces, &rules, &config);
        let manifest = Manifest::load(Path::new(args.value("data").unwrap_or("data")))?;
        let scores = manifest
            .pieces
            .iter()
            .map(|entry| (entry.id.clone(), manifest.root.join(&entry.score).display().to_string()))
            .collect();
        let limit = args.number("limit")?.map_or(5, |limit| limit as usize);
        lost::causes::print(&found, limit, &scores);
        return Ok(());
    }
    let counts = lost::probe(&pieces, &rules, &config);
    let share = |part: u64, whole: u64| 100.0 * part as f64 / whole.max(1) as f64;
    println!("frames labelled: {}", counts.frames);
    println!(
        "an acceptable alternative lost, the first reading the same: {:.2}%",
        share(counts.lost, counts.frames)
    );
    println!("  of which held by no hypothesis two bars on: {:.1}%", share(counts.absent, counts.lost));
    println!("no acceptable reading held two bars on: {:.2}%", share(counts.none_held, counts.frames));
    println!(
        "no acceptable reading offered two quarter notes on: {:.2}%",
        share(counts.none_offered_early, counts.frames)
    );
    println!("{}", serde_json::to_string(&counts).map_err(|e| e.to_string())?);
    Ok(())
}
