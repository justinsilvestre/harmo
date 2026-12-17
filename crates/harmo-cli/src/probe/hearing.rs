//! `harmo probe-hearing`.

use crate::args::Args;
use crate::corpus::{expand_sets, load};
use harmo_bench::bootstrap::{Interval, RESAMPLES, SEED, bootstrap_statistic};
use harmo_probes::hearing::{CONDITIONS, MEASURES, PieceCounts, column, probe};

/// Prints, over the pieces, each measure's share under each condition and the changes between them, with 95%
/// intervals from resampling the pieces; the pieces where the hearing lowers the share of the expert's bass; and,
/// with `--per-piece`, each piece's shares; with `--sample N`, up to N places of each piece where the hearing counts against it.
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
    print_bass_falls(&counts);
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
    Ok(())
}

fn total(counts: &[PieceCounts], index: usize) -> f64 {
    counts.iter().map(|p| p.counts[index]).sum()
}

/// The shares of each condition, then the changes from the notes sounding to each variant and between them.
const COLUMNS: [&str; 6] = ["sounding", "A", "B", "A-sounding", "B-sounding", "B-A"];

fn print_table(counts: &[PieceCounts], per_span: bool) {
    let rows: Vec<Vec<f64>> = counts.iter().map(|p| p.counts.clone()).collect();
    let statistic = |sums: &[f64]| -> Vec<f64> {
        let whole = sums[usize::from(per_span)];
        (0..MEASURES.len())
            .flat_map(|m| {
                let share: Vec<f64> =
                    (0..CONDITIONS.len()).map(|c| 100.0 * sums[column(c, m, per_span)] / whole).collect();
                [share[0], share[1], share[2], share[1] - share[0], share[2] - share[0], share[2] - share[1]]
            })
            .collect()
    };
    let intervals = bootstrap_statistic(&rows, (RESAMPLES, SEED), statistic);
    println!(
        "\n{} (A: {}; B: {})",
        if per_span { "per span" } else { "per slice" },
        CONDITIONS[1],
        CONDITIONS[2]
    );
    println!("{:<22}{}", "", COLUMNS.map(|c| format!("{c:>22}")).join(""));
    for (m, name) in MEASURES.iter().enumerate() {
        let cells: Vec<String> =
            intervals[m * COLUMNS.len()..(m + 1) * COLUMNS.len()].iter().map(cell).collect();
        println!("{name:<22}{}", cells.join(""));
    }
}

fn cell(interval: &Interval) -> String {
    format!("{:>22}", format!("{:.2} [{:.2}, {:.2}]", interval.change, interval.low, interval.high))
}

/// Prints each piece's share of slices for each measure under each condition, separated by tabs.
fn print_per_piece(counts: &[PieceCounts]) {
    let heads = MEASURES.iter().flat_map(|m| ["S", "A", "B"].map(|c| format!("{m} {c}")));
    println!("\npiece\tslices\t{}", heads.collect::<Vec<_>>().join("\t"));
    for piece in counts {
        let share = |c: usize, m: usize| 100.0 * piece.counts[column(c, m, false)] / piece.counts[0].max(1.0);
        let cells = (0..MEASURES.len()).flat_map(|m| (0..CONDITIONS.len()).map(move |c| (c, m)));
        let cells: Vec<String> = cells.map(|(c, m)| format!("{:.2}", share(c, m))).collect();
        println!("{}\t{}\t{}", piece.id, piece.counts[0], cells.join("\t"));
    }
}

/// Prints the pieces where either variant makes the lowest note heard the expert's bass at fewer slices.
fn print_bass_falls(counts: &[PieceCounts]) {
    println!(
        "\npieces where the share of slices whose lowest note heard is the expert's bass falls (sounding, A, B):"
    );
    for piece in counts {
        let share = |c: usize| 100.0 * piece.counts[column(c, 2, false)] / piece.counts[0].max(1.0);
        if share(1) < share(0) || share(2) < share(0) {
            println!("  {}\t{:.2}\t{:.2}\t{:.2}", piece.id, share(0), share(1), share(2));
        }
    }
}
