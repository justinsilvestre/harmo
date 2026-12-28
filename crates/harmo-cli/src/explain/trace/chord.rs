//! What the trace says of the places where the chord of a reading began, on the ways to the interpretations that give it.

use super::words::{self, Music, one_of_places};
use crate::reasons::Told;
use crate::reasons::chord::{gives_way, suggested};
use crate::reasons::key::let_in;
use harmo::account::Beginning;
use harmo::account::{Lost, OpensBy};
use harmo::engine::parents::opens::KeyLetIn;
use harmo::rules::key::sign::Sign;
use harmo::theory::label::Label;

/// The most places told at length.
const PLACES_TOLD: usize = 3;

/// Says where the chord of a reading began on every way to it, the earliest first, and by which notes.
pub fn begun(reading: &Label, begun: &[Beginning], music: Music) -> Vec<String> {
    let (told, others) = begun.split_at(begun.len().min(PLACES_TOLD));
    let line = |(i, beginning): (usize, &Beginning)| {
        let line = began(reading, beginning, music);
        let names_alike = |other: &Beginning| other.reading.chord() == beginning.reading.chord();
        let is_same_chord = i.checked_sub(1).is_none_or(|before| names_alike(&told[before]));
        match i.checked_sub(1).map(|before| told[before].at == beginning.at) {
            _ if beginning.reading.chord() != reading.chord() => {
                format!(
                    "Some interpretations that give this reading of the moment hear another chord. At {line}"
                )
            }
            Some(true) if !is_same_chord => {
                format!("In other interpretations another chord begins there: at {line}")
            }
            None => format!("At {line}"),
            Some(true) => format!("In other interpretations it begins there under another name: at {line}"),
            Some(false) => format!("In other interpretations the chord begins at another place: at {line}"),
        }
    };
    let mut lines: Vec<String> = told.iter().enumerate().map(line).collect();
    let mut others: Vec<usize> = others.iter().map(|beginning| beginning.at).collect();
    others.dedup();
    others.retain(|at| told.iter().all(|beginning| beginning.at != *at));
    if !others.is_empty() {
        lines.push(format!("In others again, the chord begins at {}.", one_of_places(&others, music)));
    }
    lines
}

fn began(reading: &Label, beginning: &Beginning, music: Music) -> String {
    let Beginning { at, reading: first, .. } = beginning;
    let is_same =
        (first.key, first.tonicized, first.chord()) == (reading.key, reading.tonicized, reading.chord());
    let renamed = match is_same {
        true => String::new(),
        false if first.chord() != reading.chord() => format!(", as {}", words::reading(first)),
        false => format!(", named {} at first", words::reading(first)),
    };
    let why = suggested(&beginning.by, music).cited();
    let lead =
        format!("{}, {} begins{renamed}: {why}", music.where_sounding(*at), words::chord(first.chord()));
    let mut told: Vec<String> = Vec::new();
    // The reason for which it began on the most ways.
    if let Some((opens, _)) = beginning.opens.first() {
        told.extend(opened(opens, first, (&beginning.in_place_of, *at), music).iter().map(Told::cited));
    }
    let told = told.iter().map(|said| words::capitalized(said));
    std::iter::once(lead).chain(told).collect::<Vec<_>>().join(". ") + "."
}

/// Why a chord may begin in its key, where that takes more than the key held.
fn opened(
    OpensBy { opens, sign }: &OpensBy,
    reading: &Label,
    (in_place_of, at): (&[Lost], usize),
    music: Music,
) -> Vec<Told> {
    let key = match opens.key {
        KeyLetIn::Held | KeyLetIn::InPlay | KeyLetIn::Sign(Sign::Held) => None,
        KeyLetIn::FirstChord | KeyLetIn::Sign(_) => Some(let_in(opens.key, reading, (sign.as_ref(), music))),
    };
    gives_way(opens.before, (in_place_of, at), music).into_iter().chain(key).collect()
}
