//! What each rule found in deciding one tonicization, in words.

use super::rules::{APPLIED_CHORDS, BRIEF_KEY_AREA};
use super::{Notation, Tonicization};
use crate::readers::Finding;
use crate::theory::label::Label;

/// Returns what each rule found for a tonicization of a reading, given as its chords in order.
pub fn trace_tonicization(tonicization: &Tonicization, chords: &[Label]) -> Vec<Finding> {
    let within = &chords[tonicization.first..=tonicization.last];
    let is_written_in_home = |chord: &&Label| chord.key == tonicization.home;
    let written_in_home: Vec<&Label> = within.iter().filter(is_written_in_home).collect();
    let applied = (!written_in_home.is_empty()).then(|| applied_finding(tonicization, &written_in_home));
    let area = (tonicization.notation == Notation::BriefKeyArea).then(|| area_finding(tonicization, within));
    applied.into_iter().chain(area).collect()
}

/// Says which chords the reading writes relative to the tonicized key while it stays in its own key.
fn applied_finding(tonicization: &Tonicization, chords: &[&Label]) -> Finding {
    let (home, key) = (tonicization.home.name(), tonicization.key.name());
    let figures = |applied: bool| -> Vec<String> {
        let wanted = chords.iter().filter(|chord| chord.tonicized.is_some() == applied);
        wanted.map(|chord| chord.figure()).collect()
    };
    let (applied, tonics) = (figures(true), figures(false));
    let verb = if applied.len() == 1 { "is" } else { "are" };
    let mut found = format!(
        "{} in {home} {verb} applied to {key}, the key of {}",
        applied.join(", "),
        tonicization.degree()
    );
    if let Some(tonic) = tonics.first() {
        found.push_str(&format!(
            "; the {tonic} that follows is the tonic triad of {key} in root position, \
             reached from a root-position dominant of {key}"
        ));
    }
    Finding::new(APPLIED_CHORDS.id, found)
}

/// Says that the reading leaves its key for the tonicized key, comes back at once and confirms nothing between.
fn area_finding(tonicization: &Tonicization, chords: &[Label]) -> Finding {
    let (home, key) = (tonicization.home.name(), tonicization.key.name());
    let in_key = chords.iter().filter(|chord| chord.key == tonicization.key).count();
    let count = if in_key == 1 { "one chord".to_string() } else { format!("{in_key} chords") };
    Finding::new(
        BRIEF_KEY_AREA.id,
        format!(
            "the reading leaves {home} for {key} and is back in {home} after {count}; \
             {key} is not confirmed there: no root-position V or V7 goes to the root-position tonic triad \
             of {key} and then on to a chord on another root in {key}"
        ),
    )
}
