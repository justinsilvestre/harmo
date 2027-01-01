//! Prints `bench`'s default output: the figures that a change should improve, those it should not make worse, the
//! verdict of the checks on them, and the figures given for information, each set's before and after with the
//! change between them.

use crate::bootstrap::ratio::{Values, paired_values, values};
use crate::checks::{CHECKS, Check, ORDER_CHECKS, Role};
use crate::headline::figures::{
    Among, FIRST_K_COLUMNS, Figure, Layer, PREFERRED_COLUMNS, PieceCounts, Ratio,
};
use crate::headline::table::{Table, interval_cell, value_cells};
use crate::judged_offers::JudgedOffers;
use crate::judging_point::JudgingPoint;
use crate::offered::common_reading::CommonReading;
use crate::offered::counts::misordered_where_other_acceptable;
use crate::offered::lists::OfferedLists;
use crate::offered::order::{OrderCounts, Untied, same_offers};
use crate::offered::shared_moments::SharedMoments;
use crate::order_change::order_broken;
use crate::practical::CATEGORIES;
use crate::report::RunRecord;
use crate::report::checks::{check_decimals, judge_check, print_collection_checks, print_decision};
use crate::report::summary::{FIRST_DOUBTFUL_COLUMNS, STANDING_COLUMNS};
use crate::report::third_expert::print_third_expert;
use crate::runner::PieceResult;
use rayon::prelude::*;
use std::collections::HashMap;

pub const NOTE: &str = "Brackets give the 95% interval of a change, from resampling the pieces: \
if it stays on one side of zero, the change is unlikely to be chance.";
pub const DETAIL: &str = "Full detail: harmo bench --detail";

