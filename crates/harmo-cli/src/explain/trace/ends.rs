//! What the trace says of the step at which a reading ended on every way to it, or that it is offered.

use super::keys::chord_from;
use super::words::{self, Music, listed, listed_or, listed_to};
use crate::reasons::chord::{dropped, kept_out, suggested, unsuggested};
use crate::reasons::key::no_sign;
use crate::reasons::offering::{not_offered, offered};
use harmo::account::{ChordAccount, End, KeptOutAfter, Loss, Lost, NeverBegun, Refused, RefusedBy};
use harmo::conditions as c;
use harmo::engine::chord::rules::Proposers;
use harmo::engine::parents::opens::KeptOut;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::decisions::DropReason;
use harmo::rules::grounds::ChordHeld;
use harmo::rules::key::sign::SignTest;
use harmo::theory::key::Key;
use harmo::theory::label::Label;

/// The most reasons told of what ended at one step.
const REASONS_TOLD: usize = 3;

/// The most readings of the same chord in other keys named.
const OTHERS_NAMED: usize = 3;

/// How a reading of slice `at` ended: in one sentence or two, and the rest, a line each.
pub struct Ending {
    pub summary: String,
    pub more: Vec<String>,
}

/// Says how a reading of slice `at` ended.
pub fn ending(account: &ChordAccount, at: usize, rules: &RuleSet, music: Music) -> Ending {
    let reading = &account.reading;
    match &account.end {
        End::Offered { place, given, .. } => {
            let why = offered(&given.why(), reading, at, music).cited();
            Ending { summary: format!("It is offered, in place {}: {why}.", place + 1), more: vec![] }
        }
        End::LeftOut(reasons) => {
            let mut each: Vec<String> = Vec::new();
            for why in reasons.iter().map(|(why, _)| not_offered(why, reading, at, music).cited()) {
                if !each.contains(&why) {
                    each.push(why);
                }
            }
            each.truncate(REASONS_TOLD);
            let summary = format!(
                "Interpretations that go on give the moment this reading, but it is not offered: {}.",
                each.remove(0)
            );
            Ending { summary, more: each.iter().map(|why| format!("From others of them: {why}.")).collect() }
        }
        End::GivenAs(others) => {
            let others: Vec<String> = others.iter().map(words::reading_over_bass).collect();
            let summary = match others.is_empty() {
                true => "Interpretations with its chord go on, but none gives the moment this reading."
                    .to_string(),
                false => format!(
                    "Interpretations with its chord go on, but give the moment only {}.",
                    listed(&others)
                ),
            };
            Ending { summary, more: vec![] }
        }
        End::Lost(loss) => {
            let mut each = lost(loss, at, music).into_iter();
            let place = music.place(loss.at);
            let first = each.next().unwrap_or_default();
            let summary = match loss.at == at {
                true => format!("Every interpretation with this reading ends at the moment itself: {first}."),
                false => {
                    format!(
                        "The last interpretations that gave the moment this reading end at {place}: {first}."
                    )
                }
            };
            Ending { summary, more: each.map(|why| format!("Others end there too: {why}.")).collect() }
        }
        End::NeverBegun(never) => never_begun(never, reading, (at, rules), music),
    }
}

/// What dropped the interpretations lost at a slice, a clause for each reason: those that dropped the most first.
fn lost(loss: &Loss, moment: usize, music: Music) -> Vec<String> {
    let mut told: Vec<String> = Vec::new();
    for Lost { why, reading, start, .. } in &loss.dropped {
        let held = chord_from(ChordHeld { chord: reading.chord(), start: *start }, loss.at, music);
        let named = match why {
            DropReason::Chord(_) => held,
            DropReason::Opening(_) | DropReason::Key(_) => format!("{held}, as {},", words::reading(reading)),
        };
        let why = dropped(*why, reading, loss.at, music).cited();
        let says = match *start > moment {
            true => format!("they had gone on to {named}, which is ruled out, as {why}").replace(",,", ","),
            false => format!("{named} is ruled out, as {why}"),
        };
        if !told.contains(&says) {
            told.push(says);
        }
    }
    told.truncate(REASONS_TOLD);
    told
}

