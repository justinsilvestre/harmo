//! `explain --trace`: the steps by which the engine came to hold and offer a reading of a moment, or where
//! its path ended, each with the condition behind it, its decision in docs/design/listener-state.md and its source.
//! The steps come from a record kept as the search runs (`harmo::engine::search::listener::trace`), in a search of its
//! own made with the same settings.

pub mod keys;
pub mod steps;
pub mod told;
pub mod words;

use crate::analyze::{ScoreSearch, search_score};
use crate::args::Args;
use harmo::engine::key::account::KeyAccounts;
use harmo::engine::search::listener::trace::{self, Record, Target};
use harmo::heard::{Heard, lagged_slice};
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::{Offering, offered_given, offering};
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
    /// How many of these records, the first included, are of the chords that the first name asked about goes for.
    pub of_first_name: usize,
    pub offered: Vec<(Label, LetIn, Option<Record>)>,
    /// The records of the first reading's chord in each other key that names it, to tell why its readings there are
    /// not offered.
    pub elsewhere: Vec<Record>,
    /// The slice at which the explanation tells the chord of each reading offered to begin (`offers::told`).
    pub starts: Vec<(Label, usize)>,
    /// How many quarter notes after the moment its readings are taken.
    pub lag: f64,
    /// The last slice that must have been heard before they can be given.
    pub given: usize,
}

impl Traced {
    /// Puts first, of the records of the `count` chords that the first name goes for, the one whose reading came furthest:
    /// offered, or else weighed by the offering, or else held the longest.
    fn furthest_first(mut self, count: usize) -> Traced {
        self.of_first_name = count.min(1 + self.others.len());
        let furthest = |record: &Record| {
            let is_offered = self.offered.iter().any(|(label, _, _)| *label == record.target.reading);
            let last_held = record.onward.iter().rev().find(|o| o.states > 0).map(|o| o.slice);
            let is_weighed = record.offer_entries.iter().any(|entry| entry.label == record.target.reading);
            (is_offered, is_weighed, last_held, record.fates.iter().map(|fate| fate.slice).max())
        };
        let places = 0..self.of_first_name - 1;
        let best = places.rev().max_by_key(|&place| furthest(&self.others[place]));
        if let Some(best) = best.filter(|&best| furthest(&self.others[best]) > furthest(&self.record)) {
            std::mem::swap(&mut self.record, &mut self.others[best]);
        }
        self
    }

    /// The records of the chords that the first name asked about goes for.
    pub fn of_first_name(&self) -> impl Iterator<Item = &Record> {
        std::iter::once(&self.record).chain(&self.others[..self.of_first_name - 1])
    }

    /// Whether another reading traced bears the same name as this one, for another chord.
    pub fn shares_name(&self, reading: &Label) -> bool {
        let is_namesake = |other: &Label| {
            other.key == reading.key && other.figure() == reading.figure() && other.chord() != reading.chord()
        };
        std::iter::once(&self.record).chain(&self.others).any(|record| is_namesake(&record.target.reading))
    }
}

/// The trace of the readings asked about at one moment, or why there is none.
pub struct Trace<'a> {
    music: (&'a Score, &'a ScoreSearch),
    /// The names of readings asked about that the vocabulary writes no reading for.
    unnamed: Vec<String>,
    /// Whether the first reading asked about is one of them.
    is_first_unnamed: bool,
    /// What the search with the trace on found, where the vocabulary names a reading asked about.
    pub traced: Option<Result<Traced, String>>,
}

