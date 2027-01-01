//! The bass that a chord has for a whole figure or bar, though its other notes sound lowest meanwhile (decisions 67, 68 and 72 of
//! docs/design/listener-state.md). The note on the downbeat "is the primary bass note in the measure" and a later one only
//! gives "the bass some variety" (Kostka, Payne and Almén 2023, p. 115), and which note is the real bass depends on "metric
//! placement, duration, and register" (p. 134). A six-four may also come first, for "the upper voices of a ⁵₃ chord whose bass
//! is delayed" (Aldwell, Schachter and Cadwallader 2019, p. 355).

use super::chord_bass::{Basses, FIFTH, Lowest, is_member, is_unstable_over, leaves, lowest};
use crate::offers::beat::{BEAT_LEVEL, unit};
use crate::offers::evidence::notes::{
    BassHeard, NotesFound, identifying, is_heard_incomplete, is_heard_without_third,
};
use crate::offers::order::six_fours::{is_cadential_on, states_dominant_on};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::condition::stray::every_note_resolves;
use crate::rules::chord::nonchord_tone::{Motion, motion};
use crate::rules::chord::sounding;
use crate::rules::grounds::{HeardNote, HeardNotes};
use crate::score::lines::{Adjacent, is_same_line, next_in_line, onset_index, previous_in_line};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Chord;

/// The place of a chord's root among its members.
const ROOT: usize = 0;

/// Slack for times that add up from fractions of a beat.
const EPSILON: f64 = 1e-6;

impl Basses {
    /// Returns what `leading` does, if `bass` is the bass that leads the chord. `slices`, `now` and `chord` are those the basses were
    /// found for.
    pub fn led(
        &self,
        slices: &[Slice],
        now: usize,
        chord: Chord,
        bass: Tpc,
    ) -> Option<(BassHeard, NotesFound)> {
        let leading = self.leading.get_or_init(|| self.leading(slices, now, chord));
        leading.filter(|(_, notes)| is_same_pitch(notes.bass.tpc(), bass))
    }

    /// Returns the notes by which the chord is heard at the moment over the bass that leads it, if it is: that bass
    /// where it was struck, the members that stated the chord over it, and the lowest note at the moment
    /// (`NotesFound::also`). A note of the moment outside the chord must go on by step to a member, the harmony must not have
    /// moved on (`moves_on`), and a cadential six-four belongs to the dominant on its own bass, so no earlier one leads it.
    /// Where no bass struck on a beat leads, that from which a figure rises may (`figure_bass`).
    fn leading(&self, slices: &[Slice], now: usize, chord: Chord) -> Option<(BassHeard, NotesFound)> {
        let before = self.figure_bass_before(slices, chord);
        let (leader, how) = self.leader(slices, chord, before.as_ref())?;
        let (leader, is_figure) = (leader.note, how == BassHeard::UnderFigure);
        if !every_note_resolves(slices, chord, slices.len() - 1, now)
            || is_cadential_on(chord.root, slices, now)
            || (leader.slice() + 1..=now).any(|at| moves_on(slices, at, chord, leader.note(slices)))
        {
            return None;
        }
        let members = stated_over(slices, chord, (leader, is_figure), now)?;
        Some((how, NotesFound { bass: leader, members, also: lowest_at(slices, now) }))
    }

