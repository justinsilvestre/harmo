//! `explain --trace`: which readings the engine offers for a moment and why, and for each reading asked about, where its chord
//! began and by which notes, how its key stands, and the step at which it ended. All of it is told from the account of each
//! reading (`harmo::account`), which calls the steps of the search again on what the search stored.

pub mod chord;
pub mod ends;
pub mod keys;
pub mod offered;
pub mod words;

use crate::analyze::ScoreSearch;
use ends::{Ending, ending};
use harmo::account::{ChordAccount, ChordAccounts, End};
use harmo::engine::key::account::KeyAccounts;
use harmo::engine::search::taken::SlicesAgain;
use harmo::heard::Heard;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::{Offering, offering};
use harmo::rules::function::vocabulary::interpret_within_degrees;
use harmo::score::model::Score;
use harmo::theory::chord::QUALITIES;
use harmo::theory::label::Label;
use std::error::Error;
use words::Music;

/// The trace of the readings asked about at one moment.
pub struct Trace {
    /// Why the first of them is not offered, or where it is, why it is.
    pub summary: String,
    /// The lines of the trace.
    pub lines: Vec<String>,
}

impl Trace {
    /// Traces each reading named, or `default` where none is, at the moment held by slice `at`. A name that goes for several
    /// chords is traced as each.
    pub fn of(music: (&Score, &ScoreSearch), at: usize, (names, default): (&[String], Label)) -> Trace {
        traced(music, at, (names, default)).unwrap_or_else(|differs| {
            let failed = format!("There is no trace: {differs}.");
            Trace { summary: failed.clone(), lines: vec![failed] }
        })
    }

    /// Prints the trace and the sources it cites, with the places in the code where `code` asks for them.
    pub fn print(&self, code: bool) {
        println!("TRACE");
        let lines: Vec<String> = self.lines.iter().map(|line| words::show_code(line, code)).collect();
        lines.iter().for_each(|line| println!("{line}"));
        print_sources(&lines);
    }

    /// The summary as printed.
    pub fn why_not_offered(&self, code: bool) -> String {
        words::show_code(&self.summary, code)
    }

    /// Prints the sources that the summary cites.
    pub fn print_sources(&self) {
        print_sources(&[self.why_not_offered(false)]);
    }
}

fn print_sources(lines: &[String]) {
    if let Some(sources) = words::sources_line(lines) {
        println!("{sources}");
    }
}

fn traced(
    (score, search): (&Score, &ScoreSearch),
    at: usize,
    (names, default): (&[String], Label),
) -> Result<Trace, Box<dyn Error>> {
    let music = Music { score, slices: &search.slices };
    let offers = &search.config.offers;
    let heard = Heard::at(&search.analysis, &search.slices, at, offers.offer_lag);
    let keys = KeyAccounts::new(&search.analysis.layers, &search.slices);
    let again = SlicesAgain::new(&search.analysis.layers, &search.slices, (&search.rules, &offers.engine));
    let accounts = ChordAccounts::new(&heard, offers, (&keys, &again));
    let mut lines = vec![format!(
        "Readings offered for {}, once the music has been heard to {}, in their order. The engine follows several \
         interpretations of the music at once, and offers the readings of those that go on:",
        music.place(at),
        music.place(heard.given_through())
    )];
    let offered = offered::offered_lines((&accounts, &keys), at, music)?;
    lines.extend(if offered.is_empty() { vec!["- none.".to_string()] } else { offered });
    let weighed = readings_weighed(search, at);
    let default_name = [String::new()];
    let names = if names.is_empty() { &default_name[..] } else { names };
    let mut summary = None;
    for name in names {
        let bearing = match name.is_empty() {
            true => vec![default],
            false => labels_bearing(name, default, (search, &weighed)),
        };
        if bearing.is_empty() {
            let unnamed = format!("harmo knows no chord by the name {name:?}, so nothing is told of it.");
            lines.push(unnamed.clone());
            summary.get_or_insert(unnamed);
            continue;
        }
        let mut told: Vec<ChordAccount> =
            bearing.into_iter().map(|label| accounts.of(label)).collect::<Result<_, _>>()?;
        told.sort_by_key(|account| std::cmp::Reverse(how_far(account)));
        let endings: Vec<Ending> = told.iter().map(|account| ending(account, at, music)).collect();
        for (account, ending) in told.iter().zip(&endings) {
            lines.extend(reading_lines(account, ending, &keys, at, music)?);
        }
        summary.get_or_insert_with(|| summed(&told, &endings));
    }
    Ok(Trace { summary: summary.unwrap_or_default(), lines })
}

/// The lines about one reading asked about.
fn reading_lines(
    account: &ChordAccount,
    ending: &Ending,
    keys: &KeyAccounts,
    at: usize,
    music: Music,
) -> Result<Vec<String>, Box<dyn Error>> {
    let reading = &account.reading;
    let mut lines = vec![format!(
        "Reading: {} ({}), at {}:",
        words::reading_over_bass(reading),
        words::notes_of(reading.chord()),
        music.place(at)
    )];
    let mut told = chord::begun(reading, &account.begun, music);
    let key = keys::key_told(account, (keys, "this reading"), music)?;
    told.extend(key);
    told.push(ending.summary.clone());
    told.extend(ending.more.iter().cloned());
    lines.extend(told.into_iter().map(|line| format!("- {line}")));
    Ok(lines)
}

/// The summary of the readings that one name goes for.
fn summed(told: &[ChordAccount], endings: &[Ending]) -> String {
    match endings {
        [only] => only.summary.clone(),
        several => {
            let one = |(account, ending): (&ChordAccount, &Ending)| {
                format!("{}: {}", words::notes_of(account.reading.chord()), ending.summary)
            };
            let each: Vec<String> = told.iter().zip(several).map(one).collect();
            format!("The figure stands for {} chords. {}", several.len(), each.join(" "))
        }
    }
}

/// How far a reading came: to its last step, and for one that was dropped, to its last slice.
fn how_far(account: &ChordAccount) -> (usize, usize) {
    match &account.end {
        End::Offered { .. } => (4, 0),
        End::LeftOut(_) => (3, 0),
        End::GivenAs(_) | End::NamedAs(_) => (2, 0),
        End::Lost(loss) => (1, loss.at),
        End::NeverBegun(_) => (0, 0),
    }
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

/// Returns the first reading named, as `labels_bearing` finds them.
pub fn label_named(name: &str, default: Label, search: &ScoreSearch) -> Option<Label> {
    labels_bearing(name, default, (search, &[])).into_iter().next()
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
        let own = interpreters.iter().flat_map(|interpret| interpret(key, chord));
        let functions = own.chain(interpret_within_degrees(key, chord));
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
