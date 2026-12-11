//! `harmo probe-recovery`: how often a reading held a given gap below the best later becomes the best.

use super::{Setup, setup};
use crate::args::Args;
use harmo::rules::default_rules;
use harmo_probes::recovery::{BAND, probe};

pub fn run(args: &Args) -> Result<(), String> {
    let Setup { pieces, rules, config } = setup(args, "tune", default_rules())?;
    let recovery = probe(&pieces, &rules, &config);
    println!("gap from      held   recovered  share");
    for (band, (&held, &recovered)) in recovery.held.iter().zip(&recovery.recovered).enumerate() {
        let share = 100.0 * recovered as f64 / held.max(1) as f64;
        println!("{:8.1} {held:9} {recovered:11} {share:6.2}%", band as f32 * BAND);
    }
    println!("rank  mean gap  hypotheses");
    for (rank, (sum, count)) in
        recovery.rank_gaps.iter().enumerate().filter(|(r, _)| (r + 1) % 10 == 0 || *r == 0)
    {
        println!("{:4} {:9.2} {count:11}", rank + 1, sum / (*count).max(1) as f64);
    }
    Ok(())
}