const JUDGED: &str = "The readings offered at each moment are judged at the end of the piece, once all of it has been \
heard. Each figure below is judged in each set and in each of its collections: better where the interval \
of its change lies wholly on the better side of zero, failing where it lies wholly on the worse side.";
const ACCEPTABLE: &str = "1. Is a good reading offered? The share of the music where at least one reading offered is \
right, written differently or defensible, judging the whole reading, the key alone and the chord alone. The moments \
whose notes state no chord (a single line, bare octaves or two voices that hold no complete triad within a quarter \
note) are left out and judged apart (below).";
const DOUBTFUL: &str = "2. Fewer doubtful readings offered: the readings offered that are not acceptable (against a tendency \
or unexplained), whatever their rank, per moment, judging the whole reading, the key alone and the chord alone. A \
moment with no reading has no doubtful one, so two versions are compared only at the moments where both offer something. \
A rise neither passes nor fails: a sample of what was added has to be judged.";
const NOTHING: &str = "Where is nothing offered? The share of the music with no reading at all, so nothing by layer \
either, for information. A good reading lost or gained with all the others at a moment counts in 1.";
const LAYER_DOUBTFUL: &str = "2b. Fewer doubtful keys and chords offered by layer: the keys and chords offered one layer at a \
time, whatever their rank, judged by the key alone and the chord alone, that are not acceptable, per moment, compared \
as in 2 only where both versions offer something. A rise needs judging, as in 2.";
const BOTH: &str = "3. When experts disagree, are both views offered? Where two experts give different readings, \
the share of the music where the engine offers both, each layer offered on its own.";
const SHARED: &str = "4. Where experts agree, is their reading offered? Where two experts give the same reading, the \
share of the music where a reading offered is right or written differently, for the whole reading, the key alone and \
the chord alone. On tune it includes TAVERN, whose labels carry errors at many cadences; agreement-tune holds the same \
pieces without TAVERN, and only a gain there counts toward keeping a change.";
const THIN: &str = "Where the notes state no chord, is a good reading offered? The share of the moments left out \
of 1 where at least one reading offered is right, written differently or defensible.";
const ORDER: &str = "Order, for information: the share of the music where the engine lists a reading that is not \
acceptable ahead of one that is right, written differently or defensible. It depends on the ranking, so it decides \
nothing.";
const ORDER_PAIRED: &str = "Order, moment by moment, for information: the share of the music where a run places a \
reading that is not acceptable ahead of one that is right, written differently or defensible where the other run did \
not: an acceptable reading that both offer moved behind one that is not, or such a reading newly placed ahead of an \
acceptable one. An acceptable reading added behind one that is not, already offered, does not count, nor does a moment \
where the other run offers nothing acceptable.";
const ORDER_UNPAIRED: &str = "The run compared with does not record the order at each moment, so the order \
of every moment is compared, including those where only this run offers an acceptable reading.";
const ORDER_SHARE: &str = "Order, not paired by moment: the share of the music where the engine lists a reading that is \
not acceptable ahead of one that is right, written differently or defensible.";
const PREFERRED: &str = "P. The readings preferred beside all those offered: how many there are a moment, and how many of \
them are doubtful; the share of the music where one of them is acceptable, with the moments whose notes state no chord \
left out as in 1; where two experts give the same reading, the share where one is right or written differently; and where \
two experts differ, the share where each expert's exact reading is among them, and where each expert's key is. They decide \
nothing by themselves: a rule that prefers fewer readings lowers both the doubtful ones and the good ones.";
const RANKS: &str = "R1. Acceptable within the first k ranks: readings that no comparison of the order tells apart \
share a rank. The share of the music where a reading within the first k ranks, for k = 1, 2 and 3, is right, written \
differently or defensible, judging the whole reading, the key alone and the chord alone, with the moments whose notes \
state no chord left out as in 1; beside it, the mean number of readings within those ranks. The options of one \
reading not yet settled count as one reading. In this and the other order figures, a chord named in several keys counts \
once for the chord alone.";
const RANK_DOUBTFUL: &str = "R2. Doubtful readings in the ranks before the first rank that holds an acceptable one, per \
moment at which an acceptable reading is offered.";
const SUMMARY: &str = "Summary at equal numbers of readings. A rank figure can rise just because ranks grow larger, \
so the change is judged by these: each the mean over every order of the readings within each rank, computed exactly.";
const FIRST_K: &str = "E1. Expected acceptable among the first k readings: the expected share of the music where a \
reading among the first k offered, for k = 1, 2 and 3, is acceptable. Where fewer than k readings are offered, the \
whole list counts.";
const DOUBTFUL_BEFORE: &str = "E2. Expected doubtful readings before the first acceptable one: per moment at which an \
acceptable reading is offered, the readings against a tendency or unexplained expected before the first acceptable \
one.";
const BY_CHANCE: &str = "How often a tie decides the first place, for information: the share of the music where the \
first rank holds more than one reading, then, for the whole reading, the key alone and the chord alone, where it holds \
both an acceptable reading and one that is not.";
const STANDING: &str = "Where doubtful readings stand, for information: of all the doubtful readings offered, judging the \
whole reading, the share ranked above every acceptable reading at their moment, level with the first acceptable one, \
below it, and at moments where no acceptable reading is offered. Moments whose notes state no chord are left out.";
const FIRST_DOUBTFUL: &str = "First rank holding only doubtful readings, for information: the share of the music where \
no reading in the first rank is acceptable, and of it, where an acceptable reading is offered further down, and where \
none is offered.";
const ABOVE_SOME: &str = "Doubtful readings above acceptable ones, for information, readings in one rank being level: \
of all the doubtful readings offered, the share ranked above at least one acceptable reading of their moment; of all the \
acceptable readings offered, the share ranked below at least one doubtful reading; and the mean number of doubtful \
readings ranked above an acceptable reading, over the acceptable readings offered.";
const ABOVE_LOWER: &str = "Where two experts differ and a reading offered is exactly each of their labels, the mean \
number of doubtful readings ranked above the lower of the two, for information.";
const ORDER_DECIDES: &str = "The expected figures E1 and E2 decide only a change that leaves the readings offered at \
every moment the same as a set; otherwise they are given for information. The rank figures are reported beside them \
and decide nothing.";
const BEST: &str = "The best group that any reading offered at each moment falls in.";
const ALTERNATIVES: &str = "Every reading offered beside the one ranked first, judged on its own, by group; and the \
mean number of readings offered at each moment.";
const LAYERS: &str = "The same two, judging only the key, then only the chord, with the alternatives also counted \
per moment.";
const AT_TIME: &str =
    "Ranked first at the time: the reading ranked first two quarter notes after each moment, by group.";

