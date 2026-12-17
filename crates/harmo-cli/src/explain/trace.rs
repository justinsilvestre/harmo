//! `explain --trace`: the steps by which the listener engine came to hold and offer a reading of a moment, or where
//! its path ended, each with the condition behind it, its decision in docs/design/listener-state.md and its source.
//! The steps come from a record kept as the search runs (`harmo::engine::search::listener::trace`), in a search of its
//! own made with the same settings.

pub mod steps;
pub mod words;

use crate::analyze::{ScoreSearch, search_score};
use crate::args::Args;
use harmo::engine::search::listener::trace::{self, Record, Target};
use harmo::heard::{Heard, lagged_slice};
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_sourced;
use harmo::score::model::Score;
use harmo::theory::chord::QUALITIES;
use harmo::theory::label::Label;
use words::Music;

/// What a trace found: the record, and the readings offered at the moment in the same search, each with the step of
/// the offering that added it.
pub struct Traced {
    pub record: Record,
    pub offered: Vec<(Label, &'static str)>,
    /// How many quarter notes after the moment its readings are taken.
    pub lag: f64,
}

/// Prints the trace of a reading at the moment held by slice `at`: the reading named, or else `default`.
pub fn print(
    args: &Args,
    (score, search): (&Score, &ScoreSearch),
    at: usize,
    (named, default): (Option<&str>, Label),
) {
    let engine = &search.config.offers.engine;
    println!("TRACE");
    if !engine.listener_state || !search.config.offers.offer_by_states {
        println!("The trace follows the listener engine: give --listener-state 1 --offer-by-states 1.");
        return;
    }
    let wanted = match named {
        Some(name) => label_named(name, default, search),
        None => Some(default),
    };
    let Some(reading) = wanted else {
        println!("No reading the vocabulary writes is named {:?}.", named.unwrap_or_default());
        return;
    };
    match traced(args, (score, search), at, reading) {
        Ok(traced) => {
            let music = Music { score, slices: &search.slices };
            steps::lines(&traced, music).iter().for_each(|line| println!("{line}"));
        }
        Err(error) => println!("The search for the trace failed: {error}"),
    }
}

/// Searches the score again with the trace on, and returns the record with the readings offered at the moment.
pub fn traced(
    args: &Args,
    (score, search): (&Score, &ScoreSearch),
    at: usize,
    reading: Label,
) -> Result<Traced, String> {
    let slices = &search.slices;
    let offers = &search.config.offers;
    let until = lagged_slice(slices, at, offers.offer_lag);
    let measure = slices[at].measure;
    let from = slices.iter().position(|s| s.measure + 1 >= measure).unwrap_or(0).min(at);
    trace::start(Target { reading, at, from, until });
    let again = search_score(args, score);
    let offered = again.as_ref().map(|again| {
        let heard = Heard::at(&again.analysis, &again.slices, at, offers.offer_lag);
        let pool = OfferPool::for_offers(&heard, offers);
        let offered = pool.map(|pool| offered_sourced(&heard, &pool, offers)).unwrap_or_default();
        offered.into_iter().map(|(_, label, step)| (label, step)).collect()
    });
    let record = trace::finish().ok_or("the trace recorded nothing")?;
    Ok(Traced { record, offered: offered?, lag: offers.offer_lag })
}

/// Returns the reading named, as `FIGURE in KEY` or by its figure alone in the key of `default`, by the readings the
/// search's vocabulary writes in that key.
pub fn label_named(name: &str, default: Label, search: &ScoreSearch) -> Option<Label> {
    let (figure, key) = match name.rsplit_once(" in ") {
        Some((figure, key)) => (figure, harmo_bench::offered::lists::parse_key(key)?),
        None => (name, default.key),
    };
    let chords = (key.tonic - 9..=key.tonic + 9).flat_map(|root| {
        QUALITIES.into_iter().map(move |quality| harmo::theory::chord::Chord { root, quality })
    });
    let interpreters = &search.rules.key.interpreters;
    for chord in chords {
        let functions = interpreters.iter().flat_map(|interpret| interpret(key, chord));
        for function in functions.filter(|function| function.key == key) {
            for bass in chord.members() {
                let label = Label::new(function.key, function.tonicized, chord, bass);
                if label.figure() == figure {
                    return Some(label);
                }
            }
        }
    }
    None
}
