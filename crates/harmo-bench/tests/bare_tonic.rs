//! A close on a tonic without its third, checked on a real place (`order.key_fit`; docs/design/listener-state.md, "A close on a
//! tonic without its third").

use crate::common::{corpus_manifest, listener_setup, read_piece};
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::listing;
use harmo::score::slicing::slice_score;

/// Haydn's op. 20 no. 4, iii, mm. 27 (beat 3) and 28: in D major, V of A major goes to A and E alone. Burstein and Straus hear a perfect authentic cadence in
/// A major (2016, p. 370).
#[test]
fn a_cadence_on_a_tonic_without_its_third_is_first_in_its_key() {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: the close on a tonic without its third not checked");
        return;
    };
    let score = read_piece(&manifest, "quartets-haydn-franz-joseph-op20-no4-3");
    let slices = slice_score(&score);
    let (rules, config) = listener_setup();
    let config = OfferConfig { offer_lag: score.end(), ..config };
    let analysis = analyze(&slices, &rules, &config.engine);
    let first_at = |start: f64| -> Vec<String> {
        let is_there = |slice: &harmo::score::slicing::Slice| (slice.start - start).abs() < 1e-6;
        let at = slices.iter().position(is_there).expect("a slice starts there");
        let heard = Heard::at(&analysis, &slices, at, config.offer_lag);
        let listing = listing(&heard, &config).expect("readings");
        listing.ranked_first().map(|label| format!("{} in {}", label.figure(), label.key.name())).collect()
    };
    assert_eq!(first_at(81.0), ["V in A"]);
    assert_eq!(first_at(82.0), ["I in A"]);
}
