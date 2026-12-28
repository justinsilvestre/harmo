//! End-to-end tests of the `table` command, on the test fixtures: that each cell says why, and says what `explain` says.

use harmo::considered::Step;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo::theory::label::Label;
use harmo_cli::analyze::ScoreSearch;
use harmo_cli::args::Args;
use harmo_cli::explain::trace::{Trace, label_named};
use harmo_cli::table::beside::Beside;
use harmo_cli::table::document::{ReasonOutput, RowOutput, TableOutput};
use harmo_cli::table::{offered_by, search_recording, tables};
use std::path::Path;

fn args() -> Args {
    Args::parse(["table"].into_iter().map(String::from))
}

/// The tables of every moment of a fixture, with its search, whose readings are offered as the tables' are.
fn tabled(fixture: &str, asked: &[Label]) -> (Score, ScoreSearch, TableOutput) {
    let score = read_score(Path::new(&format!("../../tests/fixtures/{fixture}.musicxml"))).unwrap();
    let mut search = search_recording(&args(), &score).unwrap();
    search.config.offers = offered_by(&args(), &search);
    let moments: Vec<usize> = (0..search.slices.len()).collect();
    let named = (asked, &Beside::default(), false);
    let table = tables((&search, &search.config.offers), &score, &moments, named);
    (score, search, table)
}

fn stop_of<'a>(table: &'a TableOutput, row: &RowOutput) -> Option<&'a ReasonOutput> {
    row.reasons.last().map(|&place| &table.reasons[place]).filter(|reason| reason.stops)
}

#[test]
fn every_reason_says_something() {
    let (_, _, table) = tabled("modulation", &[]);
    assert!(table.reasons.iter().all(|reason| !reason.short.is_empty() && !reason.says.is_empty()));
}

#[test]
fn a_reading_in_the_key_of_a_cadence_ahead_is_told_with_the_cadence() {
    let (_, _, table) = tabled("modulation", &[]);
    let says = "the music comes to a cadence in C major at m. 4, beat 3, which lets the chords from the start of the piece on be heard in C major, so nothing counts against that key";
    assert!(table.reasons.iter().any(|reason| reason.says.ends_with(says)));
}

#[test]
fn a_reading_has_a_rank_where_no_step_stops_it() {
    let (_, _, table) = tabled("modulation", &[]);
    let rows = table.moments.iter().flat_map(|moment| &moment.rows);
    assert!(rows.into_iter().all(|row| row.rank.is_some() == stop_of(&table, row).is_none()));
}

#[test]
fn a_reading_that_the_notes_do_not_bear_out_is_told_as_its_trace_tells_it() {
    let (score, search, table) = tabled("cadence", &[]);
    let borne_out = Step::ALL.iter().position(|step| *step == Step::BorneOut).unwrap();
    let mut told = 0;
    for moment in &table.moments {
        for row in &moment.rows {
            let Some(reason) = stop_of(&table, row).filter(|reason| reason.step == borne_out) else {
                continue;
            };
            let reading = &table.readings[row.reading];
            let name = format!("{} in {}", reading.figure, reading.key);
            let default = search.analysis.layers.segment(search.analysis.settled[0]).label();
            let label = label_named(&name, default, &search).unwrap();
            let trace = Trace::of((&score, &search), moment.slice, (std::slice::from_ref(&name), label));
            let says = trace.why_not_offered(false);
            assert!(says.contains(&reason.says) || reason.says.contains(&reason.short), "{name}: {says}");
            told += 1;
        }
    }
    assert!(told > 0);
}

#[test]
fn a_reading_asked_about_has_a_row_at_every_moment() {
    let (_, search, _) = tabled("cadence", &[]);
    let default = search.analysis.layers.segment(search.analysis.settled[0]).label();
    let asked = label_named("bII6 in C", default, &search).unwrap();
    let (_, _, table) = tabled("cadence", &[asked]);
    let is_it = |row: &&RowOutput| table.readings[row.reading].figure == "bII6";
    assert!(table.moments.iter().all(|moment| moment.rows.iter().filter(is_it).count() == 1));
}
