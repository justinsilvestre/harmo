use crate::common::fixture_path;
use harmo::considered::{Considered, Step, considered};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::{Overrides, RuleSet};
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
