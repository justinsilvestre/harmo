//! That the account of a key comes from the steps that the search took, and fails where it does not.

use super::{cadence, default_ruleset};
use crate::common::fixture_path;
use harmo::engine::key::account::{By, KeyAccounts, Stands};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::search::{Analysis, Config, analyze};
use harmo::memory::key::play::{KeyPlay, KeysNow};
use harmo::rules::key::sign::is_dominant_of;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::key::{Key, Mode};

fn searched(slices: &[Slice]) -> Analysis {
    analyze(slices, &default_ruleset(), &Config::default())
}

fn all(analysis: &Analysis) -> impl Iterator<Item = KeyHypothesisId> + use<> {
    (0..analysis.layers.key.len() as u32).map(KeyHypothesisId::new)
}

#[test]
fn every_step_called_again_gives_the_keys_that_the_search_kept() {
    for fixture in ["cadence", "modulation", "tonicization"] {
        let slices = slice_score(&read_score(&fixture_path(fixture)).unwrap());
        let analysis = searched(&slices);
        let accounts = KeyAccounts::new(&analysis.layers, &slices);
        for hypothesis in all(&analysis) {
            assert_eq!(accounts.check(hypothesis), Ok(()), "{fixture}");
        }
    }
}

#[test]
fn keys_that_no_step_gives_have_no_account() {
    let slices = cadence();
    let mut analysis = searched(&slices);
    let last = analysis.layers.key.ranking(slices.len() - 1).unwrap().iter().next().unwrap();
    let kept = analysis.layers.key_memory.keys_now(last).unwrap();
    let other = KeyPlay::established(Key::new(6, Mode::Major));
    analysis.layers.key_memory.record_keys_now(last, [KeysNow { play: other, ..kept }]);
    let accounts = KeyAccounts::new(&analysis.layers, &slices);
    let differs = accounts.of(&[last], 6).unwrap_err();
    assert_eq!((differs.slice, differs.hypothesis), (slices.len() - 1, last));
}

#[test]
fn a_key_settled_by_its_tonic_after_its_dominant_is_told_so_with_that_dominant() {
    let slices = cadence();
    let analysis = searched(&slices);
    let accounts = KeyAccounts::new(&analysis.layers, &slices);
    let last: Vec<KeyHypothesisId> = analysis.layers.key.ranking(slices.len() - 1).unwrap().iter().collect();
    let standings = accounts.of(&last, 0).unwrap();
    let held = standings.iter().filter(|s| s.stands == Some((Key::new(0, Mode::Major), Stands::Established)));
    let mut told = 0;
    for event in held.flat_map(|standing| standing.latest.events.iter()) {
        let By::Settled { dominant: Some(dominant), .. } = event.by else { continue };
        let heard = event.heard.expect("the tonic");
        assert!(is_dominant_of(dominant.chord, event.key) && heard.chord.root == event.key.tonic);
        assert!(dominant.start < heard.start && heard.start <= event.at);
        told += 1;
    }
    assert!(told > 0);
}
