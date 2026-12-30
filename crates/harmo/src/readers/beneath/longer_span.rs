//! Chords that have work of their own from one chord to the next, and yet lie within another chord over a longer span.

mod tonic;

use super::rules::{WITHIN_DOMINANT, WITHIN_PREDOMINANT};
use super::voice_leading::{
    is_applied_to, is_augmented_sixth, is_dominant, is_part_of, is_predominant, is_same_chord, moves_by_step,
};
use super::{Decoration, How, Music};
use crate::readers::Finding;
use crate::theory::label::Label;
use tonic::is_strong;
pub(super) use tonic::within_tonic;

/// One chord between two statements of a chord that prepares the dominant, or of the dominant itself
/// (`rules::WITHIN_PREDOMINANT`, `rules::WITHIN_DOMINANT`).
pub(super) fn within_other_chord(music: &Music, main: usize) -> Vec<Decoration> {
    let Some([from, one, to]) = music.groups.get(main..main + 3) else { return vec![] };
    let (before, after) = (music.label(from.last), music.label(to.first));
    let is_framed = is_same_chord(before, after) && music.is_unbroken(from.last, to.first);
    let is_other = !one.members().any(|chord| is_part_of(music.label(chord), before));
    if !is_framed || music.closes_between(from, one) || !is_other || one.is_longer_than(from) {
        return vec![];
    }
    let (opens, closes) = (music.label(one.first), music.label(one.last));
    let is_smooth = moves_by_step(before, opens) && moves_by_step(closes, after);
    let is_within_predominant = is_predominant(before) && one.level < from.level && is_smooth;
    let gains_root = is_strong(after) && !from.members().any(|chord| is_strong(music.label(chord)));
    let is_within_dominant =
        is_dominant(before) && opens.key == before.key && leads_to_dominant(opens) && !gains_root;
    let (rule, because) = match (is_within_predominant, is_within_dominant) {
        (true, _) => (WITHIN_PREDOMINANT, "on a weaker beat, no longer, and with its bass moving by step"),
        (_, true) => {
            (WITHIN_DOMINANT, "both the dominant, leads back to the second and is no longer than the first")
        }
        _ => return vec![],
    };
    let says = format!(
        "{} stands between {} and {}, {because}",
        music.named(one.first),
        music.named(from.last),
        music.named(to.first)
    );
    music.decorate(one, (from.last, to.first), How::BetweenStatements, &[Finding::new(rule.id, says)])
}

fn leads_to_dominant(label: &Label) -> bool {
    is_predominant(label) || is_augmented_sixth(label) || is_applied_to(label, label.key.tonic + 1)
}