impl<'a> Trace<'a> {
    /// Traces each reading named, or `default` where none is, at the moment held by slice `at`.
    pub fn of(
        args: &Args,
        music: (&'a Score, &'a ScoreSearch),
        at: usize,
        (names, default): (&[String], Label),
    ) -> Trace<'a> {
        let weighed = readings_weighed(music.1, at);
        let (mut readings, unnamed) = labels_named(names, default, (music.1, &weighed));
        if names.is_empty() {
            readings.push(default);
        }
        let is_first_unnamed = names.first().is_some_and(|name| unnamed.contains(name));
        let first = names.first().map_or(1, |name| labels_bearing(name, default, (music.1, &weighed)).len());
        let traced = (!readings.is_empty())
            .then(|| traced(args, music, at, &readings).map(|traced| traced.furthest_first(first.max(1))));
        Trace { music, unnamed, is_first_unnamed, traced }
    }

    /// Why the first reading asked about is not offered: the summary its trace begins with.
    pub fn why_not_offered(&self, code: bool) -> String {
        match &self.traced {
            _ if self.is_first_unnamed => unnamed(&self.unnamed[0]),
            Some(Ok(traced)) => {
                let summary = |record: &Record| {
                    let summary = steps::why_not_offered(record, self.words(traced));
                    words::show_code(&summary, code).to_string()
                };
                let records: Vec<&Record> = traced.of_first_name().collect();
                match records.as_slice() {
                    [only] => summary(only),
                    several => {
                        let one = |record: &&Record| {
                            format!("{}: {}", words::notes_of(record.target.reading.chord()), summary(record))
                        };
                        let each: Vec<String> = several.iter().map(one).collect();
                        format!("The figure stands for {} chords. {}", several.len(), each.join(" "))
                    }
                }
            }
            Some(Err(error)) => failed(error),
            None => String::new(),
        }
    }

    /// Prints the readings offered at the moment, each with why, then the steps to each reading asked about, and with
    /// `--all` to each reading offered as well.
    pub fn print(&self, args: &Args) {
        println!("TRACE");
        // A reading the vocabulary cannot name is reported and left out; the others are traced.
        self.unnamed.iter().for_each(|name| println!("{}", unnamed(name)));
        match &self.traced {
            Some(Ok(traced)) => {
                let lines = steps::lines(traced, self.words(traced), args.has("all"));
                let shown: Vec<String> =
                    (lines.iter().map(|line| words::show_code(line, args.has("code")).to_string()))
                        .filter(|line| !line.trim().is_empty())
                        .collect();
                shown.iter().for_each(|line| println!("{line}"));
                print_sources_of(&shown);
            }
            Some(Err(error)) => println!("{}", failed(error)),
            None => {}
        }
    }

    /// Prints the sources that the reason a reading is not offered cites.
    pub fn print_sources(&self) {
        print_sources_of(&[self.why_not_offered(false)]);
    }

    fn words<'b>(&'b self, traced: &'b Traced) -> Music<'b> {
        let (score, search) = self.music;
        Music { score, slices: &search.slices, offered: &[], elsewhere: &traced.elsewhere }
    }
}

fn unnamed(name: &str) -> String {
    format!("No reading the vocabulary writes is named {name:?}, so it is not traced.")
}

fn failed(error: &str) -> String {
    format!("The search for the trace failed: {error}")
}