/// The columns of `Figure::RankReadings` as the headline shows them.
const RANK_READINGS_COLUMNS: [&str; 3] = ["readings, k=1", "readings, k=2", "readings, k=3"];

/// The pieces evaluated now, the previous run's pieces by id, and the sets to report, with the readings offered judged
/// at one point.
pub struct Headline<'a> {
    pub point: JudgingPoint,
    pub results: &'a [PieceResult],
    pub previous: HashMap<&'a str, PieceCounts<'a>>,
    /// For each piece whose readings offered both runs record at each frame, the frames where this run breaks the
    /// order against the previous one and where the previous one breaks it against this one (see `order_change`).
    pub order_broken: HashMap<&'a str, (u64, u64)>,
    /// What each run offers of each piece that both hold, over the moments where both offer something.
    shared: HashMap<&'a str, SharedMoments>,
    /// The sets named on the command line, `tune` first, each with its collections.
    pub sets: Vec<(String, Vec<String>)>,
    /// Why the previous run cannot be judged against this one, such as a judging setting that differs. The changes
    /// are still printed, but no figure gets a verdict where this holds anything.
    pub not_comparable: Vec<String>,
    /// The counts behind the order figures of each piece evaluated now, and of each piece of the previous run that
    /// saved its lists, read with the frames left out of this run's piece of the same id.
    order_now: HashMap<&'a str, OrderCounts>,
    order_before: HashMap<&'a str, OrderCounts>,
    /// Where each piece with two analyses lists the label that the experts share, in this run and in the previous one.
    common: HashMap<&'a str, CommonPair>,
    /// Whether the previous run offers the same readings, with the same verdicts, at every labelled frame of every
    /// piece of this run, whatever their order. Only then do the order figures decide.
    pub offers_unchanged: bool,
    /// A reference run whose order figures are printed beside this run's, without judging against it.
    pub beside: Option<Beside<'a>>,
}

/// Where a piece lists the label that two experts share, in this run and, where it holds the piece, in the previous one.
pub type CommonPair = (CommonReading, Option<CommonReading>);

/// A reference run shown beside this one: its name and the counts behind its order figures by piece.
pub struct Beside<'a> {
    pub name: String,
    order: HashMap<&'a str, OrderCounts>,
}

/// Says how a saved run's lists are read where they record no groups of tied readings, or `None` where they all do.
pub fn untied_note(name: &str, run: &RunRecord, point: JudgingPoint) -> Option<String> {
    let why = match run.untied() {
        Untied::Scored => "it records its rules as weights, as the scoring engine's runs do",
        Untied::Unordered => "it records its rules as switches, as runs of an engine with no comparisons do",
    };
    run.lacks_ties(point).then(|| {
        format!(
            "{name} records no groups of tied readings; its order figures take it as {}, since {why}",
            run.untied().text()
        )
    })
}

/// The order figures of a set in this run and in the run beside it, over the pieces both hold.
pub struct BesideValues {
    pub this: Vec<f64>,
    pub beside: Vec<f64>,
    pub pieces: usize,
}

/// Reads the order counts of a saved run's pieces that this run also evaluated, leaving out the frames that this
/// run's piece of the same id leaves out.
fn order_of_records<'a>(
    (run, point): (&'a RunRecord, JudgingPoint),
    results: &[PieceResult],
) -> HashMap<&'a str, OrderCounts> {
    let thin: HashMap<&str, &[bool]> = results.iter().map(|r| (r.id.as_str(), r.thin.as_slice())).collect();
    run.pieces
        .par_iter()
        .filter_map(|p| {
            let thin = thin.get(p.id.as_str())?;
            Some((
                p.id.as_str(),
                OrderCounts::of_lists(&p.judged.at(point).as_ref()?.lists, thin, run.untied())?,
            ))
        })
        .collect()
}

fn with_order<'s>(counts: PieceCounts<'s>, order: Option<&'s OrderCounts>) -> PieceCounts<'s> {
    PieceCounts { order, ..counts }
}

