//! The sixth in place of the fifth, checked on a real place (`order.complete`; docs/design/listener-state.md, "A sixth in place of
//! the fifth").

use crate::common::{corpus_manifest, listener_setup, read_piece};
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::offered::holders::listing;
use harmo::score::slicing::slice_score;

/// Bach's chorale 59, m. 8, beat 4: over F in the bass, E♭ passes through D within the beat. The chord comes first as V⁷ in B♭,
/// though C doesn't sound, and not as iii⁶.
#[test]
fn a_dominant_whose_fifth_gives_way_to_a_passing_sixth_comes_first() {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: the sixth in place of the fifth not checked");
        return;
    };
    let score = read_piece(&manifest, "early-choral-bach-johann-sebastian-chorales-059");
    let slices = slice_score(&score);
    let (rules, config) = listener_setup();
    let analysis = analyze(&slices, &rules, &config.engine);
    let at = slices.iter().position(|slice| slice.start == 32.0).expect("a slice starts there");
    let listing = listing(&Heard::at(&analysis, &slices, at, config.offer_lag), &config).expect("readings");
    let first: Vec<_> =
        listing.ranked_first().map(|label| format!("{} in {}", label.figure(), label.key.name())).collect();
    assert_eq!(first, ["V7 in Bb"]);
}
