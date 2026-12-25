//! Prints the counts of the doubtful readings.

use harmo_bench::doubtful::named;
use harmo_bench::doubtful::tally::{Count, Example, STEPS, Tally};
use harmo_bench::judging_point::JudgingPoint;
use std::collections::HashMap;

/// The examples printed of each fault when `--limit` is not given.
pub const DEFAULT_LIMIT: usize = 2;

pub fn print(
    tally: &Tally,
    (run, point, pieces): (&str, JudgingPoint, usize),
    (scores, limit): (&HashMap<&str, String>, usize),
) {
    println!("The readings that {run} offers, {}, in {pieces} pieces.", point.name());
    println!(
        "A moment is a frame that an expert labels. \"wrong\" is the share of the doubtful readings judged"
    );
    println!("in past rounds that every judge called wrong.");
    print_steps(tally);
    print_faults(tally);
    print_standing(tally);
    println!();
    for (fault, _) in tally.faults() {
        println!("{fault}:");
        tally.examples[fault].iter().take(limit).for_each(|example| print_example(example, scores));
    }
}

fn print_steps(tally: &Tally) {
    println!(
        "\n{:<62}{:>9}{:>7}{:>12}{:>10}{:>8}{:>7}",
        "step and rule", "doubtful", "share", "acceptable", "the only", "judged", "wrong"
    );
    print_step_row("all readings offered", tally, &tally.all);
    for (step, name) in STEPS.iter().enumerate() {
        println!("{name}");
        tally.rules_of(step).into_iter().for_each(|(rule, count)| print_step_row(rule, tally, count));
    }
    println!(
        "doubtful, acceptable: readings a moment. the only: acceptable, with none other acceptable beside."
    );
}

fn print_step_row(name: &str, tally: &Tally, count: &Count) {
    let per = |frames: usize| per_moment(tally, frames);
    println!(
        "  {name:<60}{:>9.3}{:>6.1}%{:>12.3}{:>10.3}{}",
        per(count.doubtful),
        share(count.doubtful, tally.all.doubtful),
        per(count.acceptable),
        per(count.only_acceptable),
        judged(count)
    );
}

fn print_faults(tally: &Tally) {
    println!(
        "\n{:<72}{:>9}{:>7}{:>8}{:>8}{:>7}",
        "what is wrong with a doubtful reading", "doubtful", "share", "alone", "judged", "wrong"
    );
    for (fault, count) in tally.faults() {
        print_fault_row(&format!("  {fault}"), tally, count);
        tally
            .cases_of(fault)
            .into_iter()
            .for_each(|(case, count)| print_fault_row(&format!("    {case}"), tally, count));
    }
    println!(
        "A reading whose key and chord are both doubtful is counted under both, so the shares add up to more than 100%."
    );
    println!("alone: those in which only the key, or only the chord, is doubtful.");
}

/// Prints where the doubtful readings of each fault stand among the acceptable readings of their moment, by rank.
fn print_standing(tally: &Tally) {
    println!(
        "\n{:<72}{:>8}{:>8}{:>8}{:>10}",
        "where a doubtful reading stands among the acceptable ones", "above", "level", "below", "none"
    );
    let row = |name: String, count: &Count| {
        let all: usize = count.standing.iter().sum();
        let cells: String =
            count.standing.iter().map(|&part| format!("{:>7.1}%", share(part, all))).collect();
        println!("{name:<72}{cells}{:>2}", "");
    };
    row("  all doubtful readings".to_string(), &tally.all);
    for (fault, count) in tally.faults() {
        row(format!("  {fault}"), count);
        tally.cases_of(fault).into_iter().for_each(|(case, count)| row(format!("    {case}"), count));
    }
    println!(
        "above, level, below: the doubtful readings ranked above every acceptable reading, level with the first, below it."
    );
    println!(
        "none: at moments where no acceptable reading is offered. Moments whose notes state no chord are left out."
    );
}

fn print_fault_row(name: &str, tally: &Tally, count: &Count) {
    println!(
        "{name:<72}{:>9.3}{:>6.1}%{:>8.3}{}",
        per_moment(tally, count.doubtful),
        share(count.doubtful, tally.all.doubtful),
        per_moment(tally, count.alone),
        judged(count)
    );
}

fn print_example(example: &Example, scores: &HashMap<&str, String>) {
    let told = &example.told;
    let (reading, expert) = (named(&told.reading), named(&told.expert));
    println!("  {}, m. {}: {reading}, where the expert has {expert}", example.piece, told.place);
    let judgements = told.judged.iter().flat_map(|judged| &judged.judgements);
    if let Some(judgement) = judgements.into_iter().find(|judgement| judgement.verdict == "wrong") {
        println!("    a judge: {}", judgement.reason);
    }
    if let Some(score) = scores.get(example.piece.as_str()) {
        println!("    harmo table \"{score}\" {} --reading \"{reading}\"", told.place);
    }
}

fn judged(count: &Count) -> String {
    match count.judged {
        0 => format!("{:>8}{:>7}", 0, "-"),
        judged => format!("{judged:>8}{:>6.0}%", share(count.wrong, judged)),
    }
}

fn per_moment(tally: &Tally, frames: usize) -> f64 {
    frames as f64 / tally.frames.max(1) as f64
}

fn share(part: usize, whole: usize) -> f64 {
    100.0 * part as f64 / whole.max(1) as f64
}
