//! The comparison with AugmentedNet, which gives one label at each moment and publishes how often it is exactly the
//! expert's. harmo's side takes the reading listed first among those offered (`harmo::offers::order`).

use super::{AUGMENTEDNET_ALL, AUGMENTEDNET_REFERENCE};
use crate::judging_point::JudgingPoint;
use crate::offered::lists::OfferedLists;
use crate::runner::{BenchPiece, PieceResult};
use harmo::theory::label::Label;
use harmo::theory::label::matching::feature_matches;

/// The set of the pieces that AugmentedNet lists once for each of their two analyses.
const TWO_ANALYSES: &str = "anet-test-tavern";
/// The parts of a label compared, as places in `feature_matches`: all of it, the key alone and the chord alone.
const LAYERS: [usize; 3] = [5, 0, 6];

/// How often the readings offered are exactly an expert's label, over the frames that expert labels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExactCounts {
    pub frames: u64,
    /// For each of `LAYERS`, the frames at which the reading listed first is exact. Where several readings share the
    /// first rank, a frame counts for the share of them that are.
    pub first: [f64; 3],
    /// For each of `LAYERS`, the frames at which some reading offered is exact.
    pub any: [u64; 3],
    /// The frames at which several readings share the first rank.
    pub shared: u64,
    /// The frames at which several readings share the first rank and one of them is the expert's whole label.
    pub shared_exact: u64,
}

impl ExactCounts {
    /// Counts the readings of a piece's lists against one expert's label at each frame. The lists hold the frames that
    /// the main expert labels.
    pub fn of(lists: &OfferedLists, labels: &[Option<Label>]) -> Result<ExactCounts, String> {
        let groups = lists.tie_groups()?.ok_or("the lists do not say which readings share a rank")?;
        let mut counts = ExactCounts::default();
        for (run, groups) in lists.decode()?.iter().zip(groups) {
            let first_rank = groups.iter().filter(|&&group| group == 0).count();
            for expert in labels.iter().skip(run.first).take(run.length).flatten() {
                let matches: Vec<[bool; 7]> =
                    run.offers.iter().map(|offer| feature_matches(&offer.label, expert)).collect();
                let exact = |layer: usize| matches[..first_rank].iter().filter(|m| m[layer]).count();
                counts.frames += 1;
                counts.shared += (first_rank > 1) as u64;
                counts.shared_exact += (first_rank > 1 && exact(LAYERS[0]) > 0) as u64;
                for (place, layer) in LAYERS.into_iter().enumerate() {
                    counts.first[place] += exact(layer) as f64 / first_rank.max(1) as f64;
                    counts.any[place] += matches.iter().any(|m| m[layer]) as u64;
                }
            }
        }
        Ok(counts)
    }

    fn merge(&mut self, other: &ExactCounts) {
        self.frames += other.frames;
        self.shared += other.shared;
        self.shared_exact += other.shared_exact;
        for place in 0..LAYERS.len() {
            self.first[place] += other.first[place];
            self.any[place] += other.any[place];
        }
    }
}

/// One row of the comparison: how often the reading listed first is exactly the expert's label for a group of
/// pieces, and AugmentedNet's published figures for the same group where it has them.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// The set the row counts, or a description of the group.
    pub name: String,
    pub counts: ExactCounts,
    pub published: Option<[f64; 6]>,
}

/// The rows of the comparison at one judging point.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    /// Each collection AugmentedNet reports, counting the first analysis of each piece.
    pub collections: Vec<Row>,
    /// Mozart's piano sonatas, for which AugmentedNet reports nothing, and all the test pieces.
    pub sonatas: Row,
    pub all_test: Row,
    /// The variations, counting both their analyses as AugmentedNet does.
    pub variations_both: Row,
    /// The six collections AugmentedNet reports, counted as it counts them.
    pub six: Row,
}