    /// Returns the bass that leads the chord: the last one struck on as strong a beat as the one that led until then,
    /// or lying below it. The other notes of a figure quicker than the beat don't take the lead by being struck on a
    /// beat, and neither does the fifth below the root, which in an accompaniment extends the chord over its root
    /// (Aldwell, Schachter and Cadwallader 2019, p. 356). The fifth and the seventh give way to the root on any beat: a
    /// six-four that comes first is made stable by the ⁵₃ that follows (p. 355). A note struck only between the beats
    /// can take the lead away by lying lower, but doesn't lead itself: "metric placement" (Kostka, Payne and Almén
    /// 2023, p. 134) gives it no weight over the notes that follow.
    ///
    /// The exception is the bass from which a figure rises after a rest (`is_figure_bass`), which leads by its place in the
    /// figure. `before` is such a bass from before the chord's first slice.
    fn leader<'a>(
        &'a self,
        slices: &[Slice],
        chord: Chord,
        before: Option<&'a Lowest>,
    ) -> Option<(&'a Lowest, BassHeard)> {
        let place = |lowest: &Lowest| chord.member_index_enharmonic(lowest.note.tpc());
        let mut leader: Option<(&Lowest, u8)> = None;
        for lowest in before.into_iter().chain(self.iter()) {
            let Some(level) = lowest.struck_at else { continue };
            let Some((led, strength)) = leader else {
                leader = Some((lowest, level));
                continue;
            };
            let is_fifth_under_root = place(led) == Some(ROOT) && place(lowest) == Some(FIFTH);
            let is_below = lowest.midi < led.midi && !is_fifth_under_root;
            let is_figure = || is_figure_note(slices, lowest.note.slice(), lowest.note.note(slices));
            // Over its fifth or its seventh a chord is unstable, so its root takes the lead on any beat.
            let is_stabler =
                level >= BEAT_LEVEL && place(lowest) == Some(ROOT) && is_unstable_over(chord, led.note.tpc());
            if is_below || (level >= strength || is_stabler) && !is_figure() {
                // The same bass struck again, in whatever octave, keeps the beat it had.
                let is_same = is_same_pitch(led.note.tpc(), lowest.note.tpc());
                leader = Some((lowest, if is_same { level.max(strength) } else { level }));
            }
        }
        let (leader, strength) = leader?;
        if strength >= BEAT_LEVEL {
            return Some((leader, BassHeard::Leading));
        }
        is_figure_bass(slices, chord, leader.note.slice(), leader.note.note(slices))
            .then_some((leader, BassHeard::UnderFigure))
    }

    /// Returns the bass from which a figure rises (`is_figure_bass`) to the chord's first note, where it was struck before the chord
    /// began: from that note alone the chord could not be told.
    fn figure_bass_before(&self, slices: &[Slice], chord: Chord) -> Option<Lowest> {
        let first = self.iter().next().filter(|first| first.struck_at.is_some())?;
        let (at, line) = (first.note.slice(), first.note.note(slices));
        let Adjacent::Note { slice, index } = previous_in_line(slices, at, line) else { return None };
        let onset = onset_index(slices, slice, &slices[slice].notes[index]);
        let bass = lowest(slices, onset, chord)?;
        let note = bass.note.note(slices);
        let is_it = bass.struck_at.is_some()
            && bass.midi < first.midi
            && is_same_line(note, line)
            && is_figure_bass(slices, chord, onset, note)
            && (onset..at).all(|at| !leaves(slices, chord, at, None));
        is_it.then_some(bass)
    }
}

/// Reports whether a quick broken chord rises from the bass `note`, struck at slice `at` while other notes sound: a single note
/// that begins its line after a rest, from which the line leaps up to another of the chord's notes in less than a beat. No
/// lower note sounds less than a beat before or after it. Of an accompaniment's figure only this low note belongs to the bass
/// line, and the others "are simply filling in the chords" (Kostka, Payne and Almén 2023, p. 115).
fn is_figure_bass(slices: &[Slice], chord: Chord, at: usize, note: &SliceNote) -> bool {
    let (onset, end) = unit(slices, at, BEAT_LEVEL).window();
    let beat = slices[end - 1].start + slices[end - 1].duration - slices[onset].start;
    let begins = !matches!(previous_in_line(slices, at, note), Adjacent::Note { .. });
    let rises = match next_in_line(slices, at, note, f64::INFINITY) {
        Adjacent::Note { slice, index } => {
            let next = &slices[slice].notes[index];
            next.midi > note.midi
                && is_member(chord, next.tpc)
                && !matches!(motion(note, next), Motion::Step(_))
                && slices[slice].start - slices[at].start < beat - EPSILON
        }
        _ => false,
    };
    let is_near = |slice: &&Slice| (slice.start - slices[at].start).abs() < beat + EPSILON;
    let around = slices[..at].iter().rev().take_while(is_near).chain(slices[at..].iter().take_while(is_near));
    slices[at].notes.iter().filter(|other| is_same_line(other, note)).count() == 1
        && !slices[at].is_single_line()
        && begins
        && rises
        && around.filter_map(Slice::bass).all(|bass| bass.midi >= note.midi)
}

