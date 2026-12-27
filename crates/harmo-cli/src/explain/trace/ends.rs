//! What the trace says of the step at which a reading ended on every way to it, or that it is offered.

use super::keys::chord_from;
use super::words::{self, Music, listed, listed_or, listed_to};
use crate::reasons::chord::{dropped, kept_out, suggested, unsuggested};
use crate::reasons::key::no_sign;
use crate::reasons::offering::{not_offered, offered};
use harmo::account::{
    ChordAccount, End, KeptOutAfter, Loss, Lost, NeverBegun, Refused, RefusedBy, Suggested,
};
use harmo::conditions as c;
use harmo::engine::decision::Reason;
use harmo::engine::parents::opens::KeptOut;
use harmo::engine::search::decisions::DropReason;
use harmo::rules::grounds::ChordHeld;
use harmo::rules::key::sign::NoSign;
use harmo::theory::chord::Chord;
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
pub fn ending(account: &ChordAccount, at: usize, music: Music) -> Ending {
    let reading = &account.reading;
    match &account.end {
        End::Offered { place, why, turns, .. } => {
            let latest = account.begun.last().map(|beginning| beginning.at);
            let why = offered(why, (reading, *turns, latest), at, music).cited();
            Ending { summary: format!("It is offered, in place {}: {why}.", place + 1), more: vec![] }
        }
        End::LeftOut(reasons) => {
            let mut each: Vec<String> = Vec::new();
            for why in reasons
                .iter()
                .map(|left| not_offered(&left.why, (reading, Some(left.since)), at, music).cited())
            {
                if !each.contains(&why) {
                    each.push(why);
                }
            }
            let untold = shorten(&mut each, |more| format!("For others it fails for {more}."));
            let summary = format!(
                "Interpretations that go on give the moment this reading, but it is not offered: {}.",
                each.remove(0)
            );
            let more = each.iter().map(|why| {
                format!(
                    "Other interpretations give it too, and theirs is not offered for another reason: {why}."
                )
            });
            let more = more.chain(untold).collect();
            Ending { summary, more }
        }
        End::GivenAs(others) => {
            let others: Vec<String> = others.iter().map(words::reading_over_bass).collect();
            let summary = match others.is_empty() {
                true => "Interpretations with its chord go on, but none gives the moment this reading."
                    .to_string(),
                false => format!(
                    "Interpretations that go on hear its chord in {} here, but over another bass: {}.",
                    words::key(reading.key),
                    listed(&others)
                ),
            };
            Ending { summary, more: vec![] }
        }
        End::NamedAs(named) => {
            // Over which bass it is heard there doesn't matter.
            let in_root = |label: &Label| words::reading(&Label { inversion: 0, ..*label });
            let named: Vec<String> = named.iter().map(in_root).collect();
            let key = words::key(reading.key);
            let summary = match named.is_empty() {
                true => format!(
                    "Interpretations that heard its chord in {key} go on, but none gives the moment this reading."
                ),
                false => format!(
                    "Interpretations that go on heard its chord in {key} at first, but before it ends each of them names it in another \
                     key: {}. A reading is offered only as the chord is named by its end.",
                    listed(&named)
                ),
            };
            Ending { summary, more: vec![] }
        }
        End::Lost(loss) => {
            let mut each = lost(loss, at, music);
            let place = music.place(loss.at);
            let untold = shorten(&mut each, |more| {
                format!(
                    "Other interpretations end at {place} for {more}, which concern other chords or keys."
                )
            });
            let mut each = each.into_iter();
            let first = each.next().unwrap_or_default();
            let summary = match loss.at == at {
                true => format!("Every interpretation with this reading ends at the moment itself: {first}."),
                false => {
                    format!(
                        "The last interpretations that gave the moment this reading end at {place}: {first}."
                    )
                }
            };
            let more = each.map(|why| format!("Others end there too: {why}.")).chain(untold).collect();
            Ending { summary, more }
        }
        End::NeverBegun(never) => never_begun(never, reading, at, music),
    }
}

/// What dropped the interpretations lost at a slice, a clause for each rule and chord: those that dropped the most first.
fn lost(loss: &Loss, moment: usize, music: Music) -> Vec<String> {
    let mut rules: Vec<(&str, usize, Chord, Option<Label>)> = Vec::new();
    let mut told: Vec<String> = Vec::new();
    for Lost { why, reading, start, change, .. } in &loss.dropped {
        let of_key = match why {
            DropReason::Chord(_) => None,
            DropReason::Opening(_) | DropReason::Key(_) => Some(*reading),
        };
        let rule = (why.rule(), *start, reading.chord(), of_key);
        if rules.contains(&rule) {
            continue;
        }
        rules.push(rule);
        let held = chord_from(ChordHeld { chord: reading.chord(), start: *start }, loss.at, music);
        let named = of_key.map_or(String::new(), |reading| format!(", as {},", words::reading(&reading)));
        let why = dropped(*why, (reading, Some(*start), *change), loss.at, music).cited();
        told.push(match *start > moment {
            true => format!(
                "by then they had gone on to {held}, and that chord{named} is ruled out. {}",
                words::capitalized(&why)
            ),
            false => format!("{held}{named} is ruled out. {}", words::capitalized(&why)),
        });
    }
    told
}