impl<'a> Headline<'a> {
    /// Reads the figures judged at `point`. A previous run that does not hold them is left out.
    pub fn new(
        results: &'a [PieceResult],
        previous: Option<&'a RunRecord>,
        sets: Vec<(String, Vec<String>)>,
        point: JudgingPoint,
    ) -> Self {
        let run = previous.filter(|run| run.is_judged_at(point));
        let records = run.map_or(&[][..], |run| run.pieces.as_slice());
        let previous = records.iter().map(|p| (p.id.as_str(), PieceCounts::of_record(p, point))).collect();
        let lists: HashMap<&str, &OfferedLists> = records
            .iter()
            .filter_map(|p| Some((p.id.as_str(), &p.judged.at(point).as_ref()?.lists)))
            .collect();
        let lists_now = |r: &'a PieceResult| &r.judged.at(point).lists;
        let order_broken = results
            .par_iter()
            .filter_map(|r| Some((r.id.as_str(), order_broken(lists_now(r), lists.get(r.id.as_str())?)?)))
            .collect();
        let before: HashMap<&str, &JudgedOffers> =
            records.iter().filter_map(|p| Some((p.id.as_str(), p.judged.at(point).as_ref()?))).collect();
        let shared = results
            .par_iter()
            .filter_map(|r| {
                Some((r.id.as_str(), SharedMoments::of(r.judged.at(point), before.get(r.id.as_str())?)))
            })
            .collect();
        let order_now = results
            .par_iter()
            .filter_map(|r| {
                Some((r.id.as_str(), OrderCounts::of_lists(lists_now(r), &r.thin, Untied::Unordered)?))
            })
            .collect();
        let order_before = run.map_or_else(HashMap::new, |run| order_of_records((run, point), results));
        let common = results
            .par_iter()
            .filter(|r| !r.paired_frames.is_empty())
            .filter_map(|r| {
                let before = lists
                    .get(r.id.as_str())
                    .zip(run)
                    .and_then(|(lists, run)| CommonReading::of_lists(lists, run.untied(), &r.paired_frames));
                let now = CommonReading::of_lists(lists_now(r), Untied::Unordered, &r.paired_frames)?;
                Some((r.id.as_str(), (now, before)))
            })
            .collect();
        let offers_unchanged = !records.is_empty()
            && results.par_iter().all(|r| {
                lists.get(r.id.as_str()).and_then(|before| same_offers(lists_now(r), before)) == Some(true)
            });
        Headline {
            point,
            results,
            previous,
            order_broken,
            shared,
            sets,
            not_comparable: vec![],
            order_now,
            order_before,
            common,
            offers_unchanged,
            beside: None,
        }
    }

    /// Shows a reference run's order figures beside this run's, named `name`.
    /// Its counts at equal numbers of readings are read against this run's ranks (`OrderCounts::at_equal_numbers`).
    pub fn set_beside(&mut self, name: String, run: &'a RunRecord) {
        let mut order = order_of_records((run, self.point), self.results);
        let results: HashMap<&str, &PieceResult> = self.results.iter().map(|r| (r.id.as_str(), r)).collect();
        let equal: HashMap<&str, _> = run
            .pieces
            .par_iter()
            .filter_map(|p| {
                let this = results.get(p.id.as_str())?;
                let lists = (&p.judged.at(self.point).as_ref()?.lists, run.untied());
                Some((
                    p.id.as_str(),
                    OrderCounts::at_equal_numbers(lists, &this.judged.at(self.point).lists, &this.thin)?,
                ))
            })
            .collect();
        for (id, equal) in equal {
            if let Some(counts) = order.get_mut(id) {
                counts.equal = Some(equal);
            }
        }
        self.beside = Some(Beside { name, order });
    }

