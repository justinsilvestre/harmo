//! What the account of a reading says, held or not when the readings are offered, agrees with
//! what the probe's watch (`harmo probe-drops`) counts of the same reading on the test fixtures. This test is a target
//! of its own: the watch counts the searches of every thread of its process.

use harmo::account::{ChordAccounts, End};
use harmo::engine::key::account::KeyAccounts;
use harmo::engine::search::analyze;
use harmo::engine::search::listener::watch::{self, Target};
use harmo::engine::search::taken::SlicesAgain;
use harmo::heard::{Heard, lagged_slice};
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_from;
use harmo::score::musicxml::read_score;
use harmo::theory::label::Label;
use harmo_cli::analyze::search_score;
use harmo_cli::args::Args;
use std::path::Path;

/// How many quarter notes after a moment the listener first hears it.
const EARLY_LAG: f64 = 2.0;

fn listener_args() -> Args {
    let words = ["explain"];
    Args::parse(words.into_iter().map(String::from))
}

/// Reports whether two labels are the same chord in the same key, over any bass.
fn is_same_chord(a: &Label, b: &Label) -> bool {
    a.key == b.key && a.tonicized == b.tonicized && a.root == b.root && a.quality == b.quality
}

#[test]
fn the_account_holds_a_reading_at_the_report_point_where_the_watch_counts_it_held() {
    let mut checked = 0;
    for fixture in ["cadence.musicxml", "modulation.musicxml"] {
        let path = format!("../../tests/fixtures/{fixture}");
        let score = read_score(Path::new(&path)).unwrap();
        let mut search = search_score(&listener_args(), &score).unwrap();
        search.config.offers = search.config.offers.settled();
        let (slices, offers) = (&search.slices, &search.config.offers);
        let keys = KeyAccounts::new(&search.analysis.layers, slices);
        let again = SlicesAgain::new(&search.analysis.layers, slices, (&search.rules, &offers.engine));
        for at in 0..slices.len() {
            let heard = Heard::at(&search.analysis, slices, at, EARLY_LAG);
            let pool = OfferPool::for_offers(&heard, offers);
            let early = pool.map(|pool| offered_from(&heard, &pool, offers)).unwrap_or_default();
            let Some(&reading) = early.first() else { continue };
            let until = lagged_slice(slices, at, offers.offer_lag);
            let exact = Box::new(move |label: &Label| *label == reading);
            let loose = Box::new(move |label: &Label| is_same_chord(label, &reading));
            watch::start(vec![Target { at, first: at, until, exact, loose }]);
            analyze(slices, &search.rules, &offers.engine);
            let seen = watch::finish().remove(0);
            let held = |s: &watch::SliceSeen| {
                s.exact.get("held").copied().unwrap_or(0) + s.loose.get("held").copied().unwrap_or(0)
            };
            let watched = seen.iter().find(|s| s.index == until).is_some_and(|s| held(s) > 0);
            let heard = Heard::at(&search.analysis, slices, at, offers.offer_lag);
            let account = ChordAccounts::new(&heard, offers, (&keys, &again)).of(reading).unwrap();
            let followed = !matches!(account.end, End::Lost(_) | End::NeverBegun(_));
            // The watch counts only the interpretations that give the reading on their own way, not those merged into others.
            assert!(followed || !watched, "{fixture} at slice {at}");
            checked += usize::from(watched);
        }
    }
    assert!(checked > 0);
}
