//! What a reading costs to believe, by which the readings chosen for a moment are shortened to those that can compete
//! with the best (docs/design/listener-state.md, "The readings too costly to offer").
//!
//! The cost adds up what a reading asks the listener to accept without support from the notes: notes its chord does not
//! explain, a key that makes the music heard less likely, and a chord far from the tonic of its key. Each amount is the
//! natural logarithm of a probability, so that adding them multiplies the probabilities. A reading that costs more than
//! the cheapest one by more than a change of key is not offered. The cheapest always is.
//!
//! The costs are computed only once the search is over and its readings are chosen and put in order. They have no part in
//! what the search holds: a reading removed at one moment can still be the past of a reading offered later.

use super::against::{Against, Reason as AgainstBy};
pub use super::chords::Distance;
use super::chords::{self, STEP};
use super::spans::{Judged, Span, Spans};
use super::{KEYS, KeyFits, KeyTerms, Moment, Standing, chord_tones, chord_window, key_index};
use crate::engine::decision::{Decided, Reason, fails};
use crate::engine::rule::Citation;
use crate::heard::Heard;
use crate::pitch::{Tpc, pitch_class, tpc_from_name};
use crate::rules::grounds::HeardNote;
use crate::rules::sources::{
    ALDWELL_SCHACHTER_CADWALLADER_2019, BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023,
    KRUMHANSL_1990, TEMPERLEY_2001, TEMPERLEY_2007,
};
use crate::score::slicing::Slice;
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;

/// The test that removes a reading, with its sources.
pub struct Removal {
    pub id: &'static str,
    pub summary: &'static str,
    pub citations: &'static [Citation],
    /// What measured its worth.
    pub provenance: &'static str,
}

pub const TOO_COSTLY: Removal = Removal {
    id: "offers.too_costly",
    summary: "Leaves out a reading that costs more to believe than the cheapest one of the moment by more than one change of \
              key. The cost adds up three things. Notes: ln 12 for each note of the moment's beat that counts as outside the \
              chord (order.chord_tones), and again for each note struck outside the chord and each member not heard, beyond \
              those of the best chord offered, over whichever of the part of the beat, the beat, the half bar and the bar \
              suits the chord best. Key: how much less likely the reading's key makes the music than the best key offered, \
              over the passage heard (order.key_fit) or over the moment's segment and its two neighbours, whichever suits \
              the key better; nothing where a reading names the chord of the cheapest reading in another key that stays open: \
              the main key, which best accounts for how the piece opens, the key the music last closed in, or the parallel \
              major where the passage's best key is minor. Role: ln 3 for each step the chord lies from the tonic of its key (order.key_fit). A \
              change of key costs ln(.998 / (.002/23)) = 9.35. The cheapest reading always stays.",
    citations: &[
        Citation {
            source: TEMPERLEY_2001,
            locator: "pp. 207–208 (Jackendoff's listener keeps several analyses and drops those that fall below a \"threshold \
                      of plausibility\"); p. 219 (a moment is ambiguous where \"one or more analyses may be roughly equal in \
                      score\"); p. 328 (\"a search for a parsimonious encoding\")",
        },
        Citation {
            source: TEMPERLEY_2007,
            locator: "pp. 83–90 (the key model and the price of a change of key); pp. 97–98 (\"there is generally one main or \
                      'top-level' key, with secondary key sections within it\", and smaller ones within those, often \
                      \"labeled only as tonicizations\", which the model leaves out); p. 90 (\"what is considered a \
                      modulation by one analyst might be considered a mere 'tonicization' by another\")",
        },
        Citation {
            source: CAPLIN_2024,
            locator: "p. 591 (\"A tonicized region does not receive cadential confirmation\")",
        },
        Citation {
            source: ALDWELL_SCHACHTER_CADWALLADER_2019,
            locator: "p. 246 (tonicization and modulation \"overlap to a considerable extent; we cannot precisely determine \
                      where one stops and the other begins\"); p. 252 (\"If V has not been tonicized for long, the listener \
                      still feels the strong pull of the main tonic\")",
        },
        Citation {
            source: KOSTKA_PAYNE_ALMEN_2023,
            locator: "p. 300 (\"Because parallel keys share the same tonic, we do not use the term modulation when talking \
                      about movement from one key to its parallel\"); p. 362 (the minor tonic triad \"more often in longer \
                      passages in the parallel minor\")",
        },
        Citation {
            source: BURSTEIN_STRAUS_2016,
            locator: "p. 331 (a passing chord labelled or left inside the chord around it, so that no one span decides); \
                      p. 400 (mixture may last \"as much as an entire section\")",
        },
        Citation {
            source: KRUMHANSL_1990,
            locator: "p. 56 (the dominant's root as the third overtone of the tonic); p. 105 (a key judged over a measure \
                      with those before and after it)",
        },
    ],
    provenance: "measured by the bench against main dc38b350 on tune, 975 pieces: 3.39 doubtful readings a moment against 7.65, an \
                 acceptable whole reading at 91.47% of the music against 92.12%, the reading two experts share at 83.80% \
                 against 84.14%, and both keys where two experts differ at 80.4% against 84.3%; in a blind sample of 20 places, \
                 two judges each, the readings left out were wrong in 34 of 40 verdicts and less usual in 6, and those kept \
                 beside them wrong in 14",
};

