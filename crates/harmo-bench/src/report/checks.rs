//! Judges a change by the checks, for each set named and each of its collections, and prints the verdicts:
//! beside each figure for the sets, in one table per set for its collections, and the decision at the end.

use crate::bootstrap::Interval;
use crate::checks::{CHECKS, Check, ORDER_CHECKS, ORDER_GAIN_K, Role, Verdict, judge};
use crate::headline::figures::Figure;
use crate::headline::table::{Table, interval_cell};
use crate::offered::order::FIRST_K;
use crate::report::headline::Headline;
use crate::results::set_names::row_name;

/// The verdict on one column of a check, in one set or collection.
pub struct Judged {
    pub set: String,
    pub check: &'static Check,
    pub column: usize,
    pub change: Interval,
    pub verdict: Verdict,
    /// The change in the earned figure of the column's layer, where it excuses a rise.
    pub earned: Option<Interval>,
}

impl Judged {
    fn name(&self) -> String {
        format!("{}, {}", self.check.id, self.check.columns[self.column])
    }
}

/// Judges each column of a check in a set or collection, or returns nothing where there is no previous run.
pub fn judge_check(headline: &Headline, set: &str, check: &'static Check) -> Vec<Judged> {
    let Some(changes) = headline.values(set, check.figure).and_then(|values| values.changes) else {
        return vec![];
    };
    let earned = check
        .is_earnable
        .then(|| headline.values(set, earned_figure(check)).and_then(|values| values.changes))
        .flatten();
    let judged = |(column, change): (usize, &Interval)| {
        let earned = earned.as_ref().map(|earned| earned[column]);
        let verdict = judge(change, check.better, earned.as_ref());
        Judged { set: set.to_string(), check, column, change: *change, verdict, earned }
    };
    changes.iter().enumerate().map(judged).collect()
}

/// The checks that judge this run against the previous one: those of docs/measures.md, "Keeping a change", and the
/// order figures as well where the previous run offers the same readings at every moment.
pub fn judged_checks(headline: &Headline) -> Vec<&'static Check> {
    let order: &'static [Check] = if headline.offers_unchanged { &ORDER_CHECKS } else { &[] };
    CHECKS.iter().chain(order).collect()
}

/// The fewest pieces a collection needs to be judged on its own. Its interval comes from resampling its pieces,
/// and with fewer pieces than this the resampled changes take too few distinct values to bound chance: one piece
/// gives a single point. Smaller collections are judged only as part of their set, and printed for information.
pub const MIN_PIECES_JUDGED: usize = 10;

/// Returns the collections of a set that hold enough pieces to be judged on their own.
pub fn judged_collections<'h>(
    headline: &'h Headline,
    collections: &'h [String],
) -> impl Iterator<Item = &'h String> {
    collections.iter().filter(|c| headline.piece_count(c) >= MIN_PIECES_JUDGED)
}

/// Returns the collections of a set too small to be judged on their own.
fn small_collections<'h>(headline: &'h Headline, collections: &'h [String]) -> Vec<&'h String> {
    collections.iter().filter(|c| headline.piece_count(c) < MIN_PIECES_JUDGED).collect()
}

/// Returns the number of decimals of a check's figure: points for shares, more for counts per moment.
pub fn check_decimals(check: &Check) -> usize {
    match check.figure {
        Figure::DoubtfulPerMoment | Figure::LayerDoubtful | Figure::DoubtfulBeforeAcceptable => 4,
        _ => 2,
    }
}

/// Prints, for each set with collections, the checks judged in each collection: those that pass in every
/// collection on one line, and each collection where a check fails or is allowed by the earned rule.
pub fn print_collection_checks(headline: &Headline) {
    println!(
        "\nCollections: each collection is judged by the same checks, with its own interval. \
Where every collection passes a check, one line says so; otherwise each collection that fails it, or that it \
allows only by the earned rule, is listed. A collection of fewer than {MIN_PIECES_JUDGED} pieces is judged only \
as part of its set, since resampling so few pieces cannot bound chance; it is listed for information."
    );
    for (set, collections) in headline.sets.iter().filter(|(_, collections)| !collections.is_empty()) {
        let columns = ["collection", "change", "verdict"].map(String::from).to_vec();
        let mut table = Table::new(&format!("{set}, by collection"), columns);
        for check in judged_checks(headline) {
            let judged: Vec<Judged> = judged_collections(headline, collections)
                .flat_map(|collection| judge_check(headline, collection, check))
                .collect();
            for column in 0..check.columns.len() {
                add_column_rows(&mut table, &judged, (check, column));
            }
        }
        print!("\n{}", table.render());
        print_small_collections(headline, &small_collections(headline, collections));
    }
}

