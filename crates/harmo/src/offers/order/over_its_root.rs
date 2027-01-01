//! The dominant, or the tonic that a cadence brings, heard to go on over its root in the bass.
//!
//! "1̂ and 5̂ are such strong scale degrees that their harmonic force can be felt even when they do not support a ⁵₃ chord. Just as (vi⁶)
//! is often a variant of I rather than an inversion of vi, so, too, (iii⁶) can function as a decoration of or substitute for V"
//! (Aldwell, Schachter and Cadwallader 2019, p. 335). At a cadence the listener knows what to expect over both: the dominant "must
//! initially appear, and then remain, in root position", with the six-four before it as its embellishment, and the last tonic is "a
//! consonant triad in root position" (Caplin 2024, pp. 59–60).
//!
//! The bass alone doesn't tell that it is the dominant's root, so something else must: the dominant is the chord ranked first
//! somewhere over the same bass note, or the tonic comes next, over its own root.
//!
//! A chord that sounds whole and has little in common with the one that goes on is stated by the notes themselves, and a chord that leads
//! to the dominant has work of its own. So has the ii or IV of the next key that comes in with the tonic and goes on to the dominant of that
//! key: the tonic's root is then the bass of the "pre-dominant" of a new cadence (Caplin 2024, pp. 56–60). An inversion of the dominant
//! isn't another chord. In a bass arpeggiation the chord stays, and which note is its real bass is asked elsewhere (`order.bass`; Kostka,
//! Payne and Almén 2023, pp. 115, 134).

use super::returning::{classes, leads_to, triad};
use crate::offers::beat::BEAT_LEVEL;
use crate::pitch::{Tpc, pitch_class, tpc_name};
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;

/// A perfect fifth and a major third up, in fifths.
const FIFTH: Tpc = 1;
const THIRD: Tpc = 4;
/// The roots of ii and IV, in semitones above the tonic.
const SECOND: u8 = 2;
const FOURTH: u8 = 5;

/// The chord that goes on over its root in the bass at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OverItsRoot {
    pub stage: Stage,
    /// The tonic of the key.
    pub tonic: Tpc,
    /// The pitch classes that sound at the moment.
    sounding: u16,
    /// The root of the chord heard at the moment, where it goes on as the ii or IV of another key to that key's dominant.
    before_dominant: Option<Tpc>,
}

/// Which chord it is, and what tells the listener so.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The dominant: it is ranked first elsewhere over the same bass note.
    DominantHeard,
    /// The dominant: the bass goes on to the tonic, which comes in over its root.
    DominantOfCadence,
    /// The tonic: the dominant in root position comes just before.
    TonicOfCadence,
}

impl OverItsRoot {
    /// Whether the reading hears another chord, one that the notes don't state by themselves. Over its root, the dominant stays one chord in
    /// each of its positions.
    pub fn speaks_against(&self, label: &Label) -> bool {
        let chord = label.chord();
        let above_tonic = (pitch_class(chord.root) + 12 - pitch_class(self.tonic)) % 12;
        let is_over_root = label.inversion == 0;
        let fits = match self.stage {
            Stage::TonicOfCadence => {
                above_tonic == 0 && is_over_root
                    || above_tonic == 7
                    || self.before_dominant == Some(chord.root)
            }
            _ => {
                let is_six_four =
                    above_tonic == 0 && matches!(chord.quality, Quality::Major | Quality::Minor);
                let is_dominant =
                    above_tonic == 7 && matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
                is_dominant
                    || above_tonic == 7 && is_over_root
                    || is_six_four
                    || leads_to(chord, self.dominant())
            }
        };
        !fits && !self.is_stated(chord)
    }

    /// Whether the chord sounds whole at the moment, with more than one note that the chord that goes on lacks.
    fn is_stated(&self, chord: Chord) -> bool {
        let own = classes(chord.members());
        let expected = match self.stage {
            Stage::TonicOfCadence => {
                [Quality::Major, Quality::Minor].map(|mode| Chord::new(self.tonic, mode))
            }
            _ => [Chord::new(self.dominant().root, Quality::DominantSeventh); 2],
        };
        let expected = classes(expected.into_iter().flat_map(Chord::members));
        own & !self.sounding == 0 && (own & !expected).count_ones() > 1
    }

    fn dominant(&self) -> Chord {
        Chord::new(self.tonic + FIFTH, Quality::Major)
    }

    /// The notes to name the chord by: those of the dominant triad, or the tonic alone, whose chord may be major or minor.
    pub fn notes(&self) -> Vec<String> {
        match self.stage {
            Stage::TonicOfCadence => vec![tpc_name(self.tonic)],
            _ => self.dominant().members().map(tpc_name).collect(),
        }
    }
}

