//! `explain --trace`: the steps by which the engine came to hold and offer a reading of a moment, or where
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
use harmo::offers::offered::holders::offered_given;
use harmo::offers::offered::reasons::LetIn;
use harmo::offers::told::{alike, chord_start};
use harmo::score::model::Score;
use harmo::theory::chord::QUALITIES;
use harmo::theory::label::Label;
use words::Music;

/// What a trace found: the record of the reading asked about first, those of any others asked about, and the readings
/// offered at the moment in the same search, each with why it is offered and its own record,
/// where it has one.
pub struct Traced {
    pub record: Record,
    pub others: Vec<Record>,
    pub offered: Vec<(Label, LetIn, Option<Record>)>,
    /// The records of the first reading's chord in each other key that names it, to tell why its readings there are
    /// not offered.
    pub elsewhere: Vec<Record>,
    /// The slice at which the explanation tells the chord of each reading offered to begin (`offers::told`).
    pub starts: Vec<(Label, usize)>,
    /// How many quarter notes after the moment its readings are taken.
    pub lag: f64,
}

/// Prints the trace of the moment held by slice `at`: the readings offered there, each with why, then the steps to
/// each reading named (or else to `default`), and under `--all` to each reading offered as well.
pub fn print(
    args: &Args,
    (score, search): (&Score, &ScoreSearch),
    at: usize,
    (names, default): (&[String], Label),
) {
    println!("TRACE");
    // A reading the vocabulary cannot name is reported and left out; the others are traced.
    let (mut readings, unnamed) = labels_named(names, default, search);
    for name in &unnamed {
        println!("No reading the vocabulary writes is named {name:?}, so it is not traced.");
    }
    if readings.is_empty() && !names.is_empty() {
        return;
    }
    if readings.is_empty() {
        readings.push(default);
    }
    match traced(args, (score, search), at, &readings) {
        Ok(traced) => {
            let music = Music { score, slices: &search.slices, offered: &[], elsewhere: &traced.elsewhere };
            let code = args.has("code");
            let lines = steps::lines(&traced, music, args.has("all"));
            let shown: Vec<String> = (lines.iter().map(|line| words::show_code(line, code).to_string()))
                .filter(|line| !line.trim().is_empty())
                .collect();
            shown.iter().for_each(|line| println!("{line}"));
            if let Some(sources) = words::sources_line(&shown) {
                println!("{sources}");
            }
        }
        Err(error) => println!("The search for the trace failed: {error}"),
    }
}

/// Searches the score again with the trace on, once for all the readings asked about and those offered at the moment,
/// and returns their records with the readings offered.
pub fn traced(
    args: &Args,
    (score, search): (&Score, &ScoreSearch),
    at: usize,
    readings: &[Label],
) -> Result<Traced, String> {
    let slices = &search.slices;
    let offers = &search.config.offers;
    let until = lagged_slice(slices, at, offers.offer_lag);
    let measure = slices[at].measure;
    let from = slices.iter().position(|s| s.measure + 1 >= measure).unwrap_or(0).min(at);
    let offered_in = |search: &ScoreSearch| -> Vec<(Label, LetIn)> {
        let heard = Heard::at(&search.analysis, &search.slices, at, offers.offer_lag);
        let pool = OfferPool::for_offers(&heard, offers);
        let offered = pool.map(|pool| offered_given(&heard, &pool, offers)).unwrap_or_default();
        offered.iter().map(|given| (given.label(), given.why())).collect()
    };
    let starts = || -> Vec<(Label, usize)> {
        let heard = Heard::at(&search.analysis, slices, at, offers.offer_lag);
        let pool = OfferPool::for_offers(&heard, offers);
        let given = pool.map(|pool| offered_given(&heard, &pool, offers)).unwrap_or_default();
        given
            .iter()
            .map(|given| (given.label(), chord_start(&heard, &alike(&heard, &given.givers()))))
            .collect()
    };
    let target = |reading: Label| Target { reading, at, from, until };
    // A reading offered is followed from the start of the piece, so that where its chord began and how its key stood
    // there are on record however long the chord has sounded.
    let whole = |reading: Label| Target { from: 0, ..target(reading) };
    let first: Vec<Target> = offered_in(search).into_iter().map(|(label, _)| whole(label)).collect();
    let asked: Vec<Target> = (readings.iter())
        .map(|&reading| match first.iter().any(|t| t.reading == reading) {
            true => whole(reading),
            false => target(reading),
        })
        .collect();
    let elsewhere: Vec<Target> = elsewhere(readings[0], search).into_iter().map(target).collect();
    trace::start(&[asked.clone(), first.clone(), elsewhere.clone()].concat());
    // The offering runs with the record still on, so that what it found of each reading traced is recorded.
    let offered_again = search_score(args, score).map(|again| offered_in(&again));
    let mut records = trace::finish().into_iter();
    let mut asked: Vec<Record> = records.by_ref().take(asked.len()).collect();
    let mut by_reading: Vec<(Label, Record)> =
        first.iter().map(|t| t.reading).zip(records.by_ref().take(first.len())).collect();
    let elsewhere: Vec<Record> = records.collect();
    if asked.is_empty() {
        return Err("the trace recorded nothing".to_string());
    }
    let record = asked.remove(0);
    let offered = offered_again?.into_iter().map(|(label, why)| {
        let at = by_reading.iter().position(|(l, _)| *l == label);
        (label, why, at.map(|at| by_reading.remove(at).1))
    });
    Ok(Traced {
        record,
        others: asked,
        offered: offered.collect(),
        elsewhere,
        starts: starts(),
        lag: offers.offer_lag,
    })
}

/// The reading's chord, over its root, in each other key whose vocabulary names it there without a tonicization.
fn elsewhere(reading: Label, search: &ScoreSearch) -> Vec<Label> {
    use harmo::theory::key::{Key, Mode};
    let chord = reading.chord();
    let interpreters = &search.rules.key.interpreters;
    let keys = (reading.key.tonic - 7..=reading.key.tonic + 7)
        .flat_map(|tonic| [Key::new(tonic, Mode::Major), Key::new(tonic, Mode::Minor)])
        .filter(|&key| key != reading.key);
    keys.filter(|&key| {
        interpreters
            .iter()
            .flat_map(|interpret| interpret(key, chord))
            .any(|f| f.key == key && f.tonicized.is_none())
    })
    .map(|key| Label::new(key, None, chord, chord.root))
    .collect()
}

/// Returns the readings named that the vocabulary writes, in order, and the names it writes no reading for.
pub fn labels_named(names: &[String], default: Label, search: &ScoreSearch) -> (Vec<Label>, Vec<String>) {
    let mut labels = Vec::new();
    let mut unnamed = Vec::new();
    for name in names {
        match label_named(name, default, search) {
            Some(label) => labels.push(label),
            None => unnamed.push(name.clone()),
        }
    }
    (labels, unnamed)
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
