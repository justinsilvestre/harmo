//! End-to-end tests of `explain --trace`: that what the trace says of a reading agrees with what the engine held and offered.

mod ends;
mod keys;

use harmo::heard::Heard;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_from;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo::theory::label::Label;
use harmo_cli::analyze::ScoreSearch;
use harmo_cli::args::Args;
use harmo_cli::explain::trace::{Trace, labels_bearing};
use harmo_cli::table::search_recording;
use std::path::Path;

const FIXTURES: [&str; 2] = ["cadence.musicxml", "modulation.musicxml"];

/// How many quarter notes after a moment the listener first hears it, as `analyze` and the viewer offer it.
const EARLY_LAG: f64 = 2.0;

/// The fixture read and searched by the engine, its readings offered as the bench judges them.
fn searched(fixture: &str) -> (Score, ScoreSearch) {
    let score = read_score(Path::new(&format!("../../tests/fixtures/{fixture}"))).unwrap();
    let args = Args::parse(["explain"].into_iter().map(String::from));
    let mut search = search_recording(&args, &score).unwrap();
    search.config.offers = search.config.offers.settled();
    (score, search)
}

/// The readings offered for the moment of slice `at`, `lag` quarter notes after it.
fn offered(search: &ScoreSearch, at: usize, lag: f64) -> Vec<Label> {
    let heard = Heard::at(&search.analysis, &search.slices, at, lag);
    let offers = &search.config.offers;
    let pool = OfferPool::for_offers(&heard, offers);
    pool.map(|pool| offered_from(&heard, &pool, offers)).unwrap_or_default()
}

/// Each moment of the fixture with each reading offered for it, as the bench judges them or as first heard.
fn cases(search: &ScoreSearch) -> Vec<(usize, Label)> {
    let mut cases = Vec::new();
    for at in 0..search.slices.len() {
        let mut labels = offered(search, at, search.config.offers.offer_lag);
        for label in offered(search, at, EARLY_LAG) {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        cases.extend(labels.into_iter().map(|label| (at, label)));
    }
    cases
}

#[test]
fn the_trace_lists_the_readings_offered_each_at_its_place() {
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        for at in 0..search.slices.len() {
            let offered = offered(&search, at, search.config.offers.offer_lag);
            let lines = Trace::of((&score, &search), at, (&[], offered[0])).lines;
            for (place, label) in offered.iter().enumerate() {
                let named =
                    format!("  {}. {} (", place + 1, harmo_cli::explain::trace::words::reading(label));
                assert!(lines.iter().any(|line| line.starts_with(&named)), "{fixture}, slice {at}: {named}");
            }
        }
    }
}

#[test]
fn why_a_reading_is_not_offered_is_told_in_its_trace_in_the_same_words() {
    let (score, search) = searched(FIXTURES[0]);
    let default = search.analysis.layers.segment(search.analysis.settled[0]).label();
    let trace = Trace::of((&score, &search), 2, (&["bII6 in C".to_string()], default));
    assert!(trace.lines.contains(&format!("- {}", trace.summary)), "{}", trace.summary);
}

#[test]
fn a_reading_the_vocabulary_cannot_name_is_reported_and_the_others_traced() {
    let (score, search) = searched(FIXTURES[0]);
    let sounding = offered(&search, 0, EARLY_LAG)[0];
    let named = format!("{} in {}", sounding.figure(), sounding.key.name());
    let lines = Trace::of((&score, &search), 0, (&["V13[no5] in C".to_string(), named], sounding)).lines;
    let told = |start: &str| lines.iter().filter(|line| line.starts_with(start)).count();
    assert_eq!((told("harmo knows no chord by the name"), told("Reading: ")), (1, 1));
}

#[test]
fn a_figure_that_goes_for_two_chords_is_traced_as_both() {
    let (score, search) = searched(FIXTURES[0]);
    let default = search.analysis.layers.segment(search.analysis.settled[0]).label();
    let trace = Trace::of((&score, &search), 0, (&["i7 in a".to_string()], default));
    let told: Vec<&String> = trace.lines.iter().filter(|line| line.starts_with("Reading: ")).collect();
    assert!(told.len() == 2 && trace.summary.starts_with("The figure stands for 2 chords."), "{told:?}");
}

#[test]
fn a_reading_that_the_offering_weighed_bears_its_name_where_the_vocabulary_writes_another_chord_so() {
    use harmo::theory::chord::{Chord, Quality};
    use harmo::theory::key::{Key, Mode};
    let (_, search) = searched(FIXTURES[0]);
    let default = search.analysis.layers.segment(search.analysis.settled[0]).label();
    let of_third = Chord { root: 0, quality: Quality::DominantSeventh };
    let weighed = Label::new(Key::new(2, Mode::Minor), None, of_third, 0);
    let bearing = labels_bearing(&format!("{} in d", weighed.figure()), default, (&search, &[weighed]));
    assert!(bearing.contains(&weighed) && bearing.len() == 2, "{bearing:?}");
}

#[test]
fn the_places_in_the_code_are_shown_only_where_asked_for() {
    use harmo_cli::explain::trace::words::show_code;
    let line = "it is so (KPA p. 1 · decision 4 · listener::opening), and so on ( · chord.rs).";
    assert_eq!(show_code(line, false), "it is so (KPA p. 1), and so on.");
}

#[test]
fn beats_are_written_as_musicians_count_them() {
    use harmo_cli::explain::trace::words::beat;
    // 4/4 and 3/4: quarter-note beats.
    assert_eq!(beat(0.0, 1.0), "beat 1");
    assert_eq!(beat(0.5, 1.0), "the second half of beat 1");
    assert_eq!(beat(1.25, 1.0), "the second sixteenth of beat 2");
    assert_eq!(beat(3.75, 1.0), "the last sixteenth of beat 4");
    assert_eq!(beat(1.0 + 1.0 / 3.0, 1.0), "the second triplet eighth of beat 2");
    assert_eq!(beat(2.5, 1.0), "the second half of beat 3");
    assert_eq!(beat(0.999_999_9, 1.0), "beat 2");
    assert_eq!(beat(0.1, 1.0), "beat 1.1");
    // 2/2: half-note beats.
    assert_eq!(beat(2.0, 2.0), "beat 2");
    assert_eq!(beat(1.0, 2.0), "the second half of beat 1");
    assert_eq!(beat(3.5, 2.0), "the last eighth of beat 2");
    assert_eq!(beat(2.5, 2.0), "the second eighth of beat 2");
    assert_eq!(beat(2.0 + 2.0 / 3.0, 2.0), "the second triplet quarter of beat 2");
    // 6/8: dotted-quarter beats of three eighths.
    assert_eq!(beat(1.5, 1.5), "beat 2");
    assert_eq!(beat(0.5, 1.5), "the second eighth of beat 1");
    assert_eq!(beat(2.5, 1.5), "the last eighth of beat 2");
    assert_eq!(beat(0.25, 1.5), "the second sixteenth of beat 1");
    // 3/8: eighth-note beats.
    assert_eq!(beat(1.25, 0.5), "the second half of beat 3");
}
