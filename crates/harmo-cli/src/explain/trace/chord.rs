//! What the trace says of the places where the chord of a reading began, on the ways to the interpretations that give it.

use super::words::{self, Music, listed_or};
use crate::reasons::Told;
use crate::reasons::chord::{gives_way, suggested};
use crate::reasons::key::let_in;
use harmo::account::Beginning;
use harmo::engine::parents::opens::{KeyLetIn, Opens};
use harmo::engine::ruleset::RuleSet;
use harmo::rules::key::sign::Sign;
use harmo::theory::label::Label;

/// The most places told at length.
const PLACES_TOLD: usize = 3;

/// Says where the chord of a reading began on every way to it, the earliest first, and by which notes.
pub fn begun(reading: &Label, begun: &[Beginning], rules: &RuleSet, music: Music) -> Vec<String> {
    let (told, others) = begun.split_at(begun.len().min(PLACES_TOLD));
    let mut lines: Vec<String> =
        told.iter().map(|beginning| began(reading, beginning, rules, music)).collect();
    let mut others: Vec<usize> = others.iter().map(|beginning| beginning.at).collect();
    others.dedup();
    others.retain(|at| told.iter().all(|beginning| beginning.at != *at));
    let others: Vec<String> = others.into_iter().map(|at| music.place(at)).collect();
    if !others.is_empty() {
        let others = match others.as_slice() {
            [first, .., last] if others.len() > PLACES_TOLD => {
                format!("one of {} later places from {first} to {last}", others.len())
            }
            others => listed_or(others),
        };
        lines.push(format!("On other ways, the chord begins only at {others}."));
    }
    lines
}

fn began(reading: &Label, beginning: &Beginning, rules: &RuleSet, music: Music) -> String {
    let Beginning { at, reading: first, .. } = beginning;
    let is_same =
        (first.key, first.tonicized, first.chord()) == (reading.key, reading.tonicized, reading.chord());
    let renamed = match is_same {
        true => String::new(),
        false => format!(", first as {}", words::reading(first)),
    };
    let by = beginning.by.map(|by| suggested(&rules.chord.ids_of(by), first, *at, music));
    let why = by.map_or(String::new(), |by| format!(": {}", by.cited()));
    let lead =
        format!("At {}, {} begins{renamed}{why}", music.where_sounding(*at), words::chord(first.chord()));
    let mut told: Vec<String> = Vec::new();
    // The reason for which it began on the most ways.
    if let Some((opens, _)) = beginning.opens.first() {
        told.extend(opened(opens, first).iter().map(Told::cited));
    }
    std::iter::once(lead).chain(told).collect::<Vec<_>>().join("; ") + "."
}

/// Why a chord may begin in its key, where that takes more than the key held.
fn opened(opens: &Opens, reading: &Label) -> Vec<Told> {
    let key = match opens.key {
        KeyLetIn::Held | KeyLetIn::InPlay | KeyLetIn::Sign(Sign::Held) => None,
        KeyLetIn::FirstChord | KeyLetIn::Sign(_) => Some(let_in(opens.key, reading.key)),
    };
    gives_way(opens.before).into_iter().chain(key).collect()
}
