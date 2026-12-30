//! Tells which chord and which key go on beneath those ranked first at a moment, for `explain` and the printed table.

use crate::explain::trace::words::Music;
use harmo::output::beneath::BeneathOutput;
use harmo::output::key_beneath::{ChordFromHome, KeyBeneathOutput};
use harmo::readers::beneath::rules::BENEATH_RULES;
use harmo::readers::key_beneath::rules::KEY_BENEATH_RULES;
use harmo::readers::{Finding, ReaderRule};
use harmo::rules::sources::SOURCES;

/// Returns the lines that say which chord goes on beneath, what shows it, by which sources, and from when it is known.
pub fn lines(found: &BeneathOutput, music: Music) -> Vec<String> {
    let known = format!(
        "This can be said once the music has been heard as far as {}, since only the chord that follows shows it. It changes \
         neither the readings offered nor their order.",
        music.place(found.given_slice)
    );
    let mut lines = vec![found.says.clone()];
    lines.extend(found.trace.iter().map(told));
    lines.push(known);
    lines
}

/// Returns the lines that say which home key goes on beneath the key of a slice, what the chord there is from home, what shows
/// it, by which sources, and from when it is known.
pub fn key_lines(found: &KeyBeneathOutput, at: usize, music: Music) -> Vec<String> {
    let known = format!(
        "This can be said once the music has been heard as far as {}. It changes neither the readings offered nor their order.",
        music.place(found.given_slice)
    );
    let named = |chord: &ChordFromHome| {
        let (reading, home) = (&chord.reading, &found.home);
        format!(
            "The chord here is {} in {}, and from home {} in {home}.",
            reading.figure, reading.key, chord.from_home
        )
    };
    let mut lines = vec![found.says.clone()];
    lines.extend(found.chord_at(at).map(named));
    lines.extend(found.trace.iter().map(told));
    lines.push(known);
    lines
}

fn told(finding: &Finding) -> String {
    let rule = BENEATH_RULES
        .iter()
        .chain(KEY_BENEATH_RULES)
        .find(|rule| rule.id == finding.rule)
        .expect("a rule of the reader");
    format!("- {} ({}).", finding.found, cited(rule))
}

/// Names the pages of a rule, each source once: "Kostka, Payne and Almén, pp. 118–120".
fn cited(rule: &ReaderRule) -> String {
    let mut sources: Vec<(&str, Vec<&str>)> = Vec::new();
    for citation in rule.citations {
        let source = SOURCES.iter().find(|source| source.id == citation.source).expect("a source listed");
        let pages = citation.locator.split(" (").next().unwrap_or(citation.locator);
        let pages = pages.trim_start_matches("pp. ").trim_start_matches("p. ");
        match sources.iter_mut().find(|(short, _)| *short == source.short) {
            Some((_, others)) => others.push(pages),
            None => sources.push((source.short, vec![pages])),
        }
    }
    let written = |(short, pages): &(&str, Vec<&str>)| {
        let pages = pages.join(", ");
        let mark = if pages.contains(['–', ',']) { "pp." } else { "p." };
        format!("{short}, {mark} {pages}")
    };
    sources.iter().map(written).collect::<Vec<_>>().join("; ")
}