/// The dominant or the tonic that goes on over its root at the slice `now`, if one does, where `first_at` gives the reading first
/// heard at each slice, if any.
pub fn over_its_root(
    slices: &[Slice],
    now: usize,
    first_at: impl Fn(usize) -> Option<Label>,
) -> Option<OverItsRoot> {
    let music = Music { slices, first_at };
    let bass = slices[now].bass()?.tpc;
    let (from, to) = music.stretch(now);
    let found = |stage, tonic| {
        let before_dominant = (stage == Stage::TonicOfCadence).then(|| music.before_dominant(now)).flatten();
        let sounding = music.sounding(now);
        Some(OverItsRoot { stage, tonic, sounding, before_dominant })
    };
    if let Some((stage, tonic)) = music.dominant(now, (from, to), bass) {
        return found(stage, tonic);
    }
    let is_first_beat = || slices[from + 1..=now].iter().all(|slice| slice.metric_level < BEAT_LEVEL);
    let before = from.checked_sub(1).filter(|_| music.comes_in(from) && is_first_beat())?;
    let tonic = music.dominant_at(before)?;
    (pitch_class(tonic) == pitch_class(bass)).then(|| found(Stage::TonicOfCadence, tonic)).flatten()
}

struct Music<'a, F> {
    slices: &'a [Slice],
    first_at: F,
}