/// Returns the notes by which a triad over its fifth at the moment stands for the triad over `bass`, its root, if it does: the
/// triad has been stated over the fifth, not as a cadential six-four, and its root comes into the bass by slice `end` before the music leaves the triad,
/// lower than the fifth, or on a beat and not as a note of a quick figure; else it only fills in the chord above the fifth, as in
/// a cadential six-four that is broken upwards.
/// The notes are that root, the members stated, and the fifth where it was struck and at the moment (`NotesFound::also`).
pub fn root_to_come(
    slices: &[Slice],
    (now, end): (usize, usize),
    chord: Chord,
    bass: Tpc,
) -> Option<NotesFound> {
    let lowest = slices[now].bass()?;
    let is_six_four = chord.members().count() == 3
        && chord.member_index_enharmonic(bass) == Some(ROOT)
        && chord.member_index_enharmonic(lowest.tpc) == Some(FIFTH)
        && sounding::holds_every_note(&slices[now].notes, chord)
        && !is_cadential_on(chord.root, slices, now);
    if !is_six_four {
        return None;
    }
    let has_root = |&at: &usize| {
        slices[at].bass().is_some_and(|note| {
            let is_on_beat = || slices[at].metric_level >= BEAT_LEVEL && !is_figure_note(slices, at, note);
            note.attacked && is_same_pitch(note.tpc, bass) && (note.midi < lowest.midi || is_on_beat())
        })
    };
    let root = (now + 1..=end).find(has_root)?;
    if (now + 1..=root).any(|at| leaves(slices, chord, at, None)) {
        return None;
    }
    // A root after the dominant on the same bass is the goal of that dominant, not the delayed bass of the six-four.
    if states_dominant_on(lowest.tpc, slices, (now, root)) {
        return None;
    }
    let onset = onset_index(slices, now, lowest);
    let fifth =
        HeardNote::find(slices, onset, |note| is_same_line(note, lowest) && note.midi == lowest.midi)?;
    let members = stated_over(slices, chord, (fifth, false), root - 1)?;
    let held = HeardNote::lowest(slices, now).filter(|_| now != onset);
    let also = HeardNotes::found([fifth].into_iter().chain(held));
    Some(NotesFound { bass: HeardNote::lowest(slices, root)?, members, also })
}

/// Reports whether the harmony moves on at slice `at` from a chord led by `bass`: another of its members is struck in the bass on a
/// beat, with a note outside the chord. In an arpeggiation both tones belong to the one harmony (Kostka, Payne and Almén 2023,
/// p. 189), so such a bass has a harmony of its own, as the fifth of a tonic has under a suspended dominant. Where the bass itself
/// is the note outside, it only passes. Nor does the harmony move on to a note of a quick broken chord above `bass`, which only
/// fills in the chord (p. 115).
fn moves_on(slices: &[Slice], at: usize, chord: Chord, bass: &SliceNote) -> bool {
    let slice = &slices[at];
    slice.metric_level >= BEAT_LEVEL
        && slice.bass().is_some_and(|note| {
            note.attacked
                && is_member(chord, note.tpc)
                && !is_same_pitch(note.tpc, bass.tpc)
                && !(note.midi > bass.midi && is_figure_note(slices, at, note))
        })
        && slice.notes.iter().any(|note| note.attacked && !is_member(chord, note.tpc))
}