/// Leaves the first few of the reasons given at one step, and says with `tell` that there were "one more reason" or so many.
fn shorten(each: &mut Vec<String>, tell: impl Fn(String) -> String) -> Option<String> {
    let untold = each.len().saturating_sub(REASONS_TOLD);
    each.truncate(REASONS_TOLD);
    match untold {
        0 => None,
        1 => Some(tell("one more reason".to_string())),
        _ => Some(tell(format!("{untold} more reasons"))),
    }
}

/// Tells the reason that dropped the most of the interpretations lost at a slice, and whether there were others.
fn mostly_lost(loss: &Loss, music: Music) -> String {
    let each = lost(loss, loss.at, music);
    let among = if each.len() > 1 { ". Others end there for other reasons" } else { "" };
    each.first().map_or(String::new(), |why| format!(": {why}{among}"))
}

fn never_begun(never: &NeverBegun, reading: &Label, at: usize, music: Music) -> Ending {
    let mut each: Vec<String> =
        never.refused.iter().flat_map(|refused| refusal(refused, never, reading, at, music)).collect();
    if let Some(loss) = &never.lost_before {
        let why = mostly_lost(loss, music);
        each.insert(
            0,
            format!(
                "Interpretations heard this chord in this key before, but the last of them end at {}{why}.",
                music.place(loss.at)
            ),
        );
    }
    let key = words::key(reading.key);
    let summary = match never.in_other_keys.is_empty() {
        true => "No interpretation hears this chord here.".to_string(),
        false => {
            let mut others: Vec<String> = never.in_other_keys.iter().map(words::reading).collect();
            others.sort();
            others.dedup();
            format!(
                "Interpretations hear this chord here, but none hears it in {key}. They hear it as {}.",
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
    moment: usize,
    music: Music,
) -> Vec<String> {
    let place = music.where_sounding(*at);
    let key = words::key(reading.key);
    let suggests = |by: &Suggested| {
        let by = suggested(by, music);
        format!("At {place}, the notes suggest {}: {}", words::chord(reading.chord()), by.cited())
    };
    match by {
        // A chord that goes on from before needs no notes here to suggest it.
        RefusedBy::Unsuggested(_) if *at == moment && never.refused.len() > 1 => vec![],
        RefusedBy::Unsuggested(missed) => {
            vec![format!("At {place}, {}.", unsuggested(missed, reading, *at, music).cited())]
        }
        RefusedBy::Unnamed(by) => {
            vec![format!("{}. But {key} has no such chord {}.", suggests(by), words::cited(&c::VOCABULARY))]
        }
        RefusedBy::Unentered(by, held, why) => {
            let why = kept_out(KeptOut::NotAdmitted(*why), reading, music).cited();
            vec![format!(
                "{}. But the music cannot enter {key} with it from {}: {why}.",
                suggests(by),
                keys(held)
            )]
        }
        RefusedBy::Tried { by, kept_out: after, opens, dropped } => {
            let goes_on = |after: &&KeptOutAfter| {
                after.why != KeptOut::BeginsAgain
                    || (never.in_other_keys.is_empty() && after.keys.contains(&reading.key))
            };
            let mut lines: Vec<String> =
                after.iter().filter(goes_on).flat_map(|after| not_begun(after, reading, music)).collect();
            if *opens > 0 {
                let loss = Loss { at: *at, dropped: dropped.clone() };
                lines.insert(0, format!("it is dropped at once{}", mostly_lost(&loss, music)));
            }
            let untold = shorten(&mut lines, |more| {
                let place = music.place(*at);
                format!("At {place}, it does not begin in {key} after other interpretations for {more}.")
            });
            let Some((first, others)) = lines.split_first() else { return vec![] };
            let mut said = vec![format!("{}. But in {key} {first}.", suggests(by))];
            said.extend(others.iter().map(|other| format!("At {}, in {key}, {other}.", music.place(*at))));
            said.extend(untold);
            said
        }
    }
}

/// Why a chord doesn't begin in the key of a reading after some interpretations: one clause, or where no sign brings the key in,
/// one for each kind of key held.
fn not_begun(after: &KeptOutAfter, reading: &Label, music: Music) -> Vec<String> {
    let held = if after.keys.is_empty() { String::new() } else { format!(" after {}", keys(&after.keys)) };
    if after.signs.is_empty() {
        return vec![format!("it does not begin{held}, as {}", kept_out(after.why, reading, music).cited())];
    }
    let mut alike: Vec<(NoSign, Vec<Key>)> = Vec::new();
    for &(key, why) in &after.signs {
        match alike.iter_mut().find(|(other, _)| *other == why) {
            Some((_, keys)) => keys.push(key),
            None => alike.push((why, vec![key])),
        }
    }
    let told = |(why, held): (NoSign, Vec<Key>)| {
        format!("it does not begin, as {}", no_sign(reading.key, &held, why).cited())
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
