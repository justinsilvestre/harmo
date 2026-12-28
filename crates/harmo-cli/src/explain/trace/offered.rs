//! What the trace says of the readings offered: each under how its key stands, with where its chord began and why it is offered.

use super::keys::key_told;
use super::words::{self, Music, capitalized, one_of_places};
use crate::reasons::offering::offered;
use harmo::account::{ChordAccounts, End};
use harmo::engine::key::account::KeyAccounts;
use harmo::theory::label::Label;
use std::error::Error;

/// The heading of the readings in keys that the interpretations they are offered from don't hold.
const IN_NO_KEY_HELD: &str = "- The readings below are in keys that the interpretations giving them do not take the music to be in. Each is another name \
                              for a chord that one of them hears.";

/// Lists the readings offered of slice `at`, those of one key together, each with its place in the order.
pub fn offered_lines(
    (accounts, keys): (&ChordAccounts, &KeyAccounts),
    at: usize,
    music: Music,
) -> Result<Vec<String>, Box<dyn Error>> {
    let mut groups: Vec<(Option<String>, Vec<String>)> = Vec::new();
    let readings: Vec<Label> = accounts.offered().map(|given| given.label()).collect();
    for reading in &readings {
        let account = accounts.of(*reading)?;
        let End::Offered { place, why, turns, .. } = &account.end else { continue };
        let key = key_told(&account, (keys, "the readings below"), music)?.map(|told| format!("- {told}"));
        let mut places: Vec<usize> = account.begun.iter().map(|beginning| beginning.at).collect();
        places.dedup();
        let latest = places.last().copied();
        let places = one_of_places(&places, music);
        let line = format!(
            "  {}. {} ({} over {}): its chord begins at {places}. {}.",
            place + 1,
            words::reading(reading),
            words::notes_of(reading.chord()),
            words::pitch(reading.bass()),
            capitalized(&offered(why, (reading, *turns, latest), at, music).cited())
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