/// What an unexplained note costs: it has to be named by itself, as one of the twelve pitch classes.
pub const NOTE: f64 = 12.0;

/// What a reading costs to believe. Differences are taken from the best of the readings compared.
#[derive(Clone, Debug, PartialEq)]
pub struct Cost {
    /// What counts as notes of the moment's beat outside the chord, from the list by which `LEAST_COST` puts the readings in order
    /// (`Standing::tones_against`). Here a note that steps on costs as much as any other.
    pub on_beat: Vec<Against>,
    pub over_span: Unexplained,
    pub key: KeyCost,
    /// How many steps the chord lies from the tonic of its key.
    pub steps: u32,
}

/// The notes that a chord leaves unexplained over the span that suits it best.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Unexplained {
    /// How many more than the best chord.
    pub more: usize,
    /// How many the best chord leaves there.
    pub fewest: usize,
    /// The reading whose chord leaves the fewest there, the first of those that do.
    pub best: Label,
    pub span: &'static str,
}

/// How much less likely a key makes the music than the best key of the readings compared.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeyCost {
    /// The difference of natural logarithms.
    pub amount: f64,
    pub likeliest: Key,
    /// The music over which it suits the key better to be compared.
    pub over: Stretch,
    /// Why the key counts nothing against the reading, though it suits the music less well (`name_in_open_keys`).
    pub waived: Option<StaysOpen>,
}

/// The music over which keys are compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stretch {
    /// The passage heard, up to the report point.
    Passage,
    /// The moment's segment with its two neighbours.
    Around,
}

impl Cost {
    /// How many notes the chord leaves unexplained, on the beat and over the span that suits it best.
    pub fn unexplained(&self) -> usize {
        self.on_beat.iter().map(|against| against.times).sum::<f64>() as usize + self.over_span.more
    }

    pub fn total(&self) -> f64 {
        NOTE.ln() * self.unexplained() as f64 + self.key.amount + STEP.ln() * f64::from(self.steps)
    }
}

/// How much more than the cheapest reading one may cost and still be offered: a change of key in the key model.
pub fn margin() -> f64 {
    -KeyTerms::change()
}

/// What each reading costs to believe at the moment heard, compared with the others given.
pub fn costs(moment: &Moment, labels: &[Label]) -> Vec<Cost> {
    let mut costs = costs_without_waiving(moment, labels);
    name_in_open_keys(&moment.keys, labels, &mut costs);
    costs
}

/// What `costs` gives before the keys that stay open are taken into account.
fn costs_without_waiving(moment: &Moment, labels: &[Label]) -> Vec<Cost> {
    crate::engine::unscored::touched("cost of a reading");
    let standings: Vec<Standing> = labels.iter().map(|label| chord_tones(&moment.notes, label)).collect();
    let chords: Vec<Judged> =
        labels.iter().zip(&standings).map(|(label, standing)| Judged::of(label, standing)).collect();
    let spans = span_costs(&moment.spans, labels, &chords);
    let keys = key_costs(&moment.keys, labels);
    let cost = |(((label, standing), key), over_span): (((&Label, &Standing), _), _)| Cost {
        on_beat: on_beat(standing),
        over_span,
        key,
        steps: moment.keys.steps_of(label),
    };
    labels.iter().zip(&standings).zip(keys).zip(spans).map(cost).collect()
}

fn on_beat(standing: &Standing) -> Vec<Against> {
    standing.tones_against(NOTE).into_iter().filter(|against| against.times > 0.0).collect()
}

/// What tells of a new name for the chord of a reading kept that it will cost too much beside those (`by_cost`), whichever other new
/// names there turn out to be. To look for what would give the chord such a name is then in vain.
pub struct Limit<'m> {
    moment: &'m Moment,
    /// How well the best key of the readings kept fits the passage, and the music around the moment.
    passage: f64,
    around: f64,
    /// By how much a new name in another key could raise either.
    rise: f64,
    /// By span, how many notes the best chord of the readings kept leaves unexplained.
    fewest: Vec<usize>,
    /// What the cheapest of the readings kept costs at most, before `rise`.
    least: f64,
    /// Whether a new name may explain more notes than any of the readings kept (`as_dominant`). The costs of all are then others.
    may_explain_more: bool,
}