/// Reports whether the bass `note`, struck at slice `at`, is one of the notes of a broken chord quicker than the beat: a single
/// note of its line, leapt to less than a beat after the note before it, that goes on to another pitch in less than a beat.
/// Such notes are "simply filling in the chords" (Kostka, Payne and Almén 2023, p. 115).
pub(super) fn is_figure_note(slices: &[Slice], at: usize, note: &SliceNote) -> bool {
    let (onset, end) = unit(slices, at, BEAT_LEVEL).window();
    let beat = slices[end - 1].start + slices[end - 1].duration - slices[onset].start;
    let is_quick = |from: usize, to: usize| slices[to].start - slices[from].start < beat - EPSILON;
    let is_leapt_to = || match previous_in_line(slices, at, note) {
        Adjacent::Note { slice, index } => {
            let before = &slices[slice].notes[index];
            is_quick(onset_index(slices, slice, before), at)
                && !matches!(motion(before, note), Motion::Step(_))
        }
        _ => false,
    };
    let goes_on = || match next_in_line(slices, at, note, f64::INFINITY) {
        Adjacent::Note { slice, index } => {
            slices[slice].notes[index].midi != note.midi && is_quick(at, slice)
        }
        _ => false,
    };
    slices[at].notes.iter().filter(|other| is_same_line(other, note)).count() == 1
        && is_leapt_to()
        && goes_on()
}

/// Returns the notes that state the chord over a bass, from where that was struck up to slice `now`, if any do: the members that
/// identify it sound together, or one after another with no note between them that doesn't resolve to the chord, among all the notes or in the
/// line of the bass alone. The bass of a figure counts though a note outside the chord sounds with it or after it, where
/// `is_figure` says that it is one: it is heard under the whole figure.
fn stated_over(
    slices: &[Slice],
    chord: Chord,
    (bass, is_figure): (HeardNote, bool),
    now: usize,
) -> Option<HeardNotes> {
    let line = bass.note(slices);
    let kept = (bass, is_figure);
    let by_all = || stated_by(slices, chord, (kept, now), |_| true);
    by_all().or_else(|| stated_by(slices, chord, (kept, now), |note| is_same_line(note, line)))
}

/// Returns the notes that state the chord over a bass, as `stated_over` does, among those that `counts` accepts.
fn stated_by(
    slices: &[Slice],
    chord: Chord,
    ((bass, is_figure), now): ((HeardNote, bool), usize),
    counts: impl Fn(&SliceNote) -> bool,
) -> Option<HeardNotes> {
    let is_found = |found: &[HeardNote], tpc: Tpc| found.iter().any(|note| is_same_pitch(note.tpc(), tpc));
    let is_named = identifying(chord).any(|member| is_same_pitch(member, bass.tpc()));
    let kept = (is_figure && is_named).then_some(bass);
    let mut found: Vec<HeardNote> = Vec::new();
    for at in bass.slice()..=now {
        let notes = &slices[at].notes;
        if notes.iter().any(|note| counts(note) && !is_member(chord, note.tpc)) {
            // A note that only embellishes the chord doesn't come between its members.
            if embellishes(slices, chord, at) {
                continue;
            }
            found.clear();
            found.extend(kept);
            continue;
        }
        let next = (at > bass.slice()).then(|| bass_of_its_own(slices, chord, at)).flatten();
        for member in identifying(chord) {
            let is_it = |note: &SliceNote| counts(note) && is_same_pitch(note.tpc, member);
            if !is_found(&found, member) && !next.is_some_and(|next| is_same_pitch(next, member)) {
                found.extend(HeardNote::find(slices, at, is_it));
            }
        }
        if identifying(chord).all(|member| is_found(&found, member))
            || is_heard_incomplete(chord, |member| is_found(&found, member))
        {
            return Some(HeardNotes::found(found.into_iter()));
        }
        if is_heard_without_third(chord, |member| is_found(&found, member)) {
            let fifth = chord.members().nth(FIFTH);
            let is_fifth =
                |note: &SliceNote| counts(note) && fifth.is_some_and(|fifth| is_same_pitch(note.tpc, fifth));
            if let Some(fifth) =
                (bass.slice()..=at).rev().find_map(|at| HeardNote::find(slices, at, is_fifth))
            {
                return Some(HeardNotes::found(found.into_iter().chain([fifth])));
            }
        }
    }
    None
}