fn never_begun(never: &NeverBegun, reading: &Label, (at, rules): (usize, &RuleSet), music: Music) -> Ending {
    let mut each: Vec<String> = never
        .refused
        .iter()
        .flat_map(|refused| refusal(refused, never, reading, (rules, at), music))
        .collect();
    if let Some(loss) = &never.lost_before {
        let why = lost(loss, loss.at, music);
        let why = why.first().map_or(String::new(), |why| format!(": {why}"));
        each.insert(
            0,
            format!(
                "Interpretations heard it so before, and the last of them end at {}{why}.",
                music.place(loss.at)
            ),
        );
    }
    let key = words::key(reading.key);
    let summary = match never.in_other_keys.is_empty() {
        true => "No interpretation hears the moment so.".to_string(),
        false => {
            let mut others: Vec<String> = never.in_other_keys.iter().map(words::reading).collect();
            others.sort();
            others.dedup();
            format!(
                "Interpretations hear the chord, but none in {key}, only as {}.",
                listed_to(&others, OTHERS_NAMED)
            )
        }
    };
    let first = if each.is_empty() { String::new() } else { format!(" {}", each.remove(0)) };
    Ending { summary: format!("{summary}{first}"), more: each }
}

/// What was decided at one slice of a chord in a key that no interpretation holds, a sentence for each reason.
fn refusal(
    Refused { at, by }: &Refused,
    never: &NeverBegun,
    reading: &Label,
    (rules, moment): (&RuleSet, usize),
    music: Music,
) -> Vec<String> {
    let place = music.where_sounding(*at);
    let key = words::key(reading.key);
    let suggests = |by: &Proposers| {
        let by = suggested(&rules.chord.ids_of(*by), reading, *at, music);
        format!("At {place}, the notes suggest {}: {}", words::chord(reading.chord()), by.cited())
    };
    match by {
        // A chord that goes on from before needs no notes here to suggest it.
        RefusedBy::Unsuggested(_) if *at == moment && never.refused.len() > 1 => vec![],
        RefusedBy::Unsuggested(missed) => {
            vec![format!("At {place}, {}.", unsuggested(missed, reading, *at, music).cited())]
        }
        RefusedBy::Unnamed(by) => vec![format!(
            "{}; but no chord of {key} is named so {}.",
            suggests(by),
            words::cited(&c::VOCABULARY)
        )],
        RefusedBy::Unentered(by, held) => {
            let why = kept_out(KeptOut::NotAdmitted, reading, *at, music).cited();
            vec![format!(
                "{}; but the music cannot enter {key} with it from {}: {why}.",
                suggests(by),
                keys(held)
            )]
        }
        RefusedBy::Tried { by, kept_out: after, opens, dropped } => {
            let goes_on = |after: &&KeptOutAfter| {
                after.why != KeptOut::BeginsAgain
                    || (never.in_other_keys.is_empty() && after.keys.contains(&reading.key))
            };
            let mut lines: Vec<String> = after
                .iter()
                .filter(goes_on)
                .flat_map(|after| not_begun(after, reading, *at, music))
                .collect();
            if *opens > 0 {
                let loss = Loss { at: *at, dropped: dropped.clone() };
                let why = lost(&loss, *at, music);
                let why = why.first().map_or(String::new(), |why| format!(": {why}"));
                lines.insert(0, format!("it ends as it begins{why}"));
            }
            lines.truncate(REASONS_TOLD);
            let Some((first, others)) = lines.split_first() else { return vec![] };
            let mut said = vec![format!("{}; but in {key} {first}.", suggests(by))];
            said.extend(others.iter().map(|other| format!("At {}, in {key}, {other}.", music.place(*at))));
            said
        }
    }
}

/// The tests for a sign of a key made from one key held, each with whether it passed.
type Tests = Vec<(SignTest, bool)>;

/// Why a chord doesn't begin in the key of a reading after some interpretations: one clause, or where no sign brings the key in,
/// one for each kind of key held.
fn not_begun(after: &KeptOutAfter, reading: &Label, at: usize, music: Music) -> Vec<String> {
    let held = if after.keys.is_empty() { String::new() } else { format!(" after {}", keys(&after.keys)) };
    if after.signs.is_empty() {
        return vec![format!(
            "it does not begin{held}, as {}",
            kept_out(after.why, reading, at, music).cited()
        )];
    }
    let mut alike: Vec<(&Tests, Vec<Key>)> = Vec::new();
    for (key, tests) in &after.signs {
        match alike.iter_mut().find(|(other, _)| *other == tests) {
            Some((_, keys)) if keys.contains(key) => {}
            Some((_, keys)) => keys.push(*key),
            None => alike.push((tests, vec![*key])),
        }
    }
    let told = |(tests, held): (&Tests, Vec<Key>)| {
        format!("it does not begin, as {}", no_sign(reading.key, &held, tests).cited())
    };
    alike.into_iter().map(told).collect()
}

fn keys(held: &[Key]) -> String {
    let mut names: Vec<String> = Vec::new();
    for name in held.iter().map(|&key| words::key(key)) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    listed_or(&names)
}