/// The chord of a reading as the dominant of a key. Where a sixth takes the place of the fifth of a chord, or comes in for it, the key
/// decides whether the fifth counts as missing (`chord_tones`), and no name of the chord lets it explain more notes than this one.
pub(super) fn as_dominant(label: &Label) -> Label {
    Label::new(Key::new(label.root - 1, Mode::Major), None, label.chord(), label.bass())
}

impl<'m> Limit<'m> {
    pub fn of(moment: &'m Moment, kept: &[Label]) -> Limit<'m> {
        let judged = |label: &Label| Judged::of(label, &chord_tones(&moment.notes, label));
        let chords: Vec<Judged> = kept.iter().map(judged).collect();
        let renamed: Vec<Judged> = kept.iter().map(|label| judged(&as_dominant(label))).collect();
        let fewest_of = |chords: &[Judged], span: &Span| {
            chords.iter().map(|chord| chord.unexplained(span)).min().unwrap_or(0)
        };
        let fewest = |span: &Span| fewest_of(&chords, span);
        let best = |fits: &[f64]| fits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let of_kept =
            |fits: &[f64; KEYS]| best(&kept.iter().map(|label| fits[index(label)]).collect::<Vec<_>>());
        let KeyFits { fits, around, .. } = &moment.keys;
        let (passage, beside) = (of_kept(fits), of_kept(around));
        let costs = costs_without_waiving(moment, kept);
        Limit {
            moment,
            passage,
            around: beside,
            rise: (best(fits) - passage).max(best(around) - beside),
            fewest: moment.spans.iter().map(fewest).collect(),
            least: costs.iter().map(Cost::total).fold(f64::INFINITY, f64::min),
            may_explain_more: moment.spans.iter().any(|span| fewest_of(&renamed, span) < fewest(span)),
        }
    }

    /// Whether the reading costs too much beside those kept, and is worse than some of them in each thing by which readings are
    /// compared, so that to leave it out changes nothing for the others.
    pub fn is_beyond(&self, label: &Label) -> bool {
        let Moment { notes, spans, keys, .. } = self.moment;
        let (fit, around) = (keys.fits[index(label)], keys.around[index(label)]);
        if self.may_explain_more
            || fit > self.passage
            || around > self.around
            || stays_open(keys, label, self.passage).is_some()
        {
            return false;
        }
        let standing = chord_tones(notes, label);
        let chord = Judged::of(label, &standing);
        let more =
            spans.iter().zip(&self.fewest).map(|(span, &fewest)| chord.unexplained(span).checked_sub(fewest));
        let Some(more) = more.collect::<Option<Vec<usize>>>().and_then(|more| more.into_iter().min()) else {
            return false;
        };
        let (amount, over) = ((self.passage - fit).min(self.around - around), Stretch::Passage);
        let cost = Cost {
            on_beat: on_beat(&standing),
            over_span: Unexplained { more, fewest: 0, best: *label, span: "" },
            key: KeyCost { amount, likeliest: label.key, over, waived: None },
            steps: keys.steps_of(label),
        };
        let more = cost.total() - self.least - self.rise;
        fails(more >= margin() + 1e-6, || TooCostly { more }).is_err()
    }
}

/// What `costs` gives, where the first `count` readings name chords from a home key that is heard to go on beneath the key visited
/// (`offered::from_home`). That key costs them nothing.
pub fn costs_from_home(moment: &Moment, labels: &[Label], count: usize) -> Vec<Cost> {
    let mut costs = costs(moment, labels);
    for cost in costs[..count].iter_mut().filter(|cost| cost.key.amount > 0.0) {
        cost.key.waived = Some(StaysOpen::GoesOnBeneath);
        cost.key.amount = 0.0;
    }
    costs
}

/// Takes away the cost of the key where a reading names the chord of the cheapest reading in a key that stays open beside
/// the cheapest one's (`stays_open`): which key names a chord, the one visited or the one around it, is then for the listener
/// to decide.
fn name_in_open_keys(keys: &KeyFits, labels: &[Label], costs: &mut [Cost]) {
    let least = costs.iter().map(Cost::total).fold(f64::INFINITY, f64::min);
    let cheapest: Vec<_> = labels
        .iter()
        .zip(&*costs)
        .filter(|(_, cost)| cost.total() - least < 1e-9)
        .map(|(label, _)| chords::identity(label.chord()))
        .collect();
    let passage = best_over_passage(keys, labels);
    for (label, cost) in labels.iter().zip(costs) {
        let open = stays_open(keys, label, passage);
        if open.is_some() && cheapest.contains(&chords::identity(label.chord())) {
            cost.key.waived = open.filter(|_| cost.key.amount > 0.0);
            cost.key.amount = 0.0;
        }
    }
}

/// Why a key stays open whatever key the music visits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaysOpen {
    MainKey,
    LastClose,
    ParallelMajor,
    /// The music left it for this key and comes back to it (`offered::from_home`).
    GoesOnBeneath,
}

