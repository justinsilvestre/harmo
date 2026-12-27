//! What the trace says of the readings offered: each under how its key stands, with where its chord began and why it is offered.

use super::keys::key_told;
use super::words::{self, Music, capitalized, listed_or};
use crate::reasons::offering::offered;
use harmo::account::{ChordAccounts, End};
use harmo::engine::key::account::KeyAccounts;
use harmo::theory::label::Label;
use std::error::Error;

/// The heading of the readings in keys that the interpretations they are offered from don't hold.
const IN_NO_KEY_HELD: &str = "- Each of the readings below is another name, in a key that is not in play, of a chord that an interpretation hears:";

/// Lists the readings offered of slice `at`, those of one key together, each with its place in the order.
pub fn offered_lines(
    (accounts, keys): (&ChordAccounts, &KeyAccounts),
    music: Music,
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut groups: Vec<(Option<String>, Vec<String>)> = Vec::new();
    let readings: Vec<Label> = accounts.offered().map(|given| given.label()).collect();
    for reading in &readings {
        let account = accounts.of(*reading)?;
        let End::Offered { place, given, .. } = &account.end else { continue };
        let key = key_told(&account, (keys, "the readings below"), music)?
            .map(|(clause, condition)| format!("- {clause} {}:", words::cited(&condition)));
        let mut places: Vec<usize> = account.begun.iter().map(|beginning| beginning.at).collect();
        places.dedup();
        let places: Vec<String> = places.into_iter().map(|at| music.place(at)).collect();
        let places = match places.as_slice() {
            [first, .., last] if places.len() > 3 => {
                format!("one of {} places from {first} to {last}", places.len())
            }
            places => listed_or(places),
        };
        let line = format!(
            "  {}. {} ({} over {}): its chord begins at {places}. {}.",
            place + 1,
            words::reading(reading),
            words::notes_of(reading.chord()),
            words::pitch(reading.bass()),
            capitalized(&offered(&given.why(), reading, music).cited())
        );
        match groups.iter_mut().find(|(other, _)| *other == key) {
            Some((_, lines)) => lines.push(line),
            None => groups.push((key, vec![line])),
        }
    }
    let told = |(key, readings): (Option<String>, Vec<String>)| {
        std::iter::once(key.unwrap_or_else(|| IN_NO_KEY_HELD.to_string())).chain(readings)
    };
    Ok(groups.into_iter().flat_map(told).collect())
}