/// Reports whether the notes of slice `at` outside the chord only embellish it: each goes on by step to a member, and no other chord
/// is struck whole with them. "In identifying the underlying harmony, these embellishing tones may be ignored" (Burstein and Straus
/// 2016, p. 128).
fn embellishes(slices: &[Slice], chord: Chord, at: usize) -> bool {
    let notes = &slices[at].notes;
    let is_struck = || notes.iter().any(|note| note.attacked && is_member(chord, note.tpc));
    every_note_resolves(slices, chord, slices.len() - 1, at)
        && !(sounding::state_a_whole_chord(notes) && is_struck())
}

/// Returns the bass struck on a beat at slice `at`, where the chord is a seventh chord and that bass is not a figure's note or
/// the one before it struck again. It doesn't count as a member that the chord still lacked: after C, E and G, an A in the bass
/// may as well be the root of the next chord. That is our inference.
fn bass_of_its_own(slices: &[Slice], chord: Chord, at: usize) -> Option<Tpc> {
    let bass = slices[at].bass()?;
    let before = slices[at - 1].bass().map(|note| note.midi);
    let is_own = chord.members().count() == 4
        && bass.attacked
        && slices[at].metric_level >= BEAT_LEVEL
        && before != Some(bass.midi)
        && !is_figure_note(slices, at, bass);
    is_own.then_some(bass.tpc)
}

fn lowest_at(slices: &[Slice], at: usize) -> HeardNotes {
    HeardNotes::found(HeardNote::lowest(slices, at).into_iter())
}

fn is_same_pitch(a: Tpc, b: Tpc) -> bool {
    pitch_class(a) == pitch_class(b)
}

#[cfg(test)]
mod tests {
    use super::super::chord_bass::tests::slices;
    use super::*;
    use crate::pitch::tpc_from_name;
    use crate::theory::chord::Quality;

    const C_MAJOR: (&str, Quality) = ("C", Quality::Major);

    fn chord((root, quality): (&str, Quality)) -> Chord {
        Chord::new(tpc_from_name(root).unwrap(), quality)
    }

    /// Whether the bass named leads the chord at the last slice.
    fn leads(specs: &[&[(&str, i32)]], named: (&str, Quality), bass: &str) -> bool {
        let (slices, now) = (slices(specs), specs.len() - 1);
        let basses = Basses::of(&slices, now, chord(named), 0);
        basses.led(&slices, now, chord(named), tpc_from_name(bass).unwrap()).is_some()
    }

    #[test]
    fn a_bass_on_the_strongest_beat_leads_while_the_whole_chord_sounds_over_another() {
        let after: [&[(&str, i32)]; 3] = [&[("C", 48)], &[("E", 52)], &[("E", 52), ("G", 55), ("C", 60)]];
        assert!(leads(&after, C_MAJOR, "C"));
        assert!(!leads(&after, C_MAJOR, "E"));
    }

    /// A passing B over E and G held makes the notes of E minor, but C major goes on.
    #[test]
    fn a_passing_tone_over_held_notes_of_the_chord_leaves_its_bass_in_the_lead() {
        let line = |held: bool| {
            let mut slices = slices(&[
                &[("C", 48), ("C", 72)],
                &[("E", 64), ("G", 67), ("C", 72)],
                &[("E", 64), ("G", 67), ("C", 72)],
                &[("E", 64), ("G", 67), ("B", 71)],
                &[("E", 64), ("G", 67), ("C", 72)],
            ]);
            slices[3].notes.iter_mut().take(2).for_each(|note| note.attacked = !held);
            let basses = Basses::of(&slices, 4, chord(C_MAJOR), 0);
            basses.led(&slices, 4, chord(C_MAJOR), tpc_from_name("C").unwrap()).is_some()
        };
        assert!(line(true));
        assert!(!line(false), "where the whole chord is struck");
    }

