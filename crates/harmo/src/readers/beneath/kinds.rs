//! The kinds of decorating chord, each decided by a function that says what it found.

use super::groups::{Group, follows};
use super::rules::{
    BETWEEN_STATEMENTS, FIFTH_TO_SIXTH, OWN_WORK, ROW_OF_SIXTH_CHORDS, SIX_FOUR_DELAYS, TONIC_IN_DOMINANT,
};
use super::voice_leading::{
    falls_a_fifth, goes_to_its_goal, how_the_bass_goes, is_dominant, is_same_bass, is_same_chord,
    is_same_root, is_tonic, is_tonic_six_four, moves_by_step, needs_its_tonic,
};
use super::{Decoration, How, Music};
use crate::readers::Finding;
use crate::theory::chord::Quality;
use crate::theory::label::Label;

/// How many quarter notes the chords between two statements may last, two bars of common time: as long as the listener waits
/// before a reading counts as settled.
const LONGEST_BETWEEN: f64 = 8.0;
/// How many chords make a row.
const ROW: usize = 3;

impl Music<'_> {
    fn label(&self, chord: usize) -> &Label {
        &self.chords[chord].label
    }

    fn named(&self, chord: usize) -> String {
        named(self.label(chord))
    }

    fn is_ending(&self, group: &Group) -> bool {
        self.chords[group.first..=group.last].iter().any(|chord| chord.is_ending)
    }

    fn is_unbroken(&self, from: usize, to: usize) -> bool {
        self.chords[from..=to].windows(2).all(|pair| follows(&pair[0], &pair[1]))
    }

    fn decorate(
        &self,
        group: &Group,
        (main, known_by): (usize, usize),
        how: How,
        found: &[Finding],
    ) -> Vec<Decoration> {
        let one = |chord| Decoration { chord, main, how, known_by, found: found.to_vec() };
        group.members().map(one).collect()
    }
}

fn named(label: &Label) -> String {
    format!("{} in {}", label.figure(), label.key.name())
}

/// The tonic six-four that delays the dominant over the same bass, and a chord put between the two
/// (`rules::SIX_FOUR_DELAYS`).
pub(super) fn delayed_dominant(music: &Music, chord: usize) -> Vec<Decoration> {
    if !is_tonic_six_four(music.label(chord)) {
        return vec![];
    }
    let is_delayed = |at: usize| {
        at < music.chords.len()
            && music.label(at).key == music.label(chord).key
            && music.label(at).inversion == 0
            && is_dominant(music.label(at))
            && music.is_unbroken(chord, at)
    };
    let found = |dominant: usize| {
        let says = format!(
            "the notes of {} stand over the bass of {} and fall to its notes",
            music.named(chord),
            music.named(dominant)
        );
        vec![Finding::new(SIX_FOUR_DELAYS.id, says)]
    };
    let delays = |dominant| Decoration {
        chord,
        main: dominant,
        how: How::CadentialSixFour,
        known_by: dominant,
        found: found(dominant),
    };
    let next = chord + 1;
    if is_delayed(next) {
        return vec![delays(next)];
    }
    let is_between = is_delayed(next + 1) && moves_by_step(music.label(chord), music.label(next));
    if !is_between {
        return vec![];
    }
    let says = format!(
        "{} stands between the six-four and {}, whose bass it reaches by step",
        music.named(next),
        music.named(next + 1)
    );
    let between = Decoration {
        chord: next,
        main: next + 1,
        how: How::Neighbor,
        known_by: next + 1,
        found: vec![Finding::new(SIX_FOUR_DELAYS.id, says)],
    };
    vec![delays(next + 1), between]
}

/// What stands between the chord of group `main` and its next statement, where it only connects the two.
pub(super) fn between_statements(music: &Music, main: usize) -> Vec<Decoration> {
    let Some(back) = next_statement(music, main) else { return vec![] };
    let (from, to) = (&music.groups[main], &music.groups[back]);
    let between = &music.groups[main + 1..back];
    let (first, last) = (&between[0], &between[between.len() - 1]);
    let lasts = music.chords[to.first].start - music.chords[first.first].start;
    let is_six_four = |chord| is_tonic_six_four(music.label(chord));
    // A six-four on the tonic mostly stands for the dominant it delays, so it states no tonic.
    let states_no_tonic = is_six_four(to.first) || from.members().all(is_six_four);
    // A chord that ends a phrase is a goal, unless the chord around it was the goal already.
    let is_goal = between.iter().any(|group| music.is_ending(group)) && !music.is_ending(from);
    if lasts > LONGEST_BETWEEN || states_no_tonic || is_goal || !music.is_unbroken(from.last, to.first) {
        return vec![];
    }
    match between {
        [one] => one_between(music, (from, to), one),
        _ => row_between(music, (from, to), first.first..=last.last),
    }
}

/// The furthest that the next statement of a chord is looked for, in groups.
const FURTHEST: usize = 6;

/// Returns the next group that states the chord of group `main` again.
fn next_statement(music: &Music, main: usize) -> Option<usize> {
    let last = music.label(music.groups[main].last);
    let later = (main + 2..music.groups.len()).take(FURTHEST - 1);
    let mut stated = later.filter(|&back| is_same_chord(last, music.label(music.groups[back].first)));
    stated.next()
}

