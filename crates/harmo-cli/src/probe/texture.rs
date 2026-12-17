//! `harmo probe-texture`.

use crate::args::Args;
use crate::corpus::{expand_sets, load};
use harmo_bench::bootstrap::{Interval, RESAMPLES, SEED, bootstrap_statistic};
use harmo_probes::texture_analysis::{CONDITIONS, MEASURES, PieceCounts, column, probe};
use harmo_probes::turn_bass::{BassCounts, WAYS};

/// Prints, over the pieces, each measure's share for the notes sounding and its change under the analysis, with 95%
/// intervals from resampling the pieces; the number of pieces where the analysis lowers the share of the expert's
/// bass, per slice and per span; with `--per-piece`, those pieces and each piece's shares; with `--sample N`, up to N
/// places of each piece where the analysis counts against it.
pub fn run(args: &Args) -> Result<(), String> {
    let sets = expand_sets(&args.values("set"), &["tune"]);
    let pieces = load(args, &sets)?;
    let lag = args.number("offer-lag")?.unwrap_or(2.0);
    let counts = probe(&pieces, lag);
    println!(
        "{} pieces, {} slices, {} spans of the expert's chord",
        counts.len(),
        total(&counts, 0),
        total(&counts, 1)
    );
    for per_span in [false, true] {
        print_table(&counts, per_span);
    }
    print_bass_falls(&counts, args.has("per-piece"));
    let bass_counts = harmo_probes::turn_bass::probe(&pieces, lag);
    print_turn_bass(&bass_counts, args.has("per-piece"));
    if args.has("per-piece") {
        print_per_piece(&counts);
    }
    let sample = args.number("sample")?.unwrap_or(0.0) as usize;
    for piece in counts.iter().filter(|_| sample > 0) {
        let step = (piece.places.len() / sample).max(1);
        for (place, label, measure, notes) in piece.places.iter().step_by(step).take(sample) {
            println!("{}\t{place}\t{label}\t{measure}\t{notes}", piece.id);
        }
    }
    for piece in bass_counts.iter().filter(|_| sample > 0) {
        let step = (piece.losses.len() / sample).max(1);
        for (place, label, turn, lowest) in piece.losses.iter().step_by(step).take(sample) {
            println!("{}\tbass lost\t{place}\t{label}\tturn {turn}\tlowest {lowest}", piece.id);
        }
    }
    Ok(())
}

fn total(counts: &[PieceCounts], index: usize) -> f64 {
    counts.iter().map(|p| p.counts[index]).sum()
}

/// The share of the notes sounding, then the change from it under the analysis.
fn print_table(counts: &[PieceCounts], per_span: bool) {
    let rows: Vec<Vec<f64>> = counts.iter().map(|p| p.counts.clone()).collect();
    let conditions = CONDITIONS.len();
    let statistic = |sums: &[f64]| -> Vec<f64> {
        let whole = sums[usize::from(per_span)];
        (0..MEASURES.len())
            .flat_map(|m| {
                let share = move |c: usize| 100.0 * sums[column(c, m, per_span)] / whole;
                (0..conditions).map(move |c| if c == 0 { share(0) } else { share(c) - share(0) })
            })
            .collect()
    };
    let intervals = bootstrap_statistic(&rows, (RESAMPLES, SEED), statistic);
    println!(
        "
{}",
        if per_span { "per span" } else { "per slice" }
    );
    println!("{:<22}{:>22}{:>22}", "", "sounding", "texture analysis");
    for (m, name) in MEASURES.iter().enumerate() {
        let cells: Vec<String> = intervals[m * conditions..(m + 1) * conditions].iter().map(cell).collect();
        println!("{name:<22}{}", cells.join(""));
    }
}

fn cell(interval: &Interval) -> String {
    format!("{:>22}", format!("{:.2} [{:.2}, {:.2}]", interval.change, interval.low, interval.high))
}

/// The share of a piece's slices, or spans, for measure `m` under condition `c`.
fn share(piece: &PieceCounts, (c, m): (usize, usize), per_span: bool) -> f64 {
    100.0 * piece.counts[column(c, m, per_span)] / piece.counts[usize::from(per_span)].max(1.0)
}

/// Prints the number of pieces where the share of the expert's bass falls from the notes sounding, per slice and per
/// span, and with `list` the pieces where it falls per span.
fn print_bass_falls(counts: &[PieceCounts], list: bool) {
    println!(
        "\npieces where the share of the expert's bass as the lowest note found falls (per slice, per span):"
    );
    let falls = |per_span: bool| -> Vec<&PieceCounts> {
        let falls = |p: &&PieceCounts| share(p, (1, 2), per_span) < share(p, (0, 2), per_span) - 1e-9;
        counts.iter().filter(falls).collect()
    };
    println!("  {}\t{}", falls(false).len(), falls(true).len());
    for piece in falls(true).iter().filter(|_| list) {
        println!("    {}\t{:.2}\t{:.2}", piece.id, share(piece, (0, 2), true), share(piece, (1, 2), true));
    }
}

/// Prints each piece's share of slices for each measure under each condition, separated by tabs.
fn print_per_piece(counts: &[PieceCounts]) {
    let conditions = CONDITIONS.len();
    let heads = MEASURES.iter().flat_map(|m| (0..conditions).map(move |c| format!("{m} {c}")));
    println!("\npiece\tslices\t{}", heads.collect::<Vec<_>>().join("\t"));
    for piece in counts {
        let cells = (0..MEASURES.len()).flat_map(|m| (0..conditions).map(move |c| (c, m)));
        let cells: Vec<String> = cells.map(|cm| format!("{:.2}", share(piece, cm, false))).collect();
        println!("{}\t{}\t{}", piece.id, piece.counts[0], cells.join("\t"));
    }
}

/// Prints the share of slices where the expert's bass is heard under decision 25's beat, and its change with the
/// first note of a turn in its place, beside the lowest note or alone, with the pieces where that share falls.
fn print_turn_bass(counts: &[BassCounts], list: bool) {
    let rows: Vec<Vec<f64>> = counts.iter().map(|p| p.counts.to_vec()).collect();
    let statistic = |sums: &[f64]| -> Vec<f64> {
        let share = |i: usize| 100.0 * sums[i] / sums[0];
        let changes = (1..WAYS.len()).map(|way| share(2 + way) - share(2));
        [share(1), share(2)].into_iter().chain(changes).collect()
    };
    let intervals = bootstrap_statistic(&rows, (RESAMPLES, SEED), statistic);
    println!("\nthe expert's bass heard, per slice ({} slices)", total_slices(counts));
    println!("{:<22}{}", "slices in a turn", cell(&intervals[0]));
    println!("{:<22}{}", WAYS[0], cell(&intervals[1]));
    for (way, interval) in WAYS.iter().skip(1).zip(&intervals[2..]) {
        println!("{way:<22}{}", cell(interval));
    }
    for way in 1..WAYS.len() {
        let falls: Vec<&BassCounts> =
            counts.iter().filter(|p| p.counts[2 + way] < p.counts[2] - 1e-9).collect();
        println!("pieces where it falls, {}: {}", WAYS[way], falls.len());
        for piece in falls.iter().filter(|_| list) {
            let share = |i: usize| 100.0 * piece.counts[i] / piece.counts[0].max(1.0);
            println!("    {}\t{:.2}\t{:.2}", piece.id, share(2), share(2 + way));
        }
    }
}

fn total_slices(counts: &[BassCounts]) -> f64 {
    counts.iter().map(|p| p.counts[0]).sum()
}
