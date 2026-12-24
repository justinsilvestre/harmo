//! What the readings offered at each moment hear there: the cadences that arrive at the moment, and whether a phrase ends
//! there.
//!
//! A reading is offered from every hypothesis that holds it (see `offered::holders`), and each may have been come to by
//! many histories. Any of them may propose a perfect or imperfect cadence (see `offered::histories`), and the notes decide
//! whether it holds (`readers::cadence::borne_out`). The half and deceptive cadences, and the phrase endings, are those of
//! the history stored of the first hypothesis.

use crate::engine::fast_hash::FastHashMap;
use crate::engine::model::KeyHypothesisId;
use crate::heard::{Heard, lagged_slice};
use crate::offers::config::OfferConfig;
use crate::offers::offer::pool::OfferPool;
use crate::offers::offered::by_states::Given;
use crate::offers::offered::histories::Histories;
use crate::offers::offered::holders::offered_given;
use crate::readers::Finding;
use crate::readers::cadence::borne_out::{SETTLES, borne_out, tonic_reached};
use crate::readers::cadence::judgment::Judgment;
use crate::readers::cadence::reader::judgments_heard;
use crate::readers::cadence::{Cadence, CadenceKind};
use crate::readers::phrase::conditions::{HeardCadence, ends_at_cadence, ends_phrase_now, heard_cadences};
use crate::theory::label::Label;

/// What a reading offered at a moment hears at that moment.
#[derive(Clone, Debug)]
pub struct OfferedHearing {
    /// The first hypothesis that the reading is offered from.
    pub hypothesis: KeyHypothesisId,
    /// The reading offered.
    pub label: Label,
    /// The cadences arriving at the moment, each once, as the first history to hear it does.
    pub cadences: Vec<OfferedCadence>,
    /// Whether a phrase ends at the moment.
    pub ends_phrase: bool,
}

/// A cadence that a reading offered hears.
#[derive(Clone, Debug)]
pub struct OfferedCadence {
    pub cadence: Cadence,
    /// The judgment of the history that hears it. Its last chord may begin after the cadence arrives, where the tonic's bass is
    /// struck before the rest of its chord.
    pub judgment: Judgment,
}

/// An authentic cadence that some history hears and the notes do not bear out, with the condition that stopped it.
pub type NotBorneOut = (Cadence, Finding);

impl OfferedHearing {
    /// Returns every cadence that the reading hears arriving at the moment.
    pub fn cadences_now(&self) -> impl Iterator<Item = Cadence> + '_ {
        self.cadences.iter().map(|offered| offered.cadence)
    }

    fn add(&mut self, offered: &OfferedCadence) {
        if !self.cadences_now().any(|cadence| cadence == offered.cadence) {
            self.cadences.push(offered.clone());
        }
    }
}

/// Returns, for each moment, what each reading offered there hears at it, in the order the readings are offered. Each
/// moment is heard as given, usually two bars after it begins, and a cadence counts once the music `config.offer_lag`
/// quarter notes after its arrival has been heard.
pub fn hear_offered<'a>(
    moments: impl Iterator<Item = Heard<'a>>,
    config: &OfferConfig,
) -> Vec<Vec<OfferedHearing>> {
    let mut histories = Histories::new(config);
    moments.map(|heard| hear_moment(&heard, &mut histories, config)).collect()
}

/// Returns the authentic cadences that the histories of the readings offered at the moment hear arrive there and that are
/// left out, each once, with the reason.
pub fn left_out(heard: &Heard, config: &OfferConfig) -> Vec<NotBorneOut> {
    let given = given_at(heard, config);
    let mut histories = Histories::new(config);
    histories.go_on(heard.now(), given.iter().map(Given::label).collect());
    let mut found: Vec<NotBorneOut> = Vec::new();
    for judgment in given.iter().flat_map(Given::givers).flat_map(|giver| histories.authentic(heard, giver)) {
        let cadence = judgment.cadence();
        let decided = borne_out(heard.slices(), heard.now(), (cadence.kind, cadence.key));
        if let (Err(why), false) = (decided, found.iter().any(|(other, _)| *other == cadence)) {
            found.push((cadence, why));
        }
    }
    found
}

fn given_at(heard: &Heard, config: &OfferConfig) -> Vec<Given> {
    OfferPool::for_offers(heard, config).map_or(vec![], |pool| offered_given(heard, &pool, config))
}

fn hear_moment(heard: &Heard, histories: &mut Histories, config: &OfferConfig) -> Vec<OfferedHearing> {
    let given = given_at(heard, config);
    histories.go_on(heard.now(), given.iter().map(Given::label).collect());
    let mut hearings: Vec<OfferedHearing> =
        given.iter().map(|given| hear_stored(heard, (given.first(), given.label()), config)).collect();
    let _unscored = crate::engine::unscored::forbid(true);
    let mut found: FastHashMap<KeyHypothesisId, Vec<OfferedCadence>> = FastHashMap::default();
    for (hearing, given) in hearings.iter_mut().zip(&given) {
        for giver in given.givers() {
            let cadences =
                found.entry(giver).or_insert_with(|| borne_out_there(heard, histories, giver, config));
            let arriving = cadences.iter().filter(|offered| offered.cadence.slice == heard.now());
            arriving.for_each(|cadence| hearing.add(cadence));
        }
    }
    let later = arriving_under_later_chords(heard, histories, config);
    for hearing in &mut hearings {
        let key = hearing.label.key;
        later.iter().filter(|offered| offered.cadence.key == key).for_each(|offered| hearing.add(offered));
    }
    leave_out_superseded(&mut hearings);
    hearings
}