/// Why a reading's key stays open whatever key the music visits, if it does: it is the main key or the key last closed in, within
/// which the keys visited since may be heard as tonicized, or the parallel major where the best key of the passage, which fits it
/// as `passage` says, is minor, which may be heard as the major with borrowed chords.
fn stays_open(keys: &KeyFits, label: &Label, passage: f64) -> Option<StaysOpen> {
    let key = index(label);
    let is_borrowing = label.key.mode == Mode::Major && keys.fits[key ^ 1] >= passage;
    match () {
        _ if key == keys.main => Some(StaysOpen::MainKey),
        _ if Some(key) == keys.closed_in => Some(StaysOpen::LastClose),
        _ if is_borrowing => Some(StaysOpen::ParallelMajor),
        _ => None,
    }
}

fn best_over_passage(keys: &KeyFits, labels: &[Label]) -> f64 {
    labels.iter().map(|label| keys.fits[index(label)]).fold(f64::NEG_INFINITY, f64::max)
}

/// How well a reading's key explains the music, beside the keys of the readings compared.
#[derive(Clone, Copy, Debug)]
pub struct KeyStanding {
    /// How much less likely the key makes the passage heard than the likeliest of those keys, as a difference of natural
    /// logarithms.
    pub short_of_best: f64,
    /// How likely it makes the moment's segment and its two neighbours.
    pub around: f64,
    pub stays_open: Option<StaysOpen>,
}

/// How well the key of each reading explains the music.
pub fn key_standings(moment: &Moment, labels: &[Label]) -> Vec<KeyStanding> {
    let keys = &moment.keys;
    let best = best_over_passage(keys, labels);
    let standing = |label: &Label| KeyStanding {
        short_of_best: best - keys.fits[index(label)],
        around: keys.around[index(label)],
        stays_open: stays_open(keys, label, best),
    };
    labels.iter().map(standing).collect()
}

/// How many notes each reading's chord leaves unexplained over the part of the beat in which the moment falls.
pub fn unexplained_in_part(moment: &Moment, labels: &[Label]) -> Vec<usize> {
    let judged = |label: &Label| Judged::of(label, &chord_tones(&moment.notes, label));
    labels.iter().map(|label| judged(label).unexplained(moment.spans.part())).collect()
}

fn index(label: &Label) -> usize {
    key_index(pitch_class(label.key.tonic), label.key.mode)
}

/// For each reading, how much less likely its key makes the music than the best key among the readings, over the passage or
/// over the moment's segment with its neighbours, whichever suits the key better.
fn key_costs(keys: &KeyFits, labels: &[Label]) -> Vec<KeyCost> {
    let best = |fits: &[f64; KEYS]| {
        let fits = labels.iter().map(|label| (label.key, fits[index(label)]));
        fits.reduce(|best, other| if other.1 > best.1 { other } else { best })
    };
    let (Some(passage), Some(around)) = (best(&keys.fits), best(&keys.around)) else { return vec![] };
    let cost = |key: usize| {
        let (over_passage, over_around) = (passage.1 - keys.fits[key], around.1 - keys.around[key]);
        match over_passage <= over_around {
            true => {
                KeyCost { amount: over_passage, likeliest: passage.0, over: Stretch::Passage, waived: None }
            }
            false => {
                KeyCost { amount: over_around, likeliest: around.0, over: Stretch::Around, waived: None }
            }
        }
    };
    labels.iter().map(|label| cost(index(label))).collect()
}

/// For each reading, how many more notes its chord leaves unexplained than the best chord among the readings, over the unit
/// round the moment where it does best: a passing chord may be labelled or left
/// inside the chord around it, so no one span decides.
fn span_costs(spans: &Spans, labels: &[Label], chords: &[Judged]) -> Vec<Unexplained> {
    let none_yet = |&best: &Label| Unexplained { more: usize::MAX, fewest: 0, best, span: "" };
    let mut least: Vec<Unexplained> = labels.iter().map(none_yet).collect();
    for span in spans.iter() {
        let unexplained: Vec<usize> = chords.iter().map(|chord| chord.unexplained(span)).collect();
        let Some((fewest, &best)) = unexplained.iter().copied().zip(labels).min_by_key(|(count, _)| *count)
        else {
            break;
        };
        for (least, count) in least.iter_mut().zip(unexplained) {
            if count - fewest < least.more {
                *least = Unexplained { more: count - fewest, fewest, best, span: span.name };
            }
        }
    }
    least
}

