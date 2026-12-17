//! `harmo probe-hearing`.

use crate::args::Args;
use crate::corpus::{expand_sets, load};
use harmo::score::texture::AloneTest;
use harmo_bench::bootstrap::{Interval, RESAMPLES, SEED, bootstrap_statistic};
use harmo_probes::hearing::{MEASURES, PieceCounts, column, probe};

/// Prints, over the pieces, each measure's share for the notes sounding and its change under the hearing read with
/// each `--moves-alone` test (the setting `texture_alt_moves_alone`; 0 when none is given), with 95% intervals from
/// resampling the pieces; the number of pieces where the hearing lowers the share of the expert's bass, per slice
/// and per span; with `--per-piece`, those pieces and each piece's shares; with `--sample N`, up to N places of each
/// piece where the hearing under the first test counts against it.
pub fn run(args: &Args) -> Result<(), String> {
    let sets = expand_sets(&args.values("set"), &["tune"]);
    let pieces = load(args, &sets)?;
    let lag = args.number("offer-lag")?.unwrap_or(2.0);
    let mut settings: Vec<u8> = args.values("moves-alone").iter().filter_map(|v| v.parse().ok()).collect();
    if settings.is_empty() {
        settings.push(0);
    }
    let tests: Vec<AloneTest> = settings.iter().map(|&bits| AloneTest::from_setting(bits)).collect();
    let counts = probe(&pieces, lag, &tests);
    println!(
        "{} pieces, {} slices, {} spans of the expert's chord",
        counts.len(),
        total(&counts, 0),
        total(&counts, 1)
    );
    for per_span in [false, true] {
        print_table(&counts, &settings, per_span);
    }
    print_bass_falls(&counts, &settings, args.has("per-piece"));
    if args.has("per-piece") {
        print_per_piece(&counts, settings.len());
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

/// The share of the notes sounding, then the change from it under each test.
fn print_table(counts: &[PieceCounts], settings: &[u8], per_span: bool) {
    let rows: Vec<Vec<f64>> = counts.iter().map(|p| p.counts.clone()).collect();
    let conditions = 1 + settings.len();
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
        "\n{} (sounding, then the change under each --moves-alone)",
        if per_span { "per span" } else { "per slice" }
    );
    let heads =
        std::iter::once("sounding".to_string()).chain(settings.iter().map(|s| format!("{s}-sounding")));
    println!("{:<22}{}", "", heads.map(|c| format!("{c:>22}")).collect::<String>());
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

/// Prints, for each test, the number of pieces where the share of the expert's bass falls from the notes sounding,
/// per slice and per span, and with `list` the pieces where it falls per span.
fn print_bass_falls(counts: &[PieceCounts], settings: &[u8], list: bool) {
    println!(
        "\npieces where the share of the expert's bass as the lowest note heard falls (per slice, per span):"
    );
    for (i, setting) in settings.iter().enumerate() {
        let falls = |per_span: bool| -> Vec<&PieceCounts> {
            let falls = |p: &&PieceCounts| share(p, (i + 1, 2), per_span) < share(p, (0, 2), per_span) - 1e-9;
            counts.iter().filter(falls).collect()
        };
        println!("  {setting}\t{}\t{}", falls(false).len(), falls(true).len());
        for piece in falls(true).iter().filter(|_| list) {
            println!(
                "    {}\t{:.2}\t{:.2}",
                piece.id,
                share(piece, (0, 2), true),
                share(piece, (i + 1, 2), true)
            );
        }
    }
}

/// Prints each piece's share of slices for each measure under each condition, separated by tabs.
fn print_per_piece(counts: &[PieceCounts], tests: usize) {
    let conditions = 1 + tests;
    let heads = MEASURES.iter().flat_map(|m| (0..conditions).map(move |c| format!("{m} {c}")));
    println!("\npiece\tslices\t{}", heads.collect::<Vec<_>>().join("\t"));
    for piece in counts {
        let cells = (0..MEASURES.len()).flat_map(|m| (0..conditions).map(move |c| (c, m)));
        let cells: Vec<String> = cells.map(|cm| format!("{:.2}", share(piece, cm, false))).collect();
        println!("{}\t{}\t{}", piece.id, piece.counts[0], cells.join("\t"));
    }
}
