//! A check of the accounts of keys (`engine::key::account`) on whole pieces: whether every step of the search, called again,
//! gives the keys that the search kept; whether each event told of a reading offered is in the notes and in the search's
//! own hypotheses; and how long both take.

use harmo::engine::key::account::{By, KeyAccounts, KeyEvent, KeyStanding, Stands};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::offered_given_at;
use harmo::rules::grounds::{ChordHeld, HeardNote};
use harmo::rules::key::in_play::{
    Heard, RaisedSixth, Sign, Signed, goes_on_in, is_tonic_triad, raised_sixth_rises, sign_of_new_key,
};
use harmo::rules::key::sign::is_dominant_of;
use harmo::score::slicing::Slice;
use harmo::theory::key::{Key, Mode};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};
use std::time::Instant;

/// What the check found in one piece.
#[derive(Debug, Default, Serialize)]
pub struct Checked {
    pub piece: String,
    pub slices: usize,
    /// The hypotheses whose keys were formed again, and those where they differ from those kept.
    pub hypotheses: usize,
    pub differ: usize,
    /// The readings offered at the moments taken, those whose key is in play in some interpretation that gives them, and those
    /// whose interpretations came to it by more than one event.
    pub readings: usize,
    pub in_play: usize,
    pub several_events: usize,
    /// The different events told, and by kind.
    pub events: usize,
    pub kinds: BTreeMap<String, usize>,
    /// The events for which a claim they make fails, each described.
    pub untrue: Vec<String>,
    /// The bytes kept for what every history heard at once.
    pub bytes_by_all: usize,
    pub search_seconds: f64,
    /// The time to form the keys of every hypothesis again.
    pub check_seconds: f64,
    /// The time to find the events of the readings offered at the moments taken, and the most that one took.
    pub account_seconds: f64,
    pub most_seconds: f64,
    /// The slice of that one.
    pub slowest: usize,
    pub moments: usize,
}

/// Checks a piece, given by its name and slices, with the keys of the readings offered every `apart` slices.
pub fn probe(
    (id, slices): (&str, &[Slice]),
    (rules, offers): (&RuleSet, &OfferConfig),
    apart: usize,
) -> Checked {
    let start = Instant::now();
    let analysis = analyze(slices, rules, &offers.engine);
    let search_seconds = start.elapsed().as_secs_f64();
    let layers = &analysis.layers;
    let accounts = KeyAccounts::new(layers, slices);
    let start = Instant::now();
    let all = (0..layers.key.len() as u32).map(KeyHypothesisId::new);
    let differ = all.filter(|&hypothesis| accounts.check(hypothesis).is_err()).count();
    let check_seconds = start.elapsed().as_secs_f64();
    let bytes_by_all = layers.keys_heard.iter().map(|heard| heard.by_all.size()).sum();
    let mut checked = Checked {
        piece: id.to_string(),
        slices: slices.len(),
        hypotheses: layers.key.len(),
        differ,
        bytes_by_all,
        search_seconds,
        check_seconds,
        ..Checked::default()
    };
    drop(accounts);
    let mut seen: HashSet<KeyEvent> = HashSet::new();
    for at in (0..slices.len()).step_by(apart) {
        // Each moment is explained on its own, as `harmo explain` does.
        let accounts = KeyAccounts::new(layers, slices);
        checked.moments += 1;
        for (given, _) in offered_given_at(&analysis, slices, at, offers) {
            checked.readings += 1;
            let start = Instant::now();
            let found = accounts.of(&given.givers(), given.label().key.tonic);
            let seconds = start.elapsed().as_secs_f64();
            checked.account_seconds += seconds;
            if seconds > checked.most_seconds {
                (checked.most_seconds, checked.slowest) = (seconds, at);
            }
            let Ok(standings) = found else { continue };
            checked.in_play += usize::from(standings.iter().any(|standing| standing.stands.is_some()));
            let events: HashSet<&KeyEvent> =
                standings.iter().flat_map(|standing| standing.latest.events.iter()).collect();

            checked.several_events += usize::from(
                events.len() > 1 || standings.iter().any(|standing| standing.latest.stood_before),
            );
            for standing in &standings {
                if let Err(what) = agrees(standing) {
                    checked.untrue.push(format!("slice {at}, {}: {what}", given.label().figure()));
                }
            }
            for event in events {
                if seen.insert(event.clone()) {
                    *checked.kinds.entry(kind(event)).or_default() += 1;
                    checked.untrue.extend(fails(event, slices).map(|what| format!("{event:?}: {what}")));
                }
            }
        }
    }
    checked.events = seen.len();
    checked
}