/// How many notes a chord leaves unexplained over the span named round the moment, where no note stands for a member of it: for the
/// check of the notes that `What::OverSpan` names.
pub fn unexplained_over(span: &str, chord: &Label, (slices, now): (&[Slice], usize)) -> usize {
    let spans = Spans::of(slices, now);
    let judged = Judged::of(chord, &Standing::default());
    spans.iter().find(|other| other.name == span).map_or(0, |span| judged.unexplained(span))
}

/// Why a reading is offered beside the cheapest: it costs this much more, within one change of key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affordable {
    pub more: f64,
}

/// Why a reading is not offered beside the cheapest: it costs this much more, a change of key or beyond.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TooCostly {
    pub more: f64,
}

impl Reason for TooCostly {
    fn rule(&self) -> &'static str {
        TOO_COSTLY.id
    }
}

/// Readings with what each costs, decided by whether they can compete with the cheapest.
pub type ByCost<T> = Decided<(T, Cost), Affordable, TooCostly>;

/// Decides which readings can compete with the cheapest of those for which `sets_limit` holds, or of all where it holds for none: those
/// that cost at most a change of key more.
pub fn by_cost<T>(readings: Vec<T>, costs: Vec<Cost>, sets_limit: impl Fn(&T) -> bool) -> ByCost<T> {
    let least_of = |is_of: &dyn Fn(&T) -> bool| {
        let of = readings.iter().zip(&costs).filter(|(reading, _)| is_of(reading));
        of.map(|(_, cost)| cost.total()).min_by(f64::total_cmp)
    };
    let least = least_of(&sets_limit).or_else(|| least_of(&|_| true)).unwrap_or(f64::INFINITY);
    Decided::each(readings.into_iter().zip(costs), |(_, cost)| {
        let more = (cost.total() - least).max(0.0);
        fails(more >= margin(), || TooCostly { more })?;
        Ok(Affordable { more })
    })
}

/// What keeps a reading off the list beside the cheapest: all that each of the two costs, thing by thing.
#[derive(Clone, Debug, PartialEq)]
pub struct CostsMore {
    /// How much more the reading costs than the cheapest.
    pub more: f64,
    /// The first of the cheapest.
    pub cheapest: Label,
    /// What the reading costs, which adds up to its `Cost::total`.
    pub against: Vec<Item>,
    /// What the cheapest costs, likewise.
    pub against_cheapest: Vec<Item>,
    /// Why the cheapest one's key counts nothing against it, though it suits the music less well than another.
    pub cheapest_waived: Option<StaysOpen>,
}

/// What a chord leaves unexplained over a stretch.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LeftOver {
    /// The notes outside it that sound as the stretch begins or are struck later, one of each pitch class for every slice.
    pub outside: Vec<HeardNote>,
    /// Its members that do not sound.
    pub missing: Vec<Tpc>,
    /// The notes of the beat that count as the member given, which they move on to.
    pub stand_ins: Vec<(Tpc, Tpc)>,
}

impl LeftOver {
    pub fn count(&self) -> usize {
        self.outside.len() + self.missing.len()
    }
}

/// One thing that a reading costs.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub what: What,
    pub amount: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// Something that counts as notes outside the chord on the beat, or on the part of it or the bar with a chord of its own
    /// (`chord_window`): the notes, each where it is first heard there. A chord that lacks members has those instead. `within`
    /// gives the first and last slice of that stretch.
    OnBeat { about: AgainstBy, notes: Vec<HeardNote>, missing: Vec<Tpc>, within: (usize, usize) },
    /// More notes left unexplained over a span than by the chord that leaves the fewest: the notes outside the chord, each time
    /// one is struck, and its members that do not sound. `within` gives the first and last slice of the span, and `best` the
    /// reading whose chord leaves the fewest, with those, unless it leaves none.
    OverSpan { span: &'static str, within: (usize, usize), left: LeftOver, best: Option<(Label, LeftOver)> },
    /// A key less likely than the likeliest of the readings compared.
    Key { likeliest: Key, over: Stretch },
    /// How far the chord lies from the tonic of its key, in steps, and by what.
    Steps(u32, Distance),
}