    /// Returns an order figure's values in this run and a figure's values in the run beside it, over the set's
    /// pieces that both hold, or `None` where there is no run beside or it holds none of them.
    pub fn beside_values(&self, set: &str, (figure, other_figure): (Figure, Figure)) -> Option<BesideValues> {
        let beside = self.beside.as_ref()?;
        let pairs: Vec<(Vec<Ratio>, Vec<Ratio>)> = self
            .members(set)
            .filter_map(|r| {
                let id = r.id.as_str();
                let counts = PieceCounts::of_result(r, self.point);
                let this = figure.ratios(&with_order(counts, self.order_now.get(id)))?;
                let other = other_figure.ratios(&with_order(counts, beside.order.get(id)))?;
                Some((this, other))
            })
            .collect();
        if pairs.is_empty() {
            return None;
        }
        let pieces = pairs.len();
        let (this, other): (Vec<Vec<Ratio>>, Vec<Vec<Ratio>>) = pairs.into_iter().unzip();
        Some(BesideValues { this: values(&this), beside: values(&other), pieces })
    }

    /// Returns the figure's values over the set's pieces: before and after over the pieces of both runs
    /// where the previous run has the figure, and after alone otherwise. The figures on doubtful readings are compared
    /// over the moments where both runs offer something, and given alone where the previous run does not record what
    /// it offers at each moment.
    pub fn values(&self, set: &str, figure: Figure) -> Option<Values> {
        if figure == Figure::Order
            && let Some(values) = self.order_by_moment(set)
        {
            return Some(values);
        }
        if figure.is_over_shared_moments() && self.holds_pieces_of(set) {
            let alone = || Some(Values { before: None, after: self.values_now(set, figure)?, changes: None });
            return self.over_shared_moments(set, figure).or_else(alone);
        }
        let now = self.ratios_now(set, figure);
        let before =
            |id: &str| figure.ratios(&with_order(*self.previous.get(id)?, self.order_before.get(id)));
        let paired: Vec<(Vec<Ratio>, Vec<Ratio>)> =
            now.iter().filter_map(|(id, after)| Some((after.clone(), before(id)?))).collect();
        if !paired.is_empty() {
            return paired_values(&paired);
        }
        let after: Vec<Vec<Ratio>> = now.into_iter().map(|(_, ratios)| ratios).collect();
        (!after.is_empty()).then(|| Values { before: None, after: values(&after), changes: None })
    }

    /// Reports whether the previous run holds a piece of the set.
    fn holds_pieces_of(&self, set: &str) -> bool {
        self.members(set).any(|r| self.previous.contains_key(r.id.as_str()))
    }

    /// Returns the figure's values before and after over the moments where both runs offer something, or `None` where
    /// the previous run does not record what is offered at each moment of every piece of the set that it holds.
    fn over_shared_moments(&self, set: &str, figure: Figure) -> Option<Values> {
        let shared = self.members(set).filter_map(|r| self.shared.get(r.id.as_str()));
        paired_values(&shared.map(|piece| figure.shared_ratios(piece)).collect::<Option<Vec<_>>>()?)
    }