    #[test]
    fn the_fifth_below_the_root_does_not_take_the_lead_but_a_lower_root_does() {
        let above: &[(&str, i32)] = &[("E", 64), ("G", 67), ("C", 72)];
        assert!(leads(&[&[("C", 48)], above, &[("G", 43)], above], C_MAJOR, "C"));
        assert!(leads(&[&[("E", 52)], above, &[("C", 48)], above], C_MAJOR, "C"));
        assert!(!leads(&[&[("E", 52)], above, &[("C", 48)], above], C_MAJOR, "E"));
    }

    #[test]
    fn no_earlier_bass_leads_a_cadential_six_four() {
        let tonic: &[(&str, i32)] = &[("C", 48), ("E", 64), ("G", 67)];
        let six_four: &[(&str, i32)] = &[("G", 43), ("C", 60), ("E", 64)];
        let dominant: &[(&str, i32)] = &[("G", 43), ("B", 59), ("D", 62)];
        let tonic_leads = |next: &[(&str, i32)]| {
            let slices = slices(&[tonic, &[], six_four, next]);
            let basses = Basses::of(&slices, 2, chord(C_MAJOR), 0);
            basses.led(&slices, 2, chord(C_MAJOR), tpc_from_name("C").unwrap()).is_some()
        };
        assert!(tonic_leads(tonic));
        assert!(!tonic_leads(dominant), "where the dominant follows over the same bass");
    }

    #[test]
    fn a_bass_struck_between_the_beats_does_not_lead() {
        let above: &[(&str, i32)] = &[("G", 67), ("C", 72)];
        assert!(!leads(&[&[], &[("E", 52)], above], C_MAJOR, "E"));
        let lower: [&[(&str, i32)]; 3] = [&[("E", 64), ("G", 67)], &[("C", 48)], above];
        assert!(!leads(&lower, C_MAJOR, "E"), "a lower one takes the lead away");
        assert!(leads(&[&[("C", 60)], &[("C", 48)], &[("E", 64), ("G", 67)]], C_MAJOR, "C"), "in its octave");
    }

    /// Under a held note, a figure that begins after a rest leads from its low note, though it begins between the beats.
    #[test]
    fn a_figure_rising_after_a_rest_is_led_by_its_low_note() {
        let is_led_by_c = |low: (&str, i32), before: &[(&str, i32)]| {
            let held = ("G", 79);
            let slices =
                slices(&[before, &[low, held], &[("E", 52), held], &[("G", 55), held], &[("E", 52), held]]);
            let chord = chord(C_MAJOR);
            // The chord is first heard at the figure's second note.
            let led = Basses::of(&slices, 3, chord, 2).led(&slices, 3, chord, chord.root);
            led.is_some_and(|(how, notes)| how == BassHeard::UnderFigure && notes.bass.slice() == 1)
        };
        assert!(is_led_by_c(("C", 48), &[]));
        assert!(!is_led_by_c(("C", 48), &[("A", 57)]), "where its line has gone on from another note");
        assert!(!is_led_by_c(("C", 60), &[]), "where it isn't the lowest");
    }

    #[test]
    fn the_root_takes_the_lead_from_the_fifth_on_a_weaker_beat() {
        let dominant: &[(&str, i32)] = &[("G", 43), ("B", 59), ("D", 62)];
        let tonic: &[(&str, i32)] = &[("C", 48), ("E", 64), ("G", 67)];
        assert!(!leads(&[dominant, &[], tonic], C_MAJOR, "G"), "at a cadence the dominant's bass is left");
        let sixth: &[(&str, i32)] = &[("E", 40), ("G", 67), ("C", 72)];
        assert!(leads(&[sixth, &[], tonic], C_MAJOR, "E"), "a third in the bass is stable");
    }