/// Returns the readings that cost too much, each with why, against the first of the cheapest.
pub fn reasons<'d, T>(
    (heard, moment): (&Heard, &Moment),
    decided: &'d ByCost<T>,
    label: impl Fn(&T) -> Label,
    sets_limit: impl Fn(&T) -> bool,
) -> Vec<(&'d T, CostsMore)> {
    let kept = || decided.kept.iter().map(|((reading, cost), _)| (reading, cost));
    let cheapest = |a: &(&T, &Cost), b: &(&T, &Cost)| a.1.total().total_cmp(&b.1.total());
    let of_limit = kept().filter(|(reading, _)| sets_limit(reading)).min_by(cheapest);
    let Some((cheapest, least)) = of_limit.or_else(|| kept().min_by(cheapest)) else {
        return vec![];
    };
    let cheapest = label(cheapest);
    let items = |label: &Label, cost: &Cost| items((heard, moment), label, cost);
    let against_cheapest = items(&cheapest, least);
    let reason = |((reading, cost), TooCostly { more }): &'d ((T, Cost), TooCostly)| {
        let against = items(&label(reading), cost);
        let against_cheapest = against_cheapest.clone();
        let cheapest_waived = least.key.waived;
        (reading, CostsMore { more: *more, cheapest, against, against_cheapest, cheapest_waived })
    };
    decided.left_out.iter().map(reason).collect()
}

/// Lists what a reading costs, with the notes found.
fn items((heard, moment): (&Heard, &Moment), label: &Label, cost: &Cost) -> Vec<Item> {
    let (slices, chord) = (heard.slices(), label.chord());
    let (onset, end) = chord_window(slices, heard.now()).0.window();
    let first = |name: &String| tpc_from_name(name).and_then(|tpc| HeardNote::first(slices, onset..end, tpc));
    let sounds = |member: Tpc| {
        slices[onset..end]
            .iter()
            .flat_map(|slice| &slice.notes)
            .any(|note| pitch_class(note.tpc) == pitch_class(member))
    };
    let on_beat = |against: &Against| {
        let notes = against.notes.iter().filter_map(first).collect();
        let is_incomplete = against.about == AgainstBy::Incomplete;
        let missing = chord.members().filter(|&member| is_incomplete && !sounds(member)).collect();
        Item {
            what: What::OnBeat { about: against.about, notes, missing, within: (onset, end - 1) },
            amount: against.amount,
        }
    };
    let mut items: Vec<Item> = cost.on_beat.iter().map(on_beat).collect();
    let left_over = |label: &Label, span: &Span| {
        let standing = chord_tones(&moment.notes, label);
        let (outside, missing) = Judged::of(label, &standing).left_unexplained(span, label.chord(), slices);
        let named = |name: &String| tpc_from_name(name);
        let stand_ins = standing.stands_for.iter();
        let stand_ins = stand_ins.filter_map(|by| Some((named(&by.note)?, named(&by.member)?))).collect();
        LeftOver { outside, missing, stand_ins }
    };
    if let Some(span) = moment.spans.iter().find(|span| span.name == cost.over_span.span) {
        let left = left_over(label, span);
        let Unexplained { more, fewest, best, span: name } = cost.over_span;
        debug_assert_eq!(left.count(), more + fewest);
        let best = (fewest > 0).then(|| (best, left_over(&best, span)));
        let within = span.within();
        let what = What::OverSpan { span: name, within, left, best };
        items.push(Item { what, amount: NOTE.ln() * more as f64 });
    }
    let KeyCost { amount, likeliest, over, .. } = cost.key;
    items.push(Item { what: What::Key { likeliest, over }, amount });
    let steps = What::Steps(cost.steps, chords::distance(label));
    items.push(Item { what: steps, amount: STEP.ln() * f64::from(cost.steps) });
    items.retain(|item| item.amount > 0.0);
    items
}

/// Slices and readings for the tests of this module and of the ones beside it.
#[cfg(test)]
pub(super) mod testing {
    use crate::pitch::{Tpc, tpc_from_name};
    use crate::score::slicing::{Slice, SliceNote};
    use crate::theory::chord::{Chord, Quality};
    use crate::theory::key::{Key, Mode};
    use crate::theory::label::Label;

    fn tpc(name: &str) -> Tpc {
        tpc_from_name(name).expect("a note name")
    }