    /// Returns the checks that cannot be made, since the previous run does not record what they need: those whose
    /// figure this run gives for a set named, with no change from the previous run though it holds pieces of the set.
    pub fn unchecked(&self) -> Vec<&'static Check> {
        let lacks_change = |set: &str, check: &Check| {
            self.holds_pieces_of(set) && self.values(set, check.figure).is_some_and(|v| v.changes.is_none())
        };
        CHECKS.iter().filter(|check| self.sets.iter().any(|(set, _)| lacks_change(set, check))).collect()
    }

    /// Returns the figure's values in this run over all the set's pieces.
    pub fn values_now(&self, set: &str, figure: Figure) -> Option<Vec<f64>> {
        let ratios: Vec<Vec<Ratio>> = self.ratios_now(set, figure).into_iter().map(|(_, r)| r).collect();
        (!ratios.is_empty()).then(|| values(&ratios))
    }

    /// Returns the figure's ratios in this run for each of the set's pieces that has it.
    fn ratios_now(&self, set: &str, figure: Figure) -> Vec<(&'a str, Vec<Ratio>)> {
        let ratios = |r: &'a PieceResult| {
            let order = self.order_now.get(r.id.as_str());
            let counts = with_order(PieceCounts::of_result(r, self.point), order);
            Some((r.id.as_str(), figure.ratios(&counts)?))
        };
        self.members(set).filter_map(ratios).collect()
    }

    /// Returns where each of the set's pieces with two analyses lists the label that the experts share.
    pub fn common_readings(&self, set: &str) -> Vec<(&'a str, CommonPair)> {
        self.members(set)
            .filter_map(|r| self.common.get_key_value(r.id.as_str()))
            .map(|(&id, &c)| (id, c))
            .collect()
    }

    /// Returns how many pieces of the set this run holds.
    pub fn piece_count(&self, set: &str) -> usize {
        self.members(set).count()
    }

    fn members(&self, set: &str) -> impl Iterator<Item = &'a PieceResult> {
        let set = set.to_string();
        self.results.iter().filter(move |r| set == "all" || r.sets.contains(&set))
    }

    /// Returns the order paired by moment over the set's pieces in both runs: before, the share where the
    /// previous run lists an unexplained reading ahead of an acceptable one and this run offers an acceptable
    /// reading; after, the same with the runs swapped. `None` where there is no previous run, or where it does
    /// not record the order at each moment for every piece of the set that it holds.
    fn order_by_moment(&self, set: &str) -> Option<Values> {
        let pair = |r: &PieceResult| -> Option<Option<(Vec<Ratio>, Vec<Ratio>)>> {
            let before = self.previous.get(r.id.as_str())?;
            let Some(before) = before.offered else {
                return Some(None);
            };
            let offered = &r.judged.at(self.point).counts;
            let paired = match self.order_broken.get(r.id.as_str()) {
                Some(&broken) => Some(broken),
                None => misordered_where_other_acceptable(offered, before),
            };
            let frames = offered.frames;
            Some(paired.map(|(after, before)| {
                (vec![Ratio::percent(after, frames)], vec![Ratio::percent(before, frames)])
            }))
        };
        let pieces: Option<Vec<_>> = self.members(set).filter_map(pair).collect();
        paired_values(&pieces?)
    }

    pub fn has_previous(&self) -> bool {
        !self.previous.is_empty()
    }

    /// Reports whether the checks judge this run against the previous one: there is one, and it is comparable.
    pub fn is_judged(&self) -> bool {
        self.has_previous() && self.not_comparable.is_empty()
    }
}

/// Prints the default output up to the figures given for information, which end with the cadences
/// where they are measured and then `DETAIL`.
pub fn print_headline(headline: &Headline) {
    if headline.has_previous() {
        println!("\n{NOTE}");
    }
    println!("\n{JUDGED}");
    heading("What a change should improve");
    check_section(headline, ACCEPTABLE, &CHECKS[0]);
    check_section(headline, DOUBTFUL, &CHECKS[1]);
    check_section(headline, LAYER_DOUBTFUL, &CHECKS[4]);
    section(headline, NOTHING, &[(Figure::NothingOffered, &["share"])]);
    check_section(headline, BOTH, &CHECKS[2]);
    check_section(headline, SHARED, &CHECKS[3]);
    print_third_expert(headline);
    heading("What it should not make worse");
    check_section(headline, THIN, &CHECKS[5]);
    heading("The readings preferred");
    println!("\n{PREFERRED}");
    print_preferred(headline);
    heading("The order of the readings offered");
    println!("\n{ORDER_DECIDES}");
    let ranks: &[(Figure, &[&str])] =
        &[(Figure::RankAcceptable, &FIRST_K_COLUMNS), (Figure::RankReadings, &RANK_READINGS_COLUMNS)];
    section(headline, RANKS, ranks);
    section(headline, RANK_DOUBTFUL, &[(Figure::RankDoubtfulBefore, &["whole", "key", "chord"])]);
    println!("\n{SUMMARY}");
    check_section(headline, FIRST_K, &ORDER_CHECKS[0]);
    check_section(headline, DOUBTFUL_BEFORE, &ORDER_CHECKS[1]);
    section(headline, BY_CHANCE, &[(Figure::FirstByChance, &["first rank shared", "whole", "key", "chord"])]);
    section(headline, STANDING, &[(Figure::DoubtfulStanding, &STANDING_COLUMNS)]);
    section(headline, FIRST_DOUBTFUL, &[(Figure::FirstDoubtfulOnly, &FIRST_DOUBTFUL_COLUMNS)]);
    let above: &[(Figure, &[&str])] = &[
        (Figure::DoubtfulAboveSome, &["doubtful above some acceptable"]),
        (Figure::AcceptableBelowSome, &["acceptable below some doubtful"]),
        (Figure::DoubtfulAboveAcceptable, &["mean doubtful above an acceptable"]),
    ];
    section(headline, ABOVE_SOME, above);
    section(headline, ABOVE_LOWER, &[(Figure::DoubtfulAboveLower, &["mean"])]);
    crate::report::summary::print_beside(headline);
    if headline.is_judged() {
        print_collection_checks(headline);
    }
    if headline.has_previous() || !headline.not_comparable.is_empty() {
        print_decision(headline);
    }
    heading("For information only");
    print_order(headline);
    let groups: Vec<&str> = CATEGORIES.iter().map(|c| c.name()).collect();
    section(headline, BEST, &[(Figure::Best(Layer::Whole), &groups)]);
    let mean: &[&str] = &["readings offered"];
    section(
        headline,
        ALTERNATIVES,
        &[(Figure::Alternatives(Layer::Whole), &groups), (Figure::MeanOffered, mean)],
    );
    print_layers(headline, &groups);
    section(headline, AT_TIME, &[(Figure::AtTime, &groups)]);
}

