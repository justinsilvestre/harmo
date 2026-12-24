use harmo::engine::decision::Reason;
use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::engine::search::listener::keys::NamedIn;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_given_at;
use harmo::offers::offered::reasons::LetIn;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use std::collections::BTreeSet;
use std::path::Path;

/// Each hypothesis that a reading is offered from holds it in the pool, or a reading that it answers, for the reason given.
#[test]
fn a_reading_offered_gives_why_from_each_hypothesis_it_is_offered_from() {
    let score = read_score(Path::new("../../tests/fixtures/tonicization.musicxml")).unwrap();
    let slices = slice_score(&score);
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let config = OfferConfig::default().settled();
    let analysis = analyze(&slices, &rules, &config.engine);
    let mut rules_seen = BTreeSet::new();
    for at in 0..slices.len() {
        let heard = Heard::at(&analysis, &slices, at, config.offer_lag);
        let pool = OfferPool::for_offers(&heard, &config).expect("readings are offered");
        for (given, _) in offered_given_at(&analysis, &slices, at, &config) {
            for (giver, why) in given.from() {
                let (held, offered) = match why {
                    LetIn::Held(offered) => (given.label(), offered),
                    LetIn::Answer { reading, held, .. } => (*reading, held),
                };
                let is_it = |((hypothesis, label), in_pool): &(
                    (_, _),
                    harmo::offers::offer::pool::reasons::Offered,
                )| {
                    (hypothesis, *label) == (giver, held) && in_pool.rule() == offered.rule()
                };
                assert!(pool.readings().any(is_it), "slice {at}: {given:?}");
                rules_seen.insert(why.rule());
            }
        }
    }
    assert!(rules_seen.contains("pool.borne_out") && rules_seen.contains("open.dominant"), "{rules_seen:?}");
}

/// The history that a reading is offered from has why its chord was let in, at the slice where that history begins it or names
/// it so.
#[test]
fn a_reading_offered_gives_why_its_chord_was_let_in() {
    let score = read_score(Path::new("../../tests/fixtures/modulation.musicxml")).unwrap();
    let slices = slice_score(&score);
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let config = OfferConfig::default().settled();
    let analysis = analyze(&slices, &rules, &config.engine);
    let layers = &analysis.layers;
    for at in 0..slices.len() {
        for (given, _) in offered_given_at(&analysis, &slices, at, &config) {
            for &(giver, _) in given.from() {
                let let_in = layers.let_in(giver);
                let start = layers.segment(giver).heard.start as usize;
                let begins = layers.key.ranking(start).unwrap().iter().any(|h| h == let_in.at);
                assert_eq!(begins, let_in.named != NamedIn::BroughtIn, "slice {at}: {let_in:?}");
                assert!(!rules.chord.ids_of(let_in.began.by).is_empty(), "slice {at}: {let_in:?}");
            }
        }
    }
}