fn one_between(music: &Music, (from, to): (&Group, &Group), one: &Group) -> Vec<Decoration> {
    let (before, after) = (music.label(from.last), music.label(to.first));
    let (opens, closes) = (music.label(one.first), music.label(one.last));
    if goes_to_its_goal(closes, after) {
        return vec![];
    }
    let how = how_the_bass_goes((before, opens), (closes, after));
    let needs_tonic = is_dominant(before) || before.tonicized.is_some();
    let found = match needs_tonic && is_tonic(opens) {
        true => tonic_in_dominant(music, (from, to), one),
        false => one_by_step(music, (from, to), one),
    };
    found.map_or(vec![], |found| music.decorate(one, (from.last, to.first), how, &found))
}

/// `rules::BETWEEN_STATEMENTS` and `rules::OWN_WORK`
fn one_by_step(music: &Music, (from, to): (&Group, &Group), one: &Group) -> Option<Vec<Finding>> {
    let (before, after) = (music.label(from.last), music.label(to.first));
    let (opens, closes) = (music.label(one.first), music.label(one.last));
    let (into, out) = (moves_by_step(before, opens), moves_by_step(closes, after));
    let is_spread = !is_same_bass(before, after) && is_same_root(before, after);
    let is_smooth = (into && out) || ((into || out) && is_spread);
    let is_heavier = one.level > from.level && one.length > from.length;
    let has_own_weight = is_heavier && !(is_tonic(before) && needs_its_tonic(opens));
    let is_strong_dominant =
        one.members().any(|chord| is_dominant(music.label(chord)) && music.label(chord).inversion == 0);
    let is_goal = goes_to_its_goal(before, opens);
    if !is_smooth || has_own_weight || is_strong_dominant || is_goal {
        return None;
    }
    let bass = match (into, out) {
        (true, true) => "its bass stays or moves by step on both sides",
        (true, false) => {
            "its bass is reached by step, and the main chord comes back over another of its notes"
        }
        _ => "its bass goes on by step, and the main chord comes back over another of its notes",
    };
    let stands = format!("{} stands between {} and {}: {bass}", named(opens), named(before), named(after));
    let light = match is_heavier {
        true => {
            "it is a dominant that can't stand without the tonic it leads to, however long and strong it is"
        }
        false => "it isn't both longer and on a stronger beat than the chord before it",
    };
    Some(vec![Finding::new(BETWEEN_STATEMENTS.id, stands), Finding::new(OWN_WORK.id, light.to_string())])
}

/// `rules::TONIC_IN_DOMINANT`
fn tonic_in_dominant(music: &Music, (from, to): (&Group, &Group), one: &Group) -> Option<Vec<Finding>> {
    let (before, tonic) = (music.label(from.last), music.label(one.first));
    let next_level = music.chords[to.first].level;
    let is_light = one.level < from.level.max(next_level) && one.length <= from.length;
    // A six-four on the tonic resolves no dominant; a tonic over another bass resolves any but a plain triad.
    let is_plain =
        |chord: usize| music.label(chord).tonicized.is_none() && music.label(chord).quality == Quality::Major;
    let is_unresolved = is_tonic_six_four(tonic) || from.members().all(is_plain);
    (is_light && is_unresolved).then(|| {
        let says = format!(
            "{} stands on a weaker beat and no longer than {} around it, so the dominant isn't resolved there",
            named(tonic),
            named(before)
        );
        vec![Finding::new(TONIC_IN_DOMINANT.id, says)]
    })
}

/// `rules::ROW_OF_SIXTH_CHORDS`
fn row_between(
    music: &Music,
    (from, to): (&Group, &Group),
    row: std::ops::RangeInclusive<usize>,
) -> Vec<Decoration> {
    let labels: Vec<&Label> = row.clone().map(|chord| music.label(chord)).collect();
    let is_row = labels.len() >= ROW
        && labels.iter().all(|label| label.inversion == 1 && label.tonicized.is_none())
        && labels.windows(2).all(|pair| moves_by_step(pair[0], pair[1]));
    if !is_row {
        return vec![];
    }
    let says = format!(
        "{} sixth chords in a row, with the bass moving by step, join {} and {}",
        labels.len(),
        named(music.label(from.last)),
        named(music.label(to.first))
    );
    let found = vec![Finding::new(ROW_OF_SIXTH_CHORDS.id, says)];
    let one = |chord| Decoration {
        chord,
        main: from.last,
        how: How::Passing,
        known_by: to.first,
        found: found.clone(),
    };
    row.map(one).collect()
}

/// A sixth chord whose sixth only replaces the fifth of the chord before, over its root (`rules::FIFTH_TO_SIXTH`).
/// What the chord goes on to is the next chord on another root. A chord that moves on to another bass of its own stands by
/// itself, and doesn't count.
pub(super) fn fifth_to_sixth(music: &Music, group: usize) -> Vec<Decoration> {
    let Some((one, next)) = music.groups.get(group).zip(music.groups.get(group + 1)) else { return vec![] };
    let chord = one.first;
    if chord == 0 || !music.is_unbroken(chord - 1, next.first) {
        return vec![];
    }
    let (before, sixth) = (music.label(chord - 1), music.label(chord));
    let is_moved = before.inversion == 0
        && sixth.inversion == 1
        && before.key == sixth.key
        && one.members().all(|member| is_same_bass(before, music.label(member)))
        && !is_dominant(sixth)
        && sixth.tonicized.is_none();
    let goes_on = falls_a_fifth(sixth, music.label(next.first));
    if !is_moved || goes_on || music.chords[chord - 1].is_ending {
        return vec![];
    }
    let says = format!(
        "the bass of {} stays while its fifth moves up to a sixth, and the root of {} doesn't go on down a fifth as a \
         chord with work of its own would",
        named(before),
        named(sixth)
    );
    music.decorate(one, (chord - 1, next.first), How::OverHeldBass, &[Finding::new(FIFTH_TO_SIXTH.id, says)])
}