/// Prints, for information, the checks that each collection too small to be judged on its own would fail.
fn print_small_collections(headline: &Headline, small: &[&String]) {
    for collection in small {
        let judged: Vec<Judged> = judged_checks(headline)
            .into_iter()
            .flat_map(|check| judge_check(headline, collection, check))
            .collect();
        let failing: Vec<&Judged> = judged.iter().filter(|j| !j.verdict.passes()).collect();
        let (name, pieces) = (row_name(collection), headline.piece_count(collection));
        let outcome = if failing.is_empty() {
            "no check would fail".to_string()
        } else {
            format!("would fail {}", listed(&failing))
        };
        let pieces = if pieces == 1 { "1 piece".to_string() } else { format!("{pieces} pieces") };
        println!("  {name}, {pieces}, not judged on its own: {outcome}.");
    }
}

/// Adds the rows of one column of a check over the collections.
fn add_column_rows(table: &mut Table, judged: &[Judged], (check, column): (&Check, usize)) {
    let of_column: Vec<&Judged> = judged.iter().filter(|j| j.column == column).collect();
    let Some(first) = of_column.first() else {
        return;
    };
    let name = first.name();
    let notable: Vec<&&Judged> =
        of_column.iter().filter(|j| matches!(j.verdict, Verdict::Fails | Verdict::Earned)).collect();
    if notable.is_empty() {
        let cells = vec![format!("all {} pass", of_column.len()), String::new(), String::new()];
        table.row(&name, cells);
        return;
    }
    for (index, judged) in notable.iter().enumerate() {
        let label = if index == 0 { name.as_str() } else { "" };
        table.row(label, judged_cells(judged, check_decimals(check)));
    }
}

fn judged_cells(judged: &Judged, decimals: usize) -> Vec<String> {
    vec![row_name(&judged.set), interval_cell(&judged.change, decimals), verdict_text(judged)]
}

/// The verdict with its reason: the earned figure that allows a rise, or what makes a change fail.
fn verdict_text(judged: &Judged) -> String {
    match (judged.verdict, &judged.earned) {
        (Verdict::Earned, Some(earned)) => format!("allowed: earned {}", interval_cell(earned, 4)),
        (Verdict::Fails, Some(earned)) => {
            format!("FAILS: worse, not earned ({})", interval_cell(earned, 4))
        }
        (Verdict::Fails, None) => "FAILS: worse".to_string(),
        (verdict, _) => verdict.word().to_string(),
    }
}

/// The verdicts that decide whether a change is kept, over the sets named and their collections.
pub struct Decision {
    /// The figures that can keep a change and are better in a set named.
    pub gains: Vec<Judged>,
    /// The figures that fail, in a set named or a collection.
    pub failures: Vec<Judged>,
    /// The rises allowed by the earned rule, in a set named or a collection.
    pub allowed: Vec<Judged>,
    /// The checks that could not be made, since the previous run does not record what they need.
    pub unchecked: Vec<&'static Check>,
}

/// What the checks say of a change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    /// Some figure that can improve is better in a set named, and no check fails in any set or collection.
    Kept,
    Rejected,
    /// No check made fails, but some check could not be made.
    Undecided,
}

impl Outcome {
    /// Says the outcome in capitals, as reports print it.
    pub fn text(self) -> &'static str {
        match self {
            Outcome::Kept => "KEPT by the checks",
            Outcome::Rejected => "REJECTED by the checks",
            Outcome::Undecided => "NO VERDICT, since some check could not be made",
        }
    }
}

impl Decision {
    pub fn outcome(&self) -> Outcome {
        if !self.failures.is_empty() {
            Outcome::Rejected
        } else if !self.unchecked.is_empty() {
            Outcome::Undecided
        } else if self.gains.is_empty() {
            Outcome::Rejected
        } else {
            Outcome::Kept
        }
    }
}

