//! What became of every reading considered for a moment: which steps it passed, and why, and the step that stopped it, with
//! the reason. Each reason is the one that the step returned as it decided (`engine::decision`): the search's are recorded
//! as it runs (`search::decisions`) and kept with each interpretation (`Layers::let_in`), and the offering returns its own
//! (`holders::offering`). Nothing here tests the notes, but for a reading asked about that no step considered.

pub(crate) mod follow;
mod rule;

use crate::engine::decision::Reason;
use crate::engine::layers::reasons::LetIn as LetInBy;
use crate::engine::parents::opens::{KeptOut, Opens};
use crate::engine::ruleset::RuleSet;
use crate::engine::search::decisions::DropReason;
use crate::heard::Heard;
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offer::pool::reasons::Offered;
use crate::offers::offered::by_states::Given;
use crate::offers::offered::holders::{Offering, offering};
use crate::offers::offered::kept_key::WhyKept;
use crate::offers::offered::reasons::{LetIn, NotOffered};
use crate::offers::order::cost::Affordable;
use crate::offers::order::look_back::ArrivalAhead;
use crate::offers::order::{Moment, tied_groups};
use crate::offers::preferred::preferred;
use crate::offers::preferred::reasons::Because;
use crate::rules::chord::proposal::Unproposed;
use crate::theory::label::Label;
use follow::{Path, paths, same_chord};
pub use follow::{first_with_chord, let_in};

/// The steps that a reading of a moment goes through, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Step {
    /// The notes suggest its chord, or the chord goes on from before.
    Suggested,
    /// The music may enter its key, and its chord may begin after the one before.
    LetIn,
    /// The notes, up to those heard when the readings are offered, rule out neither its chord nor its key.
    Survives,
    /// The notes of the moment bear it out.
    BorneOut,
    /// It costs too little more to believe than the cheapest reading to be left out, and its key has not been left behind.
    Offered,
}

impl Step {
    pub const ALL: [Step; 5] = [Step::Suggested, Step::LetIn, Step::Survives, Step::BorneOut, Step::Offered];
}

/// Why a reading passed a step.
#[derive(Clone, Debug)]
pub enum Passed {
    /// The rules that suggest its chord at the moment, if any do, and the first slice since which an interpretation has held
    /// the chord, where that is before the moment.
    Suggested {
        by: Vec<&'static str>,
        since: Option<usize>,
    },
    /// Why its chord began in its key, at the slice given.
    LetIn {
        why: LetInBy,
        at: usize,
    },
    /// Why its chord may begin at the moment after the first interpretation it opens after, though every interpretation
    /// with it is dropped there.
    Opens(Opens),
    /// How many of the interpretations held when the readings are offered keep it.
    Survives {
        held: usize,
        of: usize,
    },
    BorneOut(Offered),
    /// Its rank among the readings offered, from 1, why it is offered, how much more than the cheapest it costs, why it is
    /// preferred, if it is, and the cadence to which its key owes its place in the order, or the
    /// tonic that showed that key where the moment keeps it, if either does.
    Offered {
        rank: usize,
        why: LetIn,
        more: f64,
        preferred: Option<Because>,
        leads_to: Option<Box<ArrivalAhead>>,
        kept_by: Option<WhyKept>,
    },
}

/// Why a step stopped a reading.
#[derive(Clone, Debug)]
pub enum Stopped {
    /// The tests that the notes fail for its chord, by the rule that would suggest it.
    Unsuggested(Vec<(&'static str, Vec<Unproposed>)>),
    /// The notes suggest its chord, but no function names it so in its key.
    Unnamed,
    /// It does not begin after any interpretation, for this reason after most.
    KeptOut(KeptOut),
    /// Every interpretation with it is dropped, most of the last for this reason, which speaks of the last chord of an
    /// interpretation dropped: this reading, or one that followed it.
    Dropped(DropReason, Label),
    /// The interpretations that go on name its chord only over other basses, as in these readings.
    OverAnotherBass(Vec<Label>),
    /// No interpretation of the moment that goes on gives it.
    NotGiven,
    NotOffered(NotOffered),
}

/// Where a reading stopped: the step, the slice at which it was decided, and why.
#[derive(Clone, Debug)]
pub struct Stop {
    pub step: Step,
    pub slice: usize,
    pub why: Stopped,
}

/// A reading considered for a moment.
#[derive(Clone, Debug)]
pub struct Considered {
    pub reading: Label,
    /// The steps it passed, in order.
    pub passed: Vec<Passed>,
    /// Where it stopped, or `None` for a reading offered.
    pub stopped: Option<Stop>,
    /// For a reading offered, or left out by its cost, as another name of a chord that an interpretation holds: the reading
    /// that the interpretation gives the moment, which took the earlier steps.
    pub through: Option<Label>,
}

impl Passed {
    pub fn step(&self) -> Step {
        match self {
            Passed::Suggested { .. } => Step::Suggested,
            Passed::LetIn { .. } | Passed::Opens(_) => Step::LetIn,
            Passed::Survives { .. } => Step::Survives,
            Passed::BorneOut(_) => Step::BorneOut,
            Passed::Offered { .. } => Step::Offered,
        }
    }
}

impl Stopped {
    /// The name of the rule that stopped the reading, the same wherever it decides.
    pub fn rule(&self) -> &'static str {
        match self {
            Stopped::Unsuggested(_) => "chord.suggested",
            Stopped::Unnamed => "function.vocabulary",
            Stopped::KeptOut(why) => why.rule(),
            Stopped::Dropped(why, _) => why.rule(),
            Stopped::OverAnotherBass(_) => "pool.another_bass",
            Stopped::NotGiven => "pool.not_given",
            Stopped::NotOffered(why) => why.rule(),
        }
    }
}

impl Considered {
    pub fn is_offered(&self) -> bool {
        self.stopped.is_none()
    }