    #[test]
    fn a_member_in_the_bass_under_another_harmony_ends_the_lead() {
        let tonic: &[(&str, i32)] = &[("C", 48), ("E", 64), ("G", 67)];
        let suspended: &[(&str, i32)] = &[("G", 43), ("C", 60), ("D", 62)];
        let passing: &[(&str, i32)] = &[("D", 50), ("E", 64)];
        let last: &[(&str, i32)] = &[("E", 52), ("E", 64), ("G", 67)];
        assert!(!leads(&[tonic, &[], suspended, last], C_MAJOR, "C"));
        assert!(leads(&[tonic, &[], passing, last], C_MAJOR, "C"), "where the bass only passes");
    }

    #[test]
    fn a_note_of_a_quick_figure_does_not_lead_on_a_stronger_beat() {
        let figure: [&[(&str, i32)]; 6] = [&[], &[], &[("C", 48)], &[("G", 55)], &[("E", 52)], &[("G", 55)]];
        assert!(leads(&figure, C_MAJOR, "C"));
        let held: [&[(&str, i32)]; 5] =
            [&[], &[], &[("C", 48)], &[("G", 55)], &[("E", 52), ("G", 55), ("C", 60)]];
        assert!(!leads(&held, C_MAJOR, "C"), "where a chord is struck there");
    }

    #[test]
    fn a_later_bass_on_a_beat_adds_no_seventh() {
        let next: [&[(&str, i32)]; 3] = [&[("C", 48), ("E", 64), ("G", 67)], &[("G", 67)], &[("A", 45)]];
        assert!(!leads(&next, ("A", Quality::MinorSeventh), "C"));
    }

    #[test]
    fn a_quick_figures_note_on_a_beat_under_a_note_outside_does_not_end_the_lead() {
        let leads_on = |on_beat: (&str, i32)| {
            let after: [&[(&str, i32)]; 2] = [&[("G", 55), ("C", 72)], &[("E", 52), ("C", 72)]];
            let start: [&[(&str, i32)]; 2] = [&[("C", 48), ("C", 72)], &[("G", 55), ("C", 72)]];
            leads(&[start[0], start[1], &[on_beat, ("D", 74)], after[0], after[1]], C_MAJOR, "C")
        };
        assert!(leads_on(("E", 52)));
        assert!(!leads_on(("G", 43)), "where it lies below the bass");
    }

    #[test]
    fn another_chord_goes_by_over_the_same_bass_on_a_weaker_beat() {
        let above: &[(&str, i32)] = &[("C", 48), ("E", 64), ("G", 67)];
        let six_four: &[(&str, i32)] = &[("C", 48), ("F", 65), ("A", 69)];
        let first: &[(&str, i32)] = &[("E", 52), ("E", 64), ("G", 67)];
        assert!(leads(&[above, six_four, first], C_MAJOR, "C"));
        let other_bass: &[(&str, i32)] = &[("F", 53), ("A", 69), ("C", 72)];
        assert!(!leads(&[above, other_bass, first], C_MAJOR, "C"));
    }

    #[test]
    fn a_six_four_stands_for_the_chord_over_the_root_that_follows() {
        let comes = |specs: &[&[(&str, i32)]]| {
            let (slices, end) = (slices(specs), specs.len() - 1);
            root_to_come(&slices, (0, end), chord(C_MAJOR), tpc_from_name("C").unwrap()).is_some()
        };
        let six_four: &[(&str, i32)] = &[("G", 43), ("C", 60), ("E", 64)];
        assert!(comes(&[six_four, &[], &[("C", 48)]]));
        assert!(comes(&[six_four, &[("C", 36)]]), "a lower root on any beat");
        assert!(!comes(&[six_four, &[("C", 48)]]), "a higher one between the beats only fills in the chord");
        assert!(!comes(&[&[("G", 43)], &[("C", 36)]]), "where the six-four was not stated");
        assert!(!comes(&[six_four, &[("G", 43), ("B", 59), ("D", 62)], &[("C", 48)]]), "after another chord");
    }
}
