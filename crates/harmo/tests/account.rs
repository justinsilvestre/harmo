use crate::common::fixture_path;
use harmo::account::{ChordAccount, ChordAccounts, End, Lost, RefusedBy};
use harmo::considered::{Step, Stopped, considered};
use harmo::engine::decision::Reason;
use harmo::engine::key::account::{KeyAccounts, Stands};
use harmo::engine::parents::opens::GivesWay;
use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::engine::search::decisions::DropReason;
use harmo::engine::search::taken::SlicesAgain;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::evidence::notes::{BassHeard, Lacking, identifying_members};
use harmo::offers::offer::common_chord::TurnsBy;
use harmo::offers::offer::filter::Unheard;
use harmo::offers::offer::pool::reasons::{LeftOut, Offered};
use harmo::offers::offered::reasons::{LetIn, NotOffered, Question};
use harmo::pitch::Tpc;
use harmo::rules::chord::condition::RuledBy;
use harmo::rules::chord::condition::stated::{Unstated, heard_ahead_to};
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::label::Label;

/// Checks the facts that an account of a reading of slice `at` gives beside its reasons: a note told as silent is silent over the
/// stretch told, a chord that takes another's place says which, and a key is told with what turned to it.
fn facts_hold(account: &ChordAccount, at: usize, (keys, slices): (&KeyAccounts, &[Slice]), place: &str) {
    let is_silent = |tpc: Tpc, (from, to): (usize, usize)| {
        slices[from..=to].iter().all(|slice| slice.notes.iter().all(|note| note.tpc != tpc))
    };
    let silent_since = |lost: &Lost, at: usize| match lost.why {
        DropReason::Chord(RuledBy::Unstated(Unstated::Silent { member, .. })) => {
            is_silent(member, (lost.start, heard_ahead_to(slices, at)))
        }
        _ => true,
    };
    match &account.end {
        End::LeftOut(reasons) => {
            for left in reasons {
                match left.why {
                    NotOffered::LacksMember(Unheard::Root(tpc) | Unheard::Seventh(tpc)) => {
                        assert!(is_silent(tpc, (left.since, at)), "{place}: {tpc}")
                    }
                    NotOffered::Pool(LeftOut::NotBorneOut { lacking: Lacking::Members(silent), over }) => {
                        assert!((over.0..=over.1).contains(&at), "{place}: {over:?}");
                        assert!(silent.iter().all(|tpc| is_silent(tpc, over)), "{place}: {silent:?}");
                    }
                    _ => {}
                }
            }
        }
        End::Lost(loss) => assert!(loss.dropped.iter().all(|lost| silent_since(lost, loss.at)), "{place}"),
        End::Offered { given, why, turns, .. } => {
            assert_eq!(why.rule(), given.why().rule(), "{place}");
            let begins_last = account.begun.last().map(|beginning| beginning.at);
            if let LetIn::Held(Offered::BorneOut { bass: BassHeard::AtMoment, over, notes }) = why {
                let chord = account.reading.chord();
                let latest = begins_last.unwrap_or(at);
                let sounds_since = identifying_members(slices, (latest, over.1.max(latest)), chord).is_ok();
                let is_since = notes.members.iter().all(|note| note.slice() >= latest);
                assert!(is_since || !sounds_since, "{place}: {notes:?} since {latest}");
                assert!(notes.members.iter().all(|note| chord.member_index_enharmonic(note.tpc()).is_some()));
            }
            let is_common = matches!(given.why(), LetIn::Answer { question: Question::CommonChord, .. });
            assert_eq!(turns.is_some(), is_common, "{place}");
            if let Some(TurnsBy { chord, at: turned }) = turns {
                let key = account.reading.key;
                assert!(
                    *turned > at && (chord.key == key || chord.tonicized == Some(key)),
                    "{place}: {chord:?}"
                );
            }
        }
        End::NamedAs(named) => {
            let is_its = |label: &&Label| {
                (label.root, label.quality) == (account.reading.root, account.reading.quality)
            };
            let in_its_key = |label: &&Label| {
                (label.key, label.tonicized) == (account.reading.key, account.reading.tonicized)
            };
            assert!(named.iter().all(|label| is_its(&label) && !in_its_key(&label)), "{place}: {named:?}");
        }
        End::GivenAs(_) | End::NeverBegun(_) => {}
    }
    for beginning in &account.begun {
        let takes_place = beginning.opens.iter().any(|(by, _)| by.opens.before == GivesWay::Reheard);
        assert_eq!(!beginning.in_place_of.is_empty(), takes_place, "{place}");
        assert!(beginning.in_place_of.iter().all(|lost| silent_since(lost, beginning.at)), "{place}");
    }
    for standing in keys.of(&account.given, account.reading.key.tonic).unwrap() {
        let Some((key, Stands::Local)) = standing.stands else { continue };
        let came_in_other_mode = standing.latest.told().is_some_and(|event| event.key.mode != key.mode);
        assert_eq!(standing.turned.map(|turn| turn.to), came_in_other_mode.then_some(key), "{place}");
    }
}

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
                    assert!(reasons.iter().any(|left| left.why.rule() == why.rule()), "{place}");
                    counts[1] += 1;
                }
                End::GivenAs(_) | End::NamedAs(_) => {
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
            facts_hold(&account, at, (&keys, &slices), &place);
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