fn print_sources_of(lines: &[String]) {
    if let Some(sources) = words::sources_line(lines) {
        println!("{sources}");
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
    let again = search_score(args, score);
    let offered_again = again.as_ref().map(&offered_in).unwrap_or_default();
    let mut records = trace::finish().into_iter();
    let mut asked: Vec<Record> = records.by_ref().take(asked.len()).collect();
    let mut by_reading: Vec<(Label, Record)> =
        first.iter().map(|t| t.reading).zip(records.by_ref().take(first.len())).collect();
    let mut elsewhere: Vec<Record> = records.collect();
    if asked.is_empty() {
        return Err("the trace recorded nothing".to_string());
    }
    let again = again?;
    let accounts = KeyAccounts::new(&again.analysis.layers, &again.slices);
    // The offered readings' own steps are written only with `--all`.
    let of_offered = by_reading.iter_mut().map(|(_, record)| (record, args.has("all")));
    let of_others = elsewhere.iter_mut().map(|record| (record, false));
    for (record, with_tried) in
        asked.iter_mut().map(|record| (record, true)).chain(of_offered).chain(of_others)
    {
        told::tell(record, &accounts, with_tried).map_err(|differs| differs.to_string())?;
    }
    let record = asked.remove(0);
    let offered = offered_again.into_iter().map(|(label, why)| {
        let at = by_reading.iter().position(|(l, _)| *l == label);
        (label, why, at.map(|at| by_reading.remove(at).1))
    });
    Ok(Traced {
        record,
        others: asked,
        of_first_name: 1,
        offered: offered.collect(),
        elsewhere,
        starts: starts(),
        lag: offers.offer_lag,
        given: Heard::at(&search.analysis, slices, at, offers.offer_lag).given_through(),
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

/// Returns the readings named that the vocabulary writes, in order, each once, and the names it writes no reading for. A name
/// that goes for several chords gives a reading for each.
pub fn labels_named(
    names: &[String],
    default: Label,
    (search, weighed): (&ScoreSearch, &[Label]),
) -> (Vec<Label>, Vec<String>) {
    let mut labels = Vec::new();
    let mut unnamed = Vec::new();
    for name in names {
        let bearing = labels_bearing(name, default, (search, weighed));
        if bearing.is_empty() {
            unnamed.push(name.clone());
        }
        for label in bearing {
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
    }
    (labels, unnamed)
}

/// Returns the first reading named, as `labels_bearing` finds them.
pub fn label_named(name: &str, default: Label, search: &ScoreSearch) -> Option<Label> {
    labels_bearing(name, default, (search, &[])).into_iter().next()
}

/// The readings of the moment that the offering weighed, offered or left out beside the others.
/// Some answer a question that a reading held leaves open, and the vocabulary may write none of them so.
fn readings_weighed(search: &ScoreSearch, at: usize) -> Vec<Label> {
    let offers = &search.config.offers;
    let heard = Heard::at(&search.analysis, &search.slices, at, offers.offer_lag);
    let Some(pool) = OfferPool::for_offers(&heard, offers) else { return Vec::new() };
    let Offering { offered, not_listed, .. } = offering(&heard, &pool, offers);
    let offered = offered.iter().map(|(given, _)| given.label());
    offered.chain(not_listed.iter().map(|(given, _)| given.label())).collect()
}

/// Returns the readings that bear a name, `FIGURE in KEY` or a figure alone in the key of `default`, among those that the
/// search's vocabulary writes in that key and those `weighed`.
/// A figure may go for several chords: i7 in G minor is G–B♭–D–F and G–B♭–D–F♯.
pub fn labels_bearing(name: &str, default: Label, (search, weighed): (&ScoreSearch, &[Label])) -> Vec<Label> {
    let (figure, key) = match name.rsplit_once(" in ") {
        Some((figure, key)) => match harmo_bench::offered::lists::parse_key(key) {
            Some(key) => (figure, key),
            None => return Vec::new(),
        },
        None => (name, default.key),
    };
    let chords = (key.tonic - 9..=key.tonic + 9).flat_map(|root| {
        QUALITIES.into_iter().map(move |quality| harmo::theory::chord::Chord { root, quality })
    });
    let interpreters = &search.rules.key.interpreters;
    let mut found: Vec<Label> = Vec::new();
    for chord in chords {
        let functions = interpreters.iter().flat_map(|interpret| interpret(key, chord));
        for function in functions.filter(|function| function.key == key) {
            for bass in chord.members() {
                let label = Label::new(function.key, function.tonicized, chord, bass);
                if label.figure() == figure && !found.contains(&label) {
                    found.push(label);
                }
            }
        }
    }
    for label in weighed.iter().filter(|label| label.key == key && label.figure() == figure) {
        if !found.contains(label) {
            found.push(*label);
        }
    }
    found
}