impl<F: Fn(usize) -> Option<Label>> Music<'_, F> {
    fn bass(&self, at: usize) -> Option<u8> {
        self.slices[at].bass().map(|note| pitch_class(note.tpc))
    }

    fn sounding(&self, at: usize) -> u16 {
        classes(self.slices[at].notes.iter().map(|note| note.tpc))
    }

    /// The first and the last slice of those around `now` with no other lowest note, in any octave, and no silence between.
    fn stretch(&self, now: usize) -> (usize, usize) {
        let same = |&at: &usize| self.bass(at).is_some() && self.bass(at) == self.bass(now);
        let from = (0..now).rev().take_while(same).last().unwrap_or(now);
        let to = (now + 1..self.slices.len()).take_while(same).last().unwrap_or(now);
        (from, to)
    }

    /// Whether the bass is struck at the slice, on a beat.
    fn comes_in(&self, at: usize) -> bool {
        self.slices[at].metric_level >= BEAT_LEVEL && self.slices[at].bass().is_some_and(|note| note.attacked)
    }

    /// The tonic whose dominant goes on over the bass, and what tells so. The leading tone must sound over it somewhere.
    fn dominant(&self, now: usize, (from, to): (usize, usize), bass: Tpc) -> Option<(Stage, Tpc)> {
        let leading_tone = 1 << pitch_class(bass + THIRD);
        if (from..=to).all(|at| self.sounding(at) & leading_tone == 0) {
            return None;
        }
        // The nearest place, so that no more of the music is asked for than needed.
        let farthest = (now - from).max(to - now);
        let outward = (0..=farthest).flat_map(|far| [now.checked_sub(far), Some(now + far)]).flatten();
        let heard = outward.filter(|at| (from..=to).contains(at)).find_map(|at| self.dominant_at(at));
        heard.map(|tonic| (Stage::DominantHeard, tonic)).or_else(|| {
            let next = Some(to + 1).filter(|&next| next < self.slices.len() && self.comes_in(next))?;
            let tonic = self.tonic_at(next)?;
            (pitch_class(tonic + FIFTH) == pitch_class(bass)).then_some((Stage::DominantOfCadence, tonic))
        })
    }

    /// The root of the chord first heard at `now`, if it goes on as the ii or IV of a tonic to its dominant: the next other chord is that
    /// dominant in root position, in the key itself or applied to another degree.
    fn before_dominant(&self, now: usize) -> Option<Tpc> {
        let root = (self.first_at)(now)?.root;
        let goes_on = |at: &usize| (self.first_at)(*at).is_some_and(|other| other.root == root);
        let next = (now + 1..self.slices.len()).find(|at| !goes_on(at))?;
        let dominant = self.in_root_position(next)?;
        let tonic = dominant.tonicized.unwrap_or(dominant.key).tonic;
        let is_dominant = matches!(dominant.quality, Quality::Major | Quality::DominantSeventh)
            && dominant.root == tonic + FIFTH;
        let above_tonic = (pitch_class(root) + 12 - pitch_class(tonic)) % 12;
        (is_dominant && [SECOND, FOURTH].contains(&above_tonic)).then_some(root)
    }

    /// The reading first heard at the slice, if its chord stands over its root in the bass, which is the lowest note.
    fn in_root_position(&self, at: usize) -> Option<Label> {
        (self.first_at)(at)
            .filter(|label| label.inversion == 0 && Some(pitch_class(label.root)) == self.bass(at))
    }

    /// The tonic of the reading first heard at the slice, if its chord is the dominant in root position.
    fn dominant_at(&self, at: usize) -> Option<Tpc> {
        let label = self.in_root_position(at)?;
        let is_dominant = matches!(label.quality, Quality::Major | Quality::DominantSeventh)
            && pitch_class(label.root) == pitch_class(label.key.tonic + FIFTH);
        is_dominant.then_some(label.key.tonic)
    }

    /// The same, if its chord is the tonic triad in root position.
    fn tonic_at(&self, at: usize) -> Option<Tpc> {
        let label = self.in_root_position(at)?;
        let is_tonic = matches!(triad(label.chord()).1, Quality::Major | Quality::Minor)
            && !label.quality.is_seventh()
            && pitch_class(label.root) == pitch_class(label.key.tonic);
        is_tonic.then_some(label.key.tonic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::offers::order::cost::testing::beats;
    use crate::pitch::tpc_from_name;
    use crate::theory::key::{Key, Mode};

    /// The chord heard first on a beat, in C major, and the notes that sound there, the bass first.
    type Heard = ((&'static str, Quality), &'static [&'static str]);

    const G: Heard = (("G", Quality::Major), &["G", "B", "D"]);
    const C: Heard = (("C", Quality::Major), &["C", "E", "G"]);
    const E_MINOR_OVER_G: Heard = (("E", Quality::Minor), &["G", "B", "E"]);

    fn reading((root, quality): (&str, Quality), bass: &str) -> Label {
        let tpc = |name| tpc_from_name(name).expect("a note");
        Label::new(Key::new(0, Mode::Major), None, Chord::new(tpc(root), quality), tpc(bass))
    }

    /// What goes on over its root at the beat `now` of 4/4.
    fn at(now: usize, heard: &[Heard]) -> Option<OverItsRoot> {
        let notes: Vec<&[&str]> = heard.iter().map(|(_, notes)| *notes).collect();
        over_its_root(&beats(&notes), now, |at| Some(reading(heard[at].0, heard[at].1[0])))
    }

    fn stage(found: Option<OverItsRoot>) -> Option<(Stage, Tpc)> {
        found.map(|found| (found.stage, found.tonic))
    }

    #[test]
    fn the_dominant_goes_on_over_its_root_before_and_after_it_is_heard() {
        assert_eq!(stage(at(1, &[G, E_MINOR_OVER_G])), Some((Stage::DominantHeard, 0)));
        let found = at(0, &[E_MINOR_OVER_G, G]).expect("the dominant");
        assert_eq!(found.stage, Stage::DominantHeard);
        assert_eq!(found.notes(), ["G", "B", "D"]);
        assert!(found.speaks_against(&reading(("E", Quality::Minor), "G")), "iii6");
        for (chord, bass) in [
            (("G", Quality::DominantSeventh), "G"),
            (("G", Quality::DominantSeventh), "B"),
            (("C", Quality::Major), "G"),
            (("D", Quality::DominantSeventh), "G"),
            (("F#", Quality::Diminished), "G"),
        ] {
            assert!(!found.speaks_against(&reading(chord, bass)), "{chord:?}");
        }
    }

    /// The bass goes from the fifth degree to the tonic, and the leading tone sounds over the fifth.
    #[test]
    fn a_cadence_tells_the_dominant_and_then_the_tonic() {
        assert_eq!(stage(at(0, &[E_MINOR_OVER_G, C])), Some((Stage::DominantOfCadence, 0)));
        assert_eq!(stage(at(0, &[C, E_MINOR_OVER_G])), None);
        let six_four: Heard = (("C", Quality::Major), &["G", "C", "E"]);
        assert_eq!(stage(at(0, &[six_four, C])), None, "no leading tone");
        let found = at(1, &[G, (("A", Quality::Minor), &["C", "E", "A"])]).expect("the tonic");
        assert_eq!((found.stage, found.notes()), (Stage::TonicOfCadence, vec!["C".to_string()]));
        assert!(!found.speaks_against(&reading(("C", Quality::Minor), "C")));
        assert!(!found.speaks_against(&reading(("G", Quality::DominantSeventh), "C")), "a suspension of V7");
        assert!(found.speaks_against(&reading(("A", Quality::Minor), "C")));
    }

    /// After V–I in C, the chord over C is the ii⁶₅ of G major and goes on to D major, as at m. 4 of Bach's chorale 86.
    #[test]
    fn the_chord_before_the_dominant_of_the_next_key_has_work_of_its_own() {
        let a_minor: Heard = (("A", Quality::MinorSeventh), &["C", "E", "G", "A"]);
        let applied = Label::new(
            Key::new(0, Mode::Major),
            Some(Key::new(1, Mode::Major)),
            Chord::new(2, Quality::Major),
            2,
        );
        let speaks = |after: Label, notes: &[&'static str]| {
            let heard = [reading(G.0, "G"), reading(a_minor.0, "C"), after];
            let found = over_its_root(&beats(&[G.1, a_minor.1, notes]), 1, |at| Some(heard[at]));
            found.expect("the tonic").speaks_against(&reading(a_minor.0, "C"))
        };
        assert!(!speaks(applied, &["D", "F#", "A"]));
        assert!(speaks(reading(G.0, "G"), G.1));
    }

    #[test]
    fn notes_may_state_another_chord_by_themselves() {
        let a_minor_seventh: Heard = (("A", Quality::MinorSeventh), &["G", "A", "C", "E"]);
        let found = at(1, &[G, a_minor_seventh]).expect("the dominant");
        assert!(!found.speaks_against(&reading(("A", Quality::MinorSeventh), "G")));
        let found = at(1, &[G, (("A", Quality::MinorSeventh), &["G", "A", "C"])]).expect("the dominant");
        assert!(found.speaks_against(&reading(("A", Quality::MinorSeventh), "G")), "its fifth is missing");
    }
}