/// What the history stored of `hypothesis`, the first that the reading is offered from, hears at the moment: a half or
/// deceptive cadence, and whether a phrase ends.
fn hear_stored(
    heard: &Heard,
    (hypothesis, label): (KeyHypothesisId, Label),
    config: &OfferConfig,
) -> OfferedHearing {
    let judgments = judgments_heard(heard, hypothesis, config.offer_lag);
    let judgments: Vec<&Judgment> =
        judgments.iter().filter(|judgment| is_judged(heard, judgment.cadence().slice, config)).collect();
    let _unscored = crate::engine::unscored::forbid(true);
    let phrases: Vec<HeardCadence> = judgments.iter().flat_map(|judgment| heard_cadences(judgment)).collect();
    // A half cadence heard in place of an authentic cadence holds only where it ends a phrase.
    let ends_there = |alternative: &&Judgment| {
        let is_same = |c: &&HeardCadence| c.tonic.is_some() && c.cadence == alternative.cadence();
        phrases.iter().filter(is_same).any(|cadence| ends_at_cadence(heard, cadence))
    };
    let is_open = |judgment: &&Judgment| matches!(judgment.kind, CadenceKind::Half | CadenceKind::Deceptive);
    let alternatives = judgments.iter().flat_map(|judgment| &judgment.alternatives).filter(ends_there);
    let open = judgments.iter().copied().filter(is_open).chain(alternatives);
    let mut hearing = OfferedHearing {
        hypothesis,
        label,
        cadences: vec![],
        ends_phrase: ends_phrase_now(heard, hypothesis, &phrases),
    };
    open.filter(|judgment| judgment.cadence().slice == heard.now())
        .for_each(|judgment| hearing.add(&OfferedCadence::of(judgment.clone())));
    hearing
}

impl OfferedCadence {
    fn of(judgment: Judgment) -> OfferedCadence {
        OfferedCadence { cadence: judgment.cadence(), judgment }
    }
}

/// Whether the music heard reaches as far past slice `at` as a cadence there is judged on.
fn is_judged(heard: &Heard, at: usize, config: &OfferConfig) -> bool {
    heard.is_over() || heard.end() > heard.slices()[at].start + config.offer_lag + 1e-6
}

/// The authentic cadences that the histories of `hypothesis` hear begin their last chord at slice `heard.now()`, and that the
/// notes bear out, each at the slice where it arrives.
fn borne_out_there(
    heard: &Heard,
    histories: &mut Histories,
    hypothesis: KeyHypothesisId,
    config: &OfferConfig,
) -> Vec<OfferedCadence> {
    if !is_judged(heard, heard.now(), config) {
        return vec![];
    }
    let arrives = |judgment: Judgment| {
        let cadence = judgment.cadence();
        let slice = borne_out(heard.slices(), heard.now(), (cadence.kind, cadence.key)).ok()?;
        Some(OfferedCadence { cadence: Cadence { slice, ..cadence }, judgment })
    };
    histories.authentic(heard, hypothesis).into_iter().filter_map(arrives).collect()
}

/// The authentic cadences that arrive at the moment with the tonic's bass, while the rest of its chord comes up to two
/// quarter notes later, so that the histories begin it only there.
fn arriving_under_later_chords(
    heard: &Heard,
    histories: &mut Histories,
    config: &OfferConfig,
) -> Vec<OfferedCadence> {
    let (slices, now) = (heard.slices(), heard.now());
    let Some(tonic) = tonic_reached(slices, now) else { return vec![] };
    let last = lagged_slice(slices, now, SETTLES);
    let mut found = Vec::new();
    for at in now + 1..=last {
        let then = heard.when(at, config.settled_lag);
        let is_tonic = |giver: &KeyHypothesisId| then.segment(*giver).heard.chord.root == tonic;
        let givers =
            given_at(&then, config).iter().flat_map(Given::givers).filter(is_tonic).collect::<Vec<_>>();
        for giver in givers {
            let cadences = borne_out_there(&then, histories, giver, config);
            found.extend(cadences.into_iter().filter(|offered| offered.cadence.slice == now));
        }
    }
    found
}

/// Leaves out each imperfect cadence that arrives with a perfect one in the same key: once the melody has come to the
/// tonic, the cadence is perfect.
fn leave_out_superseded(hearings: &mut [OfferedHearing]) {
    let cadences = hearings.iter().flat_map(OfferedHearing::cadences_now);
    let perfect: Vec<_> = cadences.filter(|c| c.kind == CadenceKind::Pac).map(|c| c.key).collect();
    let is_superseded = |c: &Cadence| c.kind == CadenceKind::Iac && perfect.contains(&c.key);
    for hearing in hearings {
        hearing.cadences.retain(|offered| !is_superseded(&offered.cadence));
    }
}