    /// Slices of a quarter note in 4/4, each sounding the notes given, all struck, the first in the bass.
    pub fn beats(chords: &[&[&str]]) -> Vec<Slice> {
        let slice = |(index, names): (usize, &&[&str])| {
            let note = |(voice, name): (usize, &&str)| SliceNote {
                tpc: tpc(name),
                midi: 48 + voice as i32,
                attacked: true,
                onset_level: 2,
                part: 0,
                voice: voice as u16,
                melody: false,
            };
            Slice {
                start: index as f64,
                duration: 1.0,
                notes: names.iter().enumerate().map(note).collect(),
                measure: index / 4,
                metric_level: [4, 2, 3, 2][index % 4],
                phrase: 0,
                key_signature: None,
                replaces_ending: None,
                crossed: vec![],
            }
        };
        chords.iter().enumerate().map(slice).collect()
    }

    pub fn reading(key: (&str, Mode), goal: Option<(&str, Mode)>, chord: (&str, Quality)) -> Label {
        let key_of = |(tonic, mode): (&str, Mode)| Key::new(tpc(tonic), mode);
        Label::new(key_of(key), goal.map(key_of), Chord::new(tpc(chord.0), chord.1), tpc(chord.0))
    }

    pub const C: (&str, Mode) = ("C", Mode::Major);
}

#[cfg(test)]
mod tests {
    use super::testing::{C, beats, reading};
    use super::*;
    use crate::engine::decision::switch;
    use crate::theory::chord::Quality;
    use crate::theory::key::Mode;

    const C_MAJOR: (&str, Quality) = ("C", Quality::Major);
    const G: (&str, Mode) = ("G", Mode::Major);
    const D: (&str, Mode) = ("D", Mode::Major);

    fn cost(on_beat: usize, over_span: usize, key: f64, steps: u32) -> Cost {
        let on_beat = vec![Against::counted(AgainstBy::Outside, on_beat as f64, NOTE)];
        let best = reading(C, None, C_MAJOR);
        let over_span = Unexplained { more: over_span, fewest: 0, best, span: "beat" };
        let key = KeyCost { amount: key, likeliest: best.key, over: Stretch::Passage, waived: None };
        Cost { on_beat, over_span, key, steps }
    }

    /// Four unexplained notes cost a little more than a change of key and three less, and the cheapest reading stays however
    /// much it costs.
    #[test]
    fn a_reading_may_cost_a_change_of_key_more_than_the_cheapest() {
        assert!((margin() - 9.348).abs() < 0.001);
        let kept = |costs: Vec<Cost>| {
            let places = (0..costs.len()).collect();
            by_cost(places, costs, |_| true)
                .kept
                .into_items()
                .into_iter()
                .map(|((place, _), _)| place)
                .collect()
        };
        let readings: Vec<usize> =
            kept(vec![cost(3, 3, 0.0, 2), cost(5, 4, 0.0, 2), cost(5, 5, 0.0, 2), cost(3, 3, 9.4, 2)]);
        assert_eq!(readings, [0, 1]);
        assert_eq!(kept(vec![cost(9, 9, 30.0, 5)]), [0]);
    }

    #[test]
    fn a_reading_that_sets_no_limit_leaves_no_other_out() {
        let kept = |sets_limit: fn(&&str) -> bool| {
            by_cost(vec!["cheap", "dear"], vec![cost(0, 0, 0.0, 0), cost(9, 9, 30.0, 5)], sets_limit)
                .kept
                .len()
        };
        assert_eq!(kept(|_| true), 1);
        assert_eq!(kept(|reading| *reading == "dear"), 2);
        assert_eq!(kept(|_| false), 1, "unless none does");
    }

    #[test]
    fn a_reading_left_out_for_its_cost_is_kept_with_that_rule_switched_off() {
        let decide =
            || by_cost(vec!["cheap", "dear"], vec![cost(0, 0, 0.0, 0), cost(9, 9, 30.0, 5)], |_| true);
        assert_eq!(decide().left_out.len(), 1);
        assert_eq!(switch::without(TOO_COSTLY.id, decide).kept.len(), 2);
    }

    /// A chord that passes within the half bar is explained over its own beat, and the chord around it over the half bar.
    #[test]
    fn a_chord_is_judged_over_the_span_where_it_does_best() {
        let c = ["C", "E", "G"];
        let slices = beats(&[&c, &["D", "F", "A"], &c, &c]);
        let labels = [("C", Quality::Major), ("D", Quality::Minor), ("B", Quality::Diminished)]
            .map(|chord| reading(C, None, chord));
        let chords = labels.map(|label| Judged::of(&label, &Standing::default()));
        let costs: Vec<usize> =
            span_costs(&Spans::of(&slices, 1), &labels, &chords).into_iter().map(|over| over.more).collect();
        assert_eq!(costs[..2], [0, 0]);
        assert!(costs[2] > 0);
    }

