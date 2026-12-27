use crate::common::fixture_path;
use harmo::account::{ChordAccounts, End, RefusedBy};
use harmo::considered::{Step, Stopped, considered};
use harmo::engine::decision::Reason;
use harmo::engine::key::account::KeyAccounts;
use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::engine::search::taken::SlicesAgain;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;

/// Tells the account of every reading considered at every moment of a score, and checks that each ends at the step and the
/// slice where the record made during the search has it end. Returns how many ended in each way: offered, left out by the
/// offering, lost and never begun.
fn ends(name: &str) -> [usize; 4] {
    let slices = slice_score(&read_score(&fixture_path(name)).unwrap());
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let mut config = OfferConfig::default();
    config.engine.record_decisions = true;
    let analysis = analyze(&slices, &rules, &config.engine);
    let keys = KeyAccounts::new(&analysis.layers, &slices);
    let again = SlicesAgain::new(&analysis.layers, &slices, (&rules, &config.engine));
    let mut counts = [0; 4];
    for at in 0..slices.len() {
        let heard = Heard::at(&analysis, &slices, at, config.offer_lag);
        let accounts = ChordAccounts::new(&heard, &config, (&keys, &again));
        for row in considered(&heard, &rules, &config, &[]) {
            let account = accounts.of(row.reading).unwrap();
            let place = format!("{name}, slice {at}: {:?}", row.reading);
            let stopped = row.stopped.as_ref();
            assert_eq!(matches!(account.end, End::Offered { .. }), stopped.is_none(), "{place}");
            match &account.end {
                End::Offered { .. } => {
                    assert!(!account.begun.is_empty(), "{place}");
                    counts[0] += 1;
                }
                End::LeftOut(reasons) => {
                    let Some(Stopped::NotOffered(why)) = stopped.map(|stop| &stop.why) else {
                        panic!("{place}: left out by the offering, but {stopped:?}");
                    };
                    assert!(reasons.iter().any(|(other, _)| other.rule() == why.rule()), "{place}");
                    counts[1] += 1;
                }
                End::GivenAs(_) => {
                    assert_eq!(stopped.map(|stop| stop.step), Some(Step::BorneOut), "{place}")
                }
                End::Lost(loss) => {
                    assert_eq!(stopped.map(|stop| stop.slice), Some(loss.at), "{place}");
                    let Some(Stopped::Dropped(why, _)) = stopped.map(|stop| &stop.why) else {
                        panic!("{place}: lost, but {stopped:?}");
                    };
                    assert!(loss.dropped.iter().any(|lost| lost.why == *why), "{place}");
                    counts[2] += 1;
                }
                End::NeverBegun(never) => {
                    assert!(matches!(stopped.map(|stop| &stop.why), Some(Stopped::KeptOut(_))), "{place}");
                    let last = never.refused.last().unwrap();
                    assert!(matches!(last.by, RefusedBy::Tried { opens: 0, .. }), "{place}");
                    counts[3] += 1;
                }
            }
            // A chord began on every way for a reason that its slice, heard again, gives.
            for beginning in &account.begun {
                assert!(!beginning.by.is_empty() && !beginning.opens.is_empty(), "{place}");
                assert!(beginning.at <= at, "{place}");
            }
        }
    }
    counts
}

#[test]
fn an_account_ends_at_the_step_that_the_search_recorded() {
    for name in ["modulation", "tonicization", "cadence"] {
        let counts = ends(name);
        eprintln!("{name}: {counts:?}");
        assert!(counts.iter().all(|&count| count > 0), "{name}: {counts:?}");
    }
}
