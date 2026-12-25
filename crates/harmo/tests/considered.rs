use crate::common::fixture_path;
use harmo::considered::{Considered, Step, Stopped, considered};
use harmo::engine::decision::Reason;
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::listener::trace::{self, Fate, Record, Target};
use harmo::engine::search::{Analysis, analyze};
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::offered_at;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use std::path::PathBuf;

const FIXTURES: [&str; 3] = ["cadence", "modulation", "tonicization"];

struct Searched {
    slices: Vec<Slice>,
    analysis: Analysis,
    rules: RuleSet,
    config: OfferConfig,
}

fn searched(path: PathBuf, config: OfferConfig) -> Searched {
    let slices = slice_score(&read_score(&path).unwrap());
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let mut config = config;
    config.engine.record_decisions = true;
    let analysis = analyze(&slices, &rules, &config.engine);
    Searched { slices, analysis, rules, config }
}

impl Searched {
    fn heard(&self, at: usize) -> Heard<'_> {
        Heard::at(&self.analysis, &self.slices, at, self.config.offer_lag)
    }

    fn considered(&self, at: usize, asked: &[Label]) -> Vec<Considered> {
        considered(&self.heard(at), &self.rules, &self.config, asked)
    }

    /// The traces of the readings given at one moment, each in the same new search.
    fn traced(&self, at: usize, readings: &[Label]) -> Vec<Record> {
        let until = self.heard(at).last();
        let targets: Vec<Target> =
            readings.iter().map(|&reading| Target { reading, at, from: at, until }).collect();
        trace::start(&targets);
        analyze(&self.slices, &self.rules, &self.config.engine);
        trace::finish()
    }
}

/// The scores to test: the fixtures, or the one that `HARMO_CONSIDERED_SCORE` names.
fn scores() -> Vec<PathBuf> {
    match std::env::var_os("HARMO_CONSIDERED_SCORE") {
        Some(path) => vec![path.into()],
        None => FIXTURES.iter().map(|name| fixture_path(name)).collect(),
    }
}

fn each_moment(test: impl Fn(&Searched, usize)) {
    for path in scores() {
        for config in [OfferConfig::default(), OfferConfig::default().settled()] {
            let searched = searched(path.clone(), config);
            (0..searched.slices.len()).for_each(|at| test(&searched, at));
        }
    }
}

#[test]
fn the_rows_offered_are_the_readings_offered_in_their_order() {
    each_moment(|searched, at| {
        let rows = searched.considered(at, &[]);
        let offered: Vec<Label> = rows.iter().filter(|row| row.is_offered()).map(|row| row.reading).collect();
        assert_eq!(offered, offered_at(&searched.analysis, &searched.slices, at, &searched.config));
    });
}

#[test]
fn each_reading_considered_has_one_row() {
    each_moment(|searched, at| {
        let rows = searched.considered(at, &[]);
        let labels: Vec<Label> = rows.iter().map(|row| row.reading).collect();
        let is_repeated = |(place, label): (usize, &Label)| labels[..place].contains(label);
        assert!(!labels.iter().enumerate().any(is_repeated), "slice {at}: {labels:?}");
    });
}

#[test]
#[ignore = "this rejected trial changes the readings that the test expects"]
fn the_steps_passed_are_those_before_the_one_that_stopped_the_reading() {
    each_moment(|searched, at| {
        for row in searched.considered(at, &[]).iter().filter(|row| row.through.is_none()) {
            let passed: Vec<Step> = row.passed.iter().map(|passed| passed.step()).collect();
            let until = row.stopped.as_ref().map(|stop| stop.step);
            let before: Vec<Step> =
                Step::ALL.into_iter().filter(|step| until.is_none_or(|u| *step < u)).collect();
            assert_eq!(passed, before, "slice {at}: {row:?}");
        }
    });
}

#[test]
fn a_reading_asked_about_has_a_row_whatever_stopped_it() {
    let searched = searched(fixture_path("cadence"), OfferConfig::default());
    let far = Label::new(Key::new(9, Mode::Major), None, Chord::new(9, Quality::Major), 9);
    let row = searched.considered(0, &[far]).into_iter().find(|row| row.reading == far).unwrap();
    assert_eq!(row.stopped.map(|stop| stop.step), Some(Step::Suggested));
}

#[test]
fn recording_what_each_step_decides_changes_nothing_held() {
    let recorded = searched(fixture_path("modulation"), OfferConfig::default());
    let plain = analyze(&recorded.slices, &recorded.rules, &OfferConfig::default().engine);
    let held = |analysis: &Analysis| -> Vec<Label> {
        (0..analysis.layers.key.len() as u32)
            .map(|id| analysis.layers.segment(KeyHypothesisId::new(id)).label())
            .collect()
    };
    assert_eq!(held(&recorded.analysis), held(&plain));
}

/// The trace follows one reading in a search of its own. It finds a reading lost at the same slice, by the same rule.
#[test]
fn a_reading_that_does_not_survive_stops_where_its_trace_ends() {
    each_moment(|searched, at| {
        let rows = searched.considered(at, &[]);
        let own: Vec<&Considered> = rows.iter().filter(|row| row.through.is_none()).collect();
        let readings: Vec<Label> = own.iter().map(|row| row.reading).collect();
        for (row, record) in own.iter().zip(searched.traced(at, &readings)) {
            let held = |slice: usize| record.onward.iter().any(|o| o.slice == slice && o.states > 0);
            let survives = row.stopped.as_ref().is_none_or(|stop| stop.step > Step::Survives);
            assert_eq!(survives, held(record.target.until), "slice {at}: {row:?}");
            let Some(stop) = row.stopped.as_ref().filter(|stop| stop.step == Step::Survives) else {
                continue;
            };
            assert!(!held(stop.slice) && (stop.slice == at || held(stop.slice - 1)), "slice {at}: {row:?}");
            let Stopped::Dropped(why) = &stop.why else { panic!("slice {at}: {row:?}") };
            let is_told = record.fates_at(stop.slice).any(|fate| rule_of(fate.fate) == Some(why.rule()));
            assert!(is_told, "slice {at}: {row:?}");
        }
    });
}

/// The name of the rule behind a fate that drops an interpretation.
fn rule_of(fate: Fate) -> Option<&'static str> {
    match fate {
        Fate::Ruled(ruled) => Some(ruled.name()),
        Fate::NoEntry(why) => Some(why.rule()),
        Fate::OpeningScale => Some("opening.scale"),
        Fate::OpeningSettled => Some("opening.settled"),
        Fate::OpeningKeyLacks => Some("key.opening_lacks"),
        Fate::KeyOutOfPlay => Some("key.in_play"),
        Fate::PivotUnborne => Some("key.pivot_unborne"),
        Fate::Held | Fate::Answer | Fate::Merged => None,
    }
}
