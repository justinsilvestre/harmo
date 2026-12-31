//! The chord before a dominant, checked on real places: once the dominant has gone to its tonic, the chord that led there is listed
//! first in their key (`order.key_fit`; docs/design/listener-state.md, "The chords before a dominant and its tonic heard in their key").

use crate::common::{corpus_manifest, listener_setup, read_piece};
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::listing;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use std::path::Path;

/// The readings ranked first at the moment that begins as many quarter notes from the start as given, once the whole piece is heard.
fn first_at(score: &Score, start: f64) -> Vec<String> {
    let slices = slice_score(score);
    let (rules, config) = listener_setup();
    let config = OfferConfig { offer_lag: score.end(), ..config };
    let analysis = analyze(&slices, &rules, &config.engine);
    let at =
        slices.iter().position(|slice| (slice.start - start).abs() < 1e-6).expect("a slice starts there");
    let listing = listing(&Heard::at(&analysis, &slices, at, config.offer_lag), &config).expect("readings");
    listing.ranked_first().map(|label| format!("{} in {}", label.figure(), label.key.name())).collect()
}

/// Bach's chorale 201, m. 2, beat 1: a C minor chord in E♭ major goes to F♯ diminished and G minor, and the music goes on in
/// E♭ and C minor. Aldwell, Schachter and Cadwallader read iv–V⁶–i in G minor (2019, p. 488).
#[test]
fn a_chord_before_a_dominant_and_its_tonic_is_first_in_their_key_though_the_music_leaves_it() {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: the chord before a dominant not checked");
        return;
    };
    let score = read_piece(&manifest, "early-choral-bach-johann-sebastian-chorales-201");
    assert_eq!(first_at(&score, 5.0), ["iv in g"]);
}

/// Chopin's Scherzo no. 1, m. 339, the 16th of the passage in Goldenberg (2018, pp. 48–49): F𝄪, the leading tone of G♯ minor, is respelled as G♮, and the
/// diminished seventh chord goes to V⁷ and I in B major.
#[test]
fn a_diminished_seventh_respelled_before_a_dominant_is_first_in_the_key_of_that_dominant() {
    let score =
        read_score(Path::new("../../tools/expert_passages/scores/gol-13.musicxml")).expect("the score reads");
    assert_eq!(first_at(&score, 45.0), ["viio43 in B"]);
}
