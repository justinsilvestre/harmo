mod past;

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::engine::test_layers::slice_of;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_given;
use harmo::offers::told::{alike, chord_start};
use harmo::rules::default_rules;
use harmo::score::slicing::Slice;

/// The slices at which each reading offered at the slice `now` whose figure is `figure`, in any key, is told to begin.
fn starts_told(slices: &[Slice], now: usize, figures: &[&str]) -> Vec<usize> {
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let config = OfferConfig::default().settled();
    let analysis = analyze(slices, &rules, &config.engine);
    let heard = Heard::at(&analysis, slices, now, config.offer_lag);
    let pool = OfferPool::for_offers(&heard, &config).expect("readings are offered");
    let given = offered_given(&heard, &pool, &config);
    let named = given.iter().filter(|given| figures.contains(&given.label().figure().as_str()));
    named.map(|given| chord_start(&heard, &alike(&heard, &given.givers()))).collect()
}

/// A bar of 4/4 in sixteenths as Bach's Prelude in C (WTC I) breaks a chord, twice: the first two notes are held under the
/// others, which are struck one at a time.
fn bar(notes: [(&str, i32); 5]) -> Vec<Vec<(&str, i32)>> {
    let [bass, tenor, a, b, c] = notes;
    let half = [vec![bass], vec![bass, tenor]];
    let upper = [a, b, c, a, b, c].map(|note| vec![bass, tenor, note]);
    let half: Vec<_> = half.into_iter().chain(upper).collect();
    [half.clone(), half].concat()
}

fn sixteenths(sounding: &[Vec<(&str, i32)>]) -> Vec<Slice> {
    let level = |index: usize| match index % 16 {
        0 => 4,
        8 => 3,
        4 | 12 => 2,
        index if index % 2 == 0 => 1,
        _ => 0,
    };
    let slice = |(index, notes): (usize, &Vec<(&str, i32)>)| {
        let mut slice = slice_of(index as f64 / 4.0, notes);
        let last = slice.notes.len() - 1;
        slice.notes.iter_mut().enumerate().for_each(|(at, note)| note.attacked = at == last);
        Slice { duration: 0.25, metric_level: level(index), measure: index / 16, ..slice }
    };
    sounding.iter().enumerate().map(slice).collect()
}

/// As in mm. 4-7 of the prelude: the last note of the A minor chord also belongs to the D seventh, and so does the C that
/// sounds alone on the downbeat, which goes with the chord that follows (Temperley 2001, pp. 150-151).
#[test]
fn a_chord_begins_on_the_strong_beat_whose_note_it_shares_with_the_chord_before() {
    let bars = [
        bar([("C", 60), ("E", 64), ("G", 67), ("C", 72), ("E", 76)]),
        bar([("C", 60), ("E", 64), ("A", 69), ("E", 76), ("A", 81)]),
        bar([("C", 60), ("D", 62), ("F#", 66), ("A", 69), ("D", 74)]),
        bar([("B", 59), ("D", 62), ("G", 67), ("D", 74), ("G", 79)]),
    ];
    let slices = sixteenths(&bars.concat());
    let downbeat = 32;
    for now in [downbeat, downbeat + 4] {
        let starts = starts_told(&slices, now, &["V2", "V2/V"]);
        assert!(!starts.is_empty(), "the D seventh chord is offered at slice {now}");
        assert!(starts.iter().all(|&start| start == downbeat), "{starts:?} told at slice {now}");
    }
}