/// Says which checks could not be made against the previous run, and why, or returns `None` where all were made.
pub fn unchecked_note(unchecked: &[&'static Check]) -> Option<String> {
    let names: Vec<&str> = unchecked.iter().map(|check| check.id).collect();
    (!names.is_empty()).then(|| {
        format!(
            "Not checked: {}. The previous run does not record what is needed at each moment. To check it, bench the \
engine without the change again and compare with that run.",
            names.join("; ")
        )
    })
}

/// Judges every check in each set named and each collection judged on its own, or returns nothing where there is
/// no previous run.
pub fn decide(headline: &Headline) -> Option<Decision> {
    let checks = judged_checks(headline);
    let judge_all =
        |set: &str| checks.iter().flat_map(|check| judge_check(headline, set, check)).collect::<Vec<_>>();
    let named: Vec<Judged> = headline.sets.iter().flat_map(|(set, _)| judge_all(set)).collect();
    if named.is_empty() {
        return None;
    }
    let collections: Vec<Judged> = headline
        .sets
        .iter()
        .flat_map(|(_, collections)| judged_collections(headline, collections))
        .flat_map(|set| judge_all(set))
        .collect();
    let (failures, rest): (Vec<Judged>, Vec<Judged>) =
        named.into_iter().chain(collections).partition(|j| !j.verdict.passes());
    let (allowed, rest): (Vec<Judged>, Vec<Judged>) =
        rest.into_iter().partition(|j| j.verdict == Verdict::Earned);
    let named_sets: Vec<&String> = headline.sets.iter().map(|(set, _)| set).collect();
    let gains = rest
        .into_iter()
        .filter(|j| named_sets.contains(&&j.set) && j.verdict == Verdict::Better && is_gain(j))
        .collect();
    Some(Decision { gains, failures, allowed, unchecked: headline.unchecked() })
}

/// Prints whether the change is kept, with every figure better in a set named, failing or allowed by the earned
/// rule.
pub fn print_decision(headline: &Headline) {
    if !headline.not_comparable.is_empty() {
        print_no_verdict(&headline.not_comparable);
        return;
    }
    let Some(decision) = decide(headline) else {
        return;
    };
    let heading = "Verdict";
    println!("\n{heading}\n{}", "-".repeat(heading.len()));
    println!("\n{}.", decision.outcome().text());
    if let Some(note) = unchecked_note(&decision.unchecked) {
        println!("- {note}");
    }
    println!("- {}", order_note(headline));
    if decision.gains.is_empty() {
        println!("- Nothing that a change should improve is better in any set named.");
    } else {
        println!("- Better: {}.", listed(&refs(&decision.gains)));
    }
    if decision.failures.is_empty() {
        println!("- No check fails in any set, or in any collection of {MIN_PIECES_JUDGED} pieces or more.");
    } else {
        println!("- Fails: {}.", listed(&refs(&decision.failures)));
    }
    if !decision.allowed.is_empty() {
        println!("- Allowed by the earned rule: {}.", listed(&refs(&decision.allowed)));
    }
    println!("- Not judged here: the cause of the gain (differences --compare) and the explanations.");
}

/// Says whether the order figures decide: only where the two runs offer the same readings at every moment.
pub fn order_note(headline: &Headline) -> &'static str {
    if headline.offers_unchanged {
        "The readings offered are the same as a set at every moment, so the change only reorders them and the order \
figures at equal numbers of readings decide: the expected acceptable among the first 1 or 2 must be better on tune, \
and no expected figure worse anywhere."
    } else {
        "The readings offered differ, so the order figures are given for information only."
    }
}

/// Prints that the change gets no verdict, and why: the runs differ in what the checks judge, or the previous one lacks
/// the figures.
pub fn print_no_verdict(reasons: &[String]) {
    let heading = "Verdict";
    println!("\n{heading}\n{}", "-".repeat(heading.len()));
    println!(
        "\nNO VERDICT: the previous run cannot be judged against this one: {}. Bench the engine without the change \
as this run was made, and compare with that run.",
        reasons.join("; ")
    );
}

/// The set that holds the pieces of `tune` with two experts' analyses other than TAVERN's, whose labels carry
/// errors at many cadences.
pub const WITHOUT_TAVERN: &str = "agreement-tune";

/// Reports whether a figure that is better can keep a change: any figure a change should improve, except that
/// the experts' shared reading counts only on the pieces without TAVERN, so that a gain made on TAVERN's label
/// errors alone does not keep a change.
fn is_gain(judged: &Judged) -> bool {
    let is_shared = judged.check.figure == Figure::SharedKept;
    let is_order_gain = judged.check.figure == Figure::FirstAcceptable
        && judged.column % FIRST_K < ORDER_GAIN_K
        && judged.set == ORDER_SET;
    (judged.check.role == Role::Improves && (!is_shared || judged.set == WITHOUT_TAVERN)) || is_order_gain
}

/// The set on which a change that only reorders must improve acceptable among the first 1 or 2.
pub const ORDER_SET: &str = "tune";

fn refs(judged: &[Judged]) -> Vec<&Judged> {
    judged.iter().collect()
}

fn listed(judged: &[&Judged]) -> String {
    let item = |j: &&Judged| {
        let decimals = check_decimals(j.check);
        format!("{} in {} ({})", j.name(), row_name(&j.set), interval_cell(&j.change, decimals))
    };
    judged.iter().map(item).collect::<Vec<_>>().join("; ")
}

/// The earned figure that excuses a rise in the check's figure: that of the offers by layer for the keys and
/// chords offered by layer, that of the readings offered whole otherwise.
fn earned_figure(check: &Check) -> Figure {
    match check.figure {
        Figure::LayerDoubtful => Figure::LayerEarned,
        _ => Figure::Earned,
    }
}
