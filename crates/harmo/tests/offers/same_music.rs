//! Tests that the readings offered of a moment follow from the music heard alone, whoever asks for them: `harmo analyze`, which reads
//! a moment two quarter notes and two bars after it, or the benchmark, which reads it at the end of the piece.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::listing;
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use harmo::theory::label::Label;
use std::path::Path;

/// The delays after a moment at which its readings are asked for.
const LAGS: [f64; 3] = [2.0, 8.0, f64::INFINITY];

/// The readings offered of each slice of the passage once `heard` quarter notes more have been heard, with their ranks, asked for
/// with the settings of a reader that reads moments `asked` quarter notes after them.
fn offered(passage: &str, heard: f64, asked: f64) -> Vec<Option<(Vec<Label>, Vec<usize>)>> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/expert_passages/scores");
    let slices = slice_score(&read_score(&folder.join(passage)).unwrap());
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let config = OfferConfig { offer_lag: asked, ..OfferConfig::default() };
    let analysis = analyze(&slices, &rules, &config.engine);
    let listing = |at| listing(&Heard::at(&analysis, &slices, at, heard), &config);
    let listed = (0..slices.len()).map(listing);
    listed.map(|listing| listing.map(|one| (one.labels().collect(), one.ranks().to_vec()))).collect()
}

/// In both passages a chord comes back after another, so that how the slices before the moment are ranked matters.
#[test]
fn readings_follow_from_the_music_heard_whoever_asks() {
    for passage in ["t07-7-15.musicxml", "t07-7-16.musicxml"] {
        for heard in LAGS {
            let [first, others @ ..] = LAGS.map(|asked| offered(passage, heard, asked));
            for other in others {
                assert!(other == first, "{passage}, {heard} quarter notes after each moment");
            }
        }
    }
}
