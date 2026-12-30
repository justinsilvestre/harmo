//! Chords that have work of their own from one chord to the next, and yet lie within another chord over a longer span.

use super::groups::Group;
use super::rules::{TONIC_UNTIL_CLOSE, WITHIN_DOMINANT, WITHIN_PREDOMINANT};
use super::voice_leading::{
    is_applied_to, is_augmented_sixth, is_dominant, is_part_of, is_predominant, is_same_chord,
    is_strong_dominant, is_tonic, moves_by_step,
};
use super::{Decoration, How, LONGEST_BETWEEN, Music};
use crate::readers::Finding;
use crate::theory::label::Label;

/// The chords between two statements of a tonic that goes on beneath them, since nothing closes before it is back
/// (`rules::TONIC_UNTIL_CLOSE`). `from` is the last chord that states the tonic before them.
pub(super) fn within_tonic(music: &Music, from: usize) -> Vec<Decoration> {
    let Some(around) = Tonics::around(music, from) else { return vec![] };
    if music.closes_between(&around.before, &around.between)
        || around.closes_on_return()
        || around.alternates_with_stronger_dominant()
    {
        return vec![];
    }
    let found = [Finding::new(TONIC_UNTIL_CLOSE.id, around.why_it_goes_on())];
    let main = (from, around.known_by());
    let decorating = music.decorate(&around.between, main, How::BetweenStatements, &found);
    decorating.into_iter().filter(|one| !is_tonic(music.label(one.chord))).collect()
}

/// Two statements of a tonic, each with all its forms, and the chords between them.
struct Tonics<'a> {
    music: &'a Music<'a>,
    before: Group,
    between: Group,
    after: Group,
}

impl<'a> Tonics<'a> {
    fn around(music: &'a Music, from: usize) -> Option<Tonics<'a>> {
        let states = |chord: usize| states_tonic(music.label(chord));
        let is_same_key = |chord: usize| music.label(chord).key == music.label(from).key;
        let to = (from + 1..music.chords.len()).find(|&chord| states(chord) || !is_same_key(chord))?;
        let is_framed = states(from) && states(to) && is_same_key(to) && music.is_unbroken(from, to);
        let stands_between = (from + 1..to).any(|chord| !is_tonic(music.label(chord)));
        if !is_framed || !stands_between || music.time_between(from + 1, to) > LONGEST_BETWEEN {
            return None;
        }
        let (first, last) = (music.group_of(from).first, music.group_of(to).last);
        let last = (to..=last).take_while(|&chord| states(chord)).last()?;
        let group = |first, last| Group::of(music.chords, first, last);
        Some(Tonics {
            music,
            before: group(first, from),
            between: group(from + 1, to - 1),
            after: group(to, last),
        })
    }

    fn between(&self) -> impl Iterator<Item = &Label> {
        self.between.members().map(|chord| self.music.label(chord))
    }

    /// Whether a phrase or cadence ends on the tonic that comes back, over its root and from the root of its dominant.
    fn closes_on_return(&self) -> bool {
        self.is_reached_from_strong_dominant()
            && self.music.label(self.after.first).inversion == 0
            && self.music.is_ending(&self.after)
    }

    fn is_reached_from_strong_dominant(&self) -> bool {
        is_strong(self.music.label(self.between.last))
    }

    /// Whether the chord between is a dominant that alternates with the tonic, stronger and no shorter than the tonic on both
    /// sides, so that it is the tonic that lies within the dominant.
    fn alternates_with_stronger_dominant(&self) -> bool {
        let music = self.music;
        let (first, last) = (self.before.first, self.after.last);
        let is_dominant_beside = |left: usize, right: usize, dominant: usize| {
            right < music.chords.len() && music.is_unbroken(left, right) && is_dominant(music.label(dominant))
        };
        let alternates = (first > 0 && is_dominant_beside(first - 1, first, first - 1))
            || is_dominant_beside(last, last + 1, last + 1);
        let is_lighter =
            |tonic: &Group| tonic.level < self.between.level && !tonic.is_longer_than(&self.between);
        alternates
            && self.between().all(is_dominant)
            && self.between().any(is_strong)
            && is_lighter(&self.before)
            && is_lighter(&self.after)
    }

    /// The chord whose beginning decides. Where a dominant in root position stands between, the whole of the returning tonic
    /// must have been heard, since a phrase can end anywhere in it.
    fn known_by(&self) -> usize {
        if self.between().any(is_strong) { self.after.last + 1 } else { self.after.first }
    }

    fn why_it_goes_on(&self) -> String {
        let name = |chord| self.music.named(chord);
        let (tonic, back) = (name(self.before.last), name(self.after.first));
        let dominant = name(self.between.last);
        let nothing_closes = if !self.is_reached_from_strong_dominant() {
            "no dominant leads there from its root, as one would to close a phrase".to_string()
        } else if self.music.label(self.after.first).inversion > 0 {
            format!(
                "though {dominant} leads there from its root, the tonic isn't over its own, as at a close"
            )
        } else {
            format!("though {dominant} leads there from its root, no phrase or cadence ends with it")
        };
        format!("the music goes from {tonic} to {back} without leaving the key, and {nothing_closes}")
    }
}

/// Whether a chord is a tonic that can go on beneath others, over its root or its third. Over its fifth it mostly stands for
/// the dominant, and over its seventh it leads on.
fn states_tonic(label: &Label) -> bool {
    is_tonic(label) && label.inversion < 2
}

/// Whether a chord is the dominant of the key over its root.
fn is_strong(label: &Label) -> bool {
    is_dominant(label) && is_strong_dominant(label)
}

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
    let is_within_dominant = is_dominant(before) && opens.key == before.key && leads_to_dominant(opens);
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