impl Comparison {
    /// Counts the comparison at `point` from the test pieces among `pieces`, or gives nothing where there are none.
    /// `results` are those of `pieces`, in the same order.
    pub fn of(
        pieces: &[BenchPiece],
        results: &[PieceResult],
        point: JudgingPoint,
    ) -> Result<Option<Comparison>, String> {
        let in_set = |piece: &BenchPiece, set: &str| piece.sets.iter().any(|s| s == set);
        if !pieces.iter().any(|piece| in_set(piece, "anet-test")) {
            return Ok(None);
        }
        let count = |is_counted: &dyn Fn(&BenchPiece, usize) -> bool| {
            let mut counts = ExactCounts::default();
            for (piece, result) in pieces.iter().zip(results) {
                for (index, (_, labels)) in piece.analyses.iter().enumerate() {
                    if is_counted(piece, index) {
                        counts.merge(&ExactCounts::of(&result.judged.at(point).lists, labels)?);
                    }
                }
            }
            Ok::<_, String>(counts)
        };
        let first_of = |set: &'static str| count(&move |piece, index| index == 0 && in_set(piece, set));
        let row = |name: &str, counts: ExactCounts, published: Option<[f64; 6]>| Row {
            name: name.to_string(),
            counts,
            published,
        };
        let mut collections = Vec::new();
        for (set, published) in AUGMENTEDNET_REFERENCE {
            collections.push(row(set, first_of(set)?, Some(*published)));
        }
        let both = |piece: &BenchPiece, index: usize| index == 0 || in_set(piece, TWO_ANALYSES);
        let tavern = AUGMENTEDNET_REFERENCE.iter().find(|(name, _)| *name == TWO_ANALYSES).map(|(_, p)| *p);
        let variations = count(&|piece, index| both(piece, index) && in_set(piece, TWO_ANALYSES))?;
        let reported = |piece: &BenchPiece| AUGMENTEDNET_REFERENCE.iter().any(|(set, _)| in_set(piece, set));
        let six = count(&|piece, index| both(piece, index) && reported(piece))?;
        Ok(Some(Comparison {
            collections,
            sonatas: row("anet-test-mps", first_of("anet-test-mps")?, None),
            all_test: row("anet-test", first_of("anet-test")?, None),
            variations_both: row(TWO_ANALYSES, variations, tavern),
            six: row("its six collections", six, Some(AUGMENTEDNET_ALL)),
        }))
    }
}

/// Prints, for each collection of the test pieces, how often the reading listed first is exactly the expert's label
/// beside AugmentedNet's figure, judged at the end of the piece and two bars after each moment.
/// `results` are those of `pieces`, in the same order.
pub fn print_published(
    pieces: &[BenchPiece],
    results: &[PieceResult],
    settled_lag: f64,
) -> Result<(), String> {
    for point in JudgingPoint::ALL {
        let Some(comparison) = Comparison::of(pieces, results, point)? else {
            return Ok(());
        };
        println!("\nexactly the expert's label (%), {}", point.text(settled_lag));
        println!(
            "{:<34} {:>7}  {:>17}  {:>17}  {:>6}  {:>17}  {:>12}",
            "", "", "whole", "key alone", "chord", "any offered", "first rank"
        );
        println!(
            "{:<34} {:>7}  {:>8} {:>8}  {:>8} {:>8}  {:>6}  {:>5} {:>5} {:>5}  {:>6} {:>6}",
            "",
            "frames",
            "harmo",
            "AugNet",
            "harmo",
            "AugNet",
            "harmo",
            "whole",
            "key",
            "chord",
            "shared",
            "exact"
        );
        for row in comparison.collections.iter().chain([&comparison.sonatas, &comparison.all_test]) {
            print_row(&row.name, &row.counts, row.published.as_ref());
        }
        let both = &comparison.variations_both;
        print_row(&format!("{}, both analyses", both.name), &both.counts, both.published.as_ref());
        let six = &comparison.six;
        print_row(&format!("{}, so counted", six.name), &six.counts, six.published.as_ref());
    }
    Ok(())
}

fn print_row(name: &str, counts: &ExactCounts, published: Option<&[f64; 6]>) {
    if counts.frames == 0 {
        return;
    }
    let percent = |count: f64| format!("{:.1}", 100.0 * count / counts.frames as f64);
    let reference = |feature: usize| published.map_or("-".into(), |p| format!("{:.1}", 100.0 * p[feature]));
    let [whole, key, chord] = counts.first.map(percent);
    let [any_whole, any_key, any_chord] = counts.any.map(|count| percent(count as f64));
    println!(
        "{name:<34} {:>7}  {whole:>8} {:>8}  {key:>8} {:>8}  {chord:>6}  {any_whole:>5} {any_key:>5} {any_chord:>5}  {:>6} {:>6}",
        counts.frames,
        reference(5),
        reference(0),
        percent(counts.shared as f64),
        percent(counts.shared_exact as f64)
    );
}