    /// The costs of readings that differ only in key, their chords all alike.
    fn key_costs_in(keys: &KeyFits, labels: &[Label]) -> Vec<f64> {
        let plain = key_costs(keys, labels);
        let mut costs: Vec<Cost> = plain.into_iter().map(|key| Cost { key, ..cost(0, 0, 0.0, 0) }).collect();
        name_in_open_keys(keys, labels, &mut costs);
        costs.into_iter().map(|cost| cost.key.amount).collect()
    }

    /// C major closes with G⁷–C, and the music goes on in G for bars: naming the chord in C, the main key and the key last
    /// closed in, still costs nothing, though the passage is far likelier in G. In D it costs, and so does another chord
    /// in C.
    #[test]
    fn a_chord_may_be_named_in_the_main_key_and_the_key_last_closed_in() {
        let (c, g7): (&[&str], &[&str]) = (&["C", "E", "G"], &["G", "B", "D", "F"]);
        let (g6, d7): (&[&str], &[&str]) = (&["B", "D", "G"], &["D", "F#", "A", "C"]);
        let slices = beats(&[[c, c, g7, g7, c, c, c, c].as_slice(), [g6, d7].repeat(12).as_slice()].concat());
        let keys = KeyFits::of_slices(&slices, slices.len() - 4, slices.len() - 1);
        let c_major = key_index(0, Mode::Major);
        assert_eq!((keys.main, keys.closed_in), (c_major, Some(c_major)));
        assert!(keys.fits[key_index(7, Mode::Major)] - keys.fits[c_major] > margin());
        let five = ("G", Quality::Major);
        let labels = [
            reading(G, None, five),
            reading(C, None, five),
            reading(D, None, five),
            reading(C, None, ("C", Quality::Major)),
        ];
        let mut whole: Vec<Cost> =
            key_costs(&keys, &labels).into_iter().map(|key| Cost { key, ..cost(0, 0, 0.0, 0) }).collect();
        name_in_open_keys(&keys, &labels, &mut whole);
        assert_eq!((whole[0].key.waived, whole[1].key.waived), (None, Some(StaysOpen::MainKey)));
        let costs = key_costs_in(&keys, &labels);
        assert_eq!(costs[..2], [0.0, 0.0]);
        assert!(costs[2] > 0.0 && costs[3] > 0.0);
    }

    /// C minor for bars, with no E natural: naming a chord in C major costs nothing beside C minor. C minor beside C major
    /// does cost.
    #[test]
    fn a_passage_in_minor_may_be_heard_in_the_parallel_major() {
        let g7: &[&str] = &["B", "D", "F", "G"];
        let (minor, major): (&[&str], &[&str]) = (&["Eb", "G", "C"], &["E", "G", "C"]);
        let opening: &[&str] = &["F", "A", "C"];
        let costs = |tonic: &[&'static str]| {
            let slices = beats(&[[opening; 8].as_slice(), [tonic, g7].repeat(8).as_slice()].concat());
            let keys = KeyFits::of_slices(&slices, 16, slices.len() - 1);
            let labels =
                [C, ("C", Mode::Minor)].map(|key| reading(key, None, ("G", Quality::DominantSeventh)));
            key_costs_in(&keys, &labels)
        };
        assert_eq!(costs(minor), [0.0, 0.0]);
        let in_major = costs(major);
        assert_eq!(in_major[0], 0.0);
        assert!(in_major[1] > 0.0);
    }

    /// V⁷/ii in C lies a step beyond ii, and a chord with a note outside the key farther than any of its own.
    #[test]
    fn a_reading_lies_as_far_from_the_tonic_as_its_chord() {
        let steps = |goal, chord| chords::steps_of(&reading(C, goal, chord));
        assert_eq!(steps(None, ("C", Quality::Major)), 0);
        assert_eq!(steps(None, ("G", Quality::DominantSeventh)), 1);
        assert_eq!(steps(Some(("D", Mode::Minor)), ("A", Quality::DominantSeventh)), 3);
        assert_eq!(steps(None, ("G", Quality::Minor)), 5);
    }

    /// V in G major over a C major triad: C, E and G lie outside its chord each time, and D, F♯ and A do not sound.
    #[test]
    fn the_notes_left_unexplained_are_those_counted() {
        let c = ["C", "E", "G"];
        let slices = beats(&[&c, &c]);
        let label = reading(G, None, ("D", Quality::Major));
        let spans = Spans::of(&slices, 0);
        let judged = Judged::of(&label, &Standing::default());
        for span in spans.iter() {
            let (outside, missing) = judged.left_unexplained(span, label.chord(), &slices);
            assert_eq!(outside.len() + missing.len(), judged.unexplained(span));
            assert_eq!(missing, label.chord().members().collect::<Vec<_>>());
        }
    }
}