/// Prints the figures of all the readings offered above those of the readings preferred.
pub fn print_preferred(headline: &Headline) {
    for (set, _) in &headline.sets {
        let mut table = Table::new(set, PREFERRED_COLUMNS.iter().map(|c| c.to_string()).collect());
        for (name, among) in [("all offered", Among::Offered), ("preferred", Among::Preferred)] {
            let figure = Figure::Preferred(among);
            let Some(values) = headline.values(set, figure) else { return };
            table.row(name, vec![]);
            add_rows(&mut table, &(values, decimals(figure)));
        }
        print!("\n{}", table.render());
    }
}

/// Prints the order, paired by moment where the previous run allows it, with a note on each set where it does not.
fn print_order(headline: &Headline) {
    let unpaired = unpaired_order(headline);
    let is_paired = headline.has_previous() && unpaired.len() < headline.sets.len();
    section(headline, if is_paired { ORDER_PAIRED } else { ORDER }, &[(Figure::Order, &["share"])]);
    if headline.has_previous() && !unpaired.is_empty() {
        println!("\n{ORDER_UNPAIRED} ({})", unpaired.join(", "));
    }
}

/// Returns the sets named where the order cannot be paired by moment, since the previous run does not record it.
pub fn unpaired_order<'h>(headline: &'h Headline) -> Vec<&'h str> {
    let sets = headline.sets.iter().map(|(set, _)| set.as_str());
    sets.filter(|set| headline.order_by_moment(set).is_none()).collect()
}

/// Prints a check's figure for each set, with the verdict on each change.
fn check_section(headline: &Headline, sentence: &str, check: &'static Check) {
    println!("\n{sentence}");
    let decimals = vec![check_decimals(check); check.columns.len()];
    for (set, _) in &headline.sets {
        let Some(values) = headline.values(set, check.figure) else {
            continue;
        };
        let mut table = Table::new(set, check.columns.iter().map(|c| c.to_string()).collect());
        add_rows(&mut table, &(values, decimals.clone()));
        let judged = judge_check(headline, set, check);
        let decides = check.role != Role::Order || headline.offers_unchanged;
        if headline.is_judged() && decides && !judged.is_empty() {
            table.row("  verdict", judged.iter().map(|j| j.verdict.word().to_string()).collect());
        }
        print!("\n{}", table.render());
    }
}

/// Prints the order as a share of the music, not paired by moment, for `bench --detail`.
pub fn print_order_share(headline: &Headline) {
    section(headline, ORDER_SHARE, &[(Figure::OrderShare, &["share"])]);
}

fn heading(text: &str) {
    println!("\n{text}\n{}", "-".repeat(text.len()));
}

