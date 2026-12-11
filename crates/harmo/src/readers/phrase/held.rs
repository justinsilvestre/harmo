//! The phrase division held after each slice, from the cadences of the reading held after it.

use super::Evidence;
use super::listener::PhraseListener;
use crate::heard::Heard;
use crate::readers::cadence::Cadence;

/// Returns the slices of the phrase endings held after each slice, given what is heard after each slice
/// and the cadences of the reading held then. A division is held on nothing beyond the end of its slice.
pub fn ending_slices_held<'a>(
    moments: impl Iterator<Item = Heard<'a>>,
    cadences_held: &[Vec<Cadence>],
    evidence: Evidence,
) -> Vec<Vec<usize>> {
    let mut hearing: Option<(&[Cadence], PhraseListener)> = None;
    let mut held = Vec::with_capacity(cadences_held.len());
    for (heard, cadences) in moments.zip(cadences_held) {
        // Successive slices mostly hold the same cadences, and with them the same division, which is
        // extended by the music heard since. Other cadences are heard from the start.
        let current = hearing.take().filter(|(heard_cadences, _)| *heard_cadences == cadences.as_slice());
        let (_, mut listener) = current.unwrap_or_else(|| (cadences, PhraseListener::new(evidence)));
        listener.hear(&heard, cadences, heard.now());
        held.push(listener.endings_held(&heard));
        hearing = Some((cadences, listener));
    }
    held
}