    /// Whether some interpretation held after slice `at`, the moment's, gives the moment the reading's chord in its key, or
    /// an offer names it.
    pub fn was_held(&self, at: usize) -> bool {
        self.stopped.as_ref().is_none_or(|stop| stop.step > Step::Survives || stop.slice > at)
    }
}

/// Returns every reading considered for the moment heard: those offered, in their order, then the others, those that went
/// furthest first. The readings `asked` about are among them whatever step stopped them. The search must have recorded its
/// decisions (`Config::record_decisions`).
pub fn considered(heard: &Heard, rules: &RuleSet, config: &OfferConfig, asked: &[Label]) -> Vec<Considered> {
    let pool = OfferPool::for_offers(heard, config);
    let offering = pool.as_deref().map(|pool| offering(heard, pool, config));
    let paths = paths(heard, rules);
    let mut rows: Vec<Considered> =
        offering.iter().flat_map(|offering| offered((heard, config), offering, &paths)).collect();
    if let Some((pool, offering)) = pool.as_deref().zip(offering.as_ref()) {
        rows.extend(not_listed(heard, offering, &paths));
        add_not_borne_out(heard, (pool, offering), &paths, &mut rows);
    }
    for path in &paths {
        let is_told = rows.iter().any(|row| {
            row.reading == path.reading || same_chord(&row.reading, &path.reading) && row.through.is_none()
        });
        if !is_told {
            let stopped = path.stopped.clone().unwrap_or(not_given(heard));
            rows.push(row_of(path, path.reading, vec![], Some(stopped)));
        }
    }
    for reading in asked {
        if !rows.iter().any(|row| row.reading == *reading) {
            let row = asked_about(heard, rules, (&paths, &rows), *reading);
            rows.push(row);
        }
    }
    let offered = rows.iter().filter(|row| row.is_offered()).count();
    rows[offered..]
        .sort_by_key(|row| std::cmp::Reverse(row.stopped.as_ref().map(|stop| (stop.step, stop.slice))));
    rows
}

/// A row for a reading whose chord in its key took `path`, with what the steps after it decided.
fn row_of(path: &Path, reading: Label, after: Vec<Passed>, stopped: Option<Stop>) -> Considered {
    Considered { reading, passed: path.passed.iter().cloned().chain(after).collect(), stopped, through: None }
}

/// Returns the readings offered, in their order.
fn offered((heard, config): (&Heard, &OfferConfig), offering: &Offering, paths: &[Path]) -> Vec<Considered> {
    let given: Vec<Given> = offering.offered.iter().map(|(given, _)| given.clone()).collect();
    let labels: Vec<Label> = given.iter().map(Given::label).collect();
    let _ordering = crate::engine::unscored::ordering();
    let moment = Moment::of(heard, config);
    let row =
        |(((given, affordable), group), preferred): ((&(Given, Affordable), usize), Option<Because>)| {
            let (rank, why, more) = (group + 1, given.why(), affordable.more);
            let leads_to = moment.keys.cadence_ahead(&given.label());
            let kept_by = moment.keys.kept_by(&given.label());
            let passed =
                Passed::Offered { rank, why, more, preferred, leads_to: leads_to.map(Box::new), kept_by };
            given_row(heard, given, paths, (Some(passed), None))
        };
    let ranked = offering.offered.iter().zip(tied_groups(heard, &labels, config));
    ranked.zip(preferred(heard, &given, config)).map(row).collect()
}

/// Returns the readings left out beside the others of the list, each with the reason.
fn not_listed(heard: &Heard, offering: &Offering, paths: &[Path]) -> Vec<Considered> {
    let row = |(given, why): &(Given, NotOffered)| {
        let why = Stopped::NotOffered(why.clone());
        let stop = Stop { step: Step::Offered, slice: heard.now(), why };
        given_row(heard, given, paths, (None, Some(stop)))
    };
    offering.not_listed.iter().map(row).collect()
}

/// A row for a reading that the states held give: along the path of its own chord in its key where a state holds it, or else
/// through the reading that a state gives the moment.
fn given_row(
    heard: &Heard,
    given: &Given,
    paths: &[Path],
    (offered, stopped): (Option<Passed>, Option<Stop>),
) -> Considered {
    let reading = given.label();
    let through = match given.why() {
        LetIn::Answer { reading, .. } => Some(reading),
        LetIn::Held(Offered::InKeyHeld(..) | Offered::GoesOnAs(..)) => {
            heard.reading_at(given.first(), heard.now())
        }
        LetIn::Held(_) => None,
    };
    let borne_out = match given.why() {
        LetIn::Held(why) => Some(Passed::BorneOut(why)),
        LetIn::Answer { .. } => None,
    };
    let after = borne_out.into_iter().chain(offered).collect();
    let path = paths.iter().find(|path| same_chord(&path.reading, &reading));
    match path.filter(|_| through.is_none()) {
        Some(path) => row_of(path, reading, after, stopped),
        None => Considered { reading, passed: after, stopped, through },
    }
}

/// Adds the readings that the hypotheses of the pool give and the offering leaves out before it weighs their cost, each with
/// the reason of the hypothesis from which it passed the most tests.
fn add_not_borne_out(
    heard: &Heard,
    (pool, offering): (&OfferPool, &Offering),
    paths: &[Path],
    rows: &mut Vec<Considered>,
) {
    let by_pool = pool.left_out().iter().map(|((_, label), why)| (*label, NotOffered::Pool(*why)));
    let lacking =
        offering.lacking.iter().map(|((_, label), member)| (*label, NotOffered::LacksMember(*member)));
    let mut left_out: Vec<(Label, NotOffered)> = Vec::new();
    for (label, why) in by_pool.chain(lacking) {
        match left_out.iter_mut().find(|(other, _)| *other == label) {
            Some((_, known)) if known.tests_passed() < why.tests_passed() => *known = why,
            Some(_) => {}
            None => left_out.push((label, why)),
        }
    }
    for (label, why) in left_out {
        if rows.iter().any(|row| row.reading == label) {
            continue;
        }
        let stop = Stop { step: Step::BorneOut, slice: heard.now(), why: Stopped::NotOffered(why) };
        let path = paths.iter().find(|path| same_chord(&path.reading, &label));
        rows.push(match path {
            Some(path) => row_of(path, label, vec![], Some(stop)),
            None => Considered { reading: label, passed: vec![], stopped: Some(stop), through: None },
        });
    }
}

fn not_given(heard: &Heard) -> Stop {
    Stop { step: Step::BorneOut, slice: heard.now(), why: Stopped::NotGiven }
}

/// A row for a reading asked about that no other row holds: its chord in its key over another bass, or a chord or name that
/// no step considered at the moment.
fn asked_about(
    heard: &Heard,
    rules: &RuleSet,
    (paths, rows): (&[Path], &[Considered]),
    reading: Label,
) -> Considered {
    if let Some(path) = paths.iter().find(|path| same_chord(&path.reading, &reading)) {
        let others: Vec<Label> =
            rows.iter().filter(|row| same_chord(&row.reading, &reading)).map(|row| row.reading).collect();
        let over_another = || match others.is_empty() {
            true => not_given(heard),
            false => Stop { why: Stopped::OverAnotherBass(others), ..not_given(heard) },
        };
        return row_of(path, reading, vec![], Some(path.stopped.clone().unwrap_or_else(over_another)));
    }
    let decisions = heard.decisions(heard.now());
    let suggested = decisions.suggested.iter().find(|(chord, _)| *chord == reading.chord());
    let (passed, step, why) = match suggested {
        None => {
            let missed = rules.chord.unproposed(heard.slices(), heard.now(), reading.chord());
            (vec![], Step::Suggested, Stopped::Unsuggested(missed))
        }
        Some((_, by)) => {
            let is_it = |r: &crate::engine::model::Reading| {
                (r.chord, r.function.key, r.function.tonicized)
                    == (reading.chord(), reading.key, reading.tonicized)
            };
            let unentered = decisions.unentered.iter().find(|(reading, _)| is_it(reading));
            let why =
                unentered.map_or(Stopped::Unnamed, |(_, why)| Stopped::KeptOut(KeptOut::NotAdmitted(*why)));
            (vec![Passed::Suggested { by: rules.chord.ids_of(*by), since: None }], Step::LetIn, why)
        }
    };
    let stopped = Some(Stop { step, slice: heard.now(), why });
    Considered { reading, passed, stopped, through: None }
}