/// Prints a section's sentence, then a table for each set with the figures side by side.
fn section(headline: &Headline, sentence: &str, figures: &[(Figure, &[&str])]) {
    println!("\n{sentence}");
    for (set, _) in &headline.sets {
        let parts: Option<Vec<Values>> = figures.iter().map(|(f, _)| headline.values(set, *f)).collect();
        let Some(parts) = parts else {
            continue;
        };
        let columns = figures.iter().flat_map(|(_, names)| names.iter().map(|n| n.to_string())).collect();
        let mut table = Table::new(set, columns);
        add_rows(&mut table, &joined(figures, &parts));
        print!("\n{}", table.render());
    }
}

/// Prints the best offered and the alternatives by group with each layer judged alone.
fn print_layers(headline: &Headline, groups: &[&str]) {
    println!("\n{LAYERS}");
    let figures = [
        ("best offered, key", Figure::Best(Layer::Key)),
        ("best offered, chord", Figure::Best(Layer::Chord)),
        ("alternatives, key", Figure::Alternatives(Layer::Key)),
        ("alternatives, chord", Figure::Alternatives(Layer::Chord)),
    ];
    for (set, _) in &headline.sets {
        let mut table = Table::new(set, groups.iter().map(|g| g.to_string()).collect());
        for (name, figure) in figures {
            let Some(values) = headline.values(set, figure) else {
                continue;
            };
            table.row(name, vec![]);
            add_rows(&mut table, &(values, decimals(figure)));
            let Figure::Alternatives(layer) = figure else {
                continue;
            };
            let per_moment = Figure::AlternativesPerMoment(layer);
            if let Some(values) = headline.values(set, per_moment) {
                add_labelled_rows(&mut table, "  per moment, ", &(values, decimals(per_moment)));
            }
        }
        print!("\n{}", table.render());
    }
}

/// Joins the values of figures shown side by side, with the decimals of each column.
fn joined(figures: &[(Figure, &[&str])], parts: &[Values]) -> (Values, Vec<usize>) {
    let before = parts.iter().map(|v| v.before.clone()).collect::<Option<Vec<_>>>().map(|b| b.concat());
    let changes = parts.iter().map(|v| v.changes.clone()).collect::<Option<Vec<_>>>().map(|c| c.concat());
    let after = parts.iter().flat_map(|v| v.after.clone()).collect();
    let decimals = figures
        .iter()
        .zip(parts)
        .flat_map(|((figure, _), v)| std::iter::repeat_n(decimals(*figure)[0], v.after.len()));
    (Values { before, after, changes }, decimals.collect())
}

/// Returns the number of decimals of each column of a figure.
fn decimals(figure: Figure) -> Vec<usize> {
    let decimals = match figure {
        Figure::AlternativesPerMoment(_) | Figure::DoubtfulPerMoment | Figure::LayerDoubtful => 4,
        Figure::NothingOffered | Figure::MeanOffered | Figure::RankReadings | Figure::EqualReadings => 2,
        Figure::RankDoubtfulBefore => 4,
        Figure::DoubtfulAboveAcceptable | Figure::DoubtfulAboveLower => 3,
        _ => 1,
    };
    if let Figure::Preferred(_) = figure {
        return vec![2, 2, 1, 1, 1, 1];
    }
    vec![decimals; 9]
}

fn add_rows(table: &mut Table, values: &(Values, Vec<usize>)) {
    add_labelled_rows(table, "  ", values);
}

/// The decimals added to every change and its interval, from `HARMO_EXTRA_DECIMALS`, so that an interval
/// whose bound rounds to zero can be read on its side of zero.
fn extra_decimals() -> usize {
    std::env::var("HARMO_EXTRA_DECIMALS").ok().and_then(|value| value.parse().ok()).unwrap_or(0)
}

/// Adds the rows before, after and change, each label after `prefix`.
fn add_labelled_rows(table: &mut Table, prefix: &str, (values, decimals): &(Values, Vec<usize>)) {
    if let Some(before) = &values.before {
        table.row(&format!("{prefix}before"), value_cells(before, decimals));
    }
    table.row(&format!("{prefix}after"), value_cells(&values.after, decimals));
    if let Some(changes) = &values.changes {
        let extra = extra_decimals();
        let cells =
            changes.iter().zip(decimals).map(|(change, &d)| interval_cell(change, d + extra)).collect();
        table.row(&format!("{prefix}change"), cells);
    }
}