/// Whether the rule of a sign decides the same when it hears only the notes that the sign gives, after the same dominant
/// and in the same chord.
fn stands_by_its_notes(event: &KeyEvent, signed: &Signed, slices: &[Slice]) -> bool {
    let notes = signed.notes();
    let places = || notes.iter().map(|note| note.slice());
    let from = places().min().unwrap_or(event.at).min(event.at.saturating_sub(1));
    let until = places().max().unwrap_or(event.at).max(event.at);
    let given = |at: usize| Slice {
        notes: notes.iter().filter(|note| note.slice() == at).map(|note| *note.note(slices)).collect(),
        ..slices[at].clone()
    };
    let only: Vec<Slice> = (from..=until).map(given).collect();
    let (key, held, index) = (event.key, event.held, event.at - from);
    if let Signed::Subtonic(RaisedSixth::Rises { .. }) = signed {
        // The minor key may be a local tonic, which the event does not name.
        return raised_sixth_rises(Key::new(key.tonic + 2, Mode::Minor), &only, index);
    }
    let Some(ChordHeld { chord, .. }) = event.heard else { return false };
    let bass = if signed.sign() == Sign::TonicSixFour { key.tonic + 1 } else { chord.root };
    let heard = Heard { chord, members: 0b1111, bass, slices: &only, index };
    let lead = signed.dominant();
    match signed {
        Signed::Return(_) => goes_on_in(key, held, lead, &heard).is_some(),
        Signed::Subtonic(RaisedSixth::InSubdominant(_)) => {
            lead.is_some_and(|lead| lead.goal == key.tonic) && is_tonic_triad(&heard, key)
        }
        _ => sign_of_new_key(held, None, lead, &heard)
            .is_some_and(|(found, by)| found.tonic == key.tonic && by.sign() == signed.sign()),
    }
}

fn kind(event: &KeyEvent) -> String {
    match &event.by {
        By::Sign(signed, _) => format!("{:?}", signed.sign()),
        By::Settled { for_all: true, .. } => "SettledForAll".to_string(),
        by => format!("{by:?}").split([' ', '(']).next().unwrap_or_default().to_string(),
    }
}

/// Checks that the events of a standing are of its kind and of its key.
fn agrees(standing: &KeyStanding) -> Result<(), String> {
    let Some((key, stands)) = standing.stands else { return Ok(()) };
    if standing.latest.events.is_empty() {
        return Err("a key in play has no event".to_string());
    }
    for event in standing.latest.events.iter() {
        let of_kind = match event.by {
            By::Start => Stands::Opening,
            By::Sign(..) => Stands::Local,
            _ => Stands::Established,
        };
        if of_kind != stands || event.key.tonic != key.tonic {
            return Err(format!("{key:?} stands as {stands:?} by {event:?}"));
        }
    }
    Ok(())
}

/// Checks the claims of an event against the notes: that each note given sounds in its slice, that the dominant is one of
/// the key and comes before its goal, and that the chords stated sound.
fn fails(event: &KeyEvent, slices: &[Slice]) -> Option<String> {
    let sounds = |note: &HeardNote| slices[note.slice()].notes.iter().any(|n| n.tpc == note.tpc());
    let mut notes: Vec<HeardNote> = Vec::new();
    let mut dominant: Option<Option<ChordHeld>> = None;
    match &event.by {
        By::Start | By::SettledAsOpeningTonic { .. } => {}
        By::Sign(signed, before) => {
            notes = signed.notes();
            dominant = signed.dominant().map(|_| *before);
        }
        By::Settled { dominant: before, .. } | By::Cadence(before) => dominant = Some(*before),
        By::Confirmed { cadence } => {
            if cadence.at >= event.at || !matches!(cadence.by, By::Cadence(_)) {
                return Some("the cadence does not come before the group".to_string());
            }
            return fails(cadence, slices);
        }
        By::TookOver { stated, .. } => notes.extend(stated.notes.iter().chain(stated.foreign.iter())),
    }
    if let Some(silent) = notes.iter().find(|note| !sounds(note)) {
        return Some(format!("{silent:?} does not sound"));
    }
    match (dominant, event.heard) {
        (Some(None), _) => return Some("no dominant is found before the chord".to_string()),
        (Some(Some(before)), Some(heard))
            if before.start >= heard.start || !is_dominant_of(before.chord, event.key) =>
        {
            return Some(format!("{before:?} is no dominant before it"));
        }
        _ => {}
    }
    if event.heard.is_some_and(|heard| heard.start > event.at) {
        return Some("the chord begins after the event".to_string());
    }
    let By::Sign(signed, _) = &event.by else { return None };
    let stands = stands_by_its_notes(event, signed, slices);
    (!stands).then(|| "the notes given do not make the sign alone".to_string())
}
