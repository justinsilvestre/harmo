//! What each comparison finds against a reading's chord, one thing at a time, with what each costs (`LEAST_COST`). The amounts
//! are added up from this list, so that an explanation that gives the list accounts for all of them.

use super::chords::{self, STEP};
use super::cost::NOTE;
use super::over_its_root::Stage;
use super::spans::Unexplained;
use super::{Moment, Standing, key_name, on_the_bass};
use crate::pitch::tpc_name;
use crate::theory::label::Label;
use serde::Serialize;

/// What a note outside the chord costs that moves on by step to a member of it: it is named by its step, one of four, up or down
/// by a semitone or a tone.
const STEP_ON: f64 = 4.0;

/// How many changes of chord a reading takes that hears another chord between two statements of one: away from it and back.
const CHANGES_AWAY_AND_BACK: f64 = 2.0;

/// One thing that speaks against a reading's chord.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Against {
    /// What it is.
    pub about: Reason,
    /// The notes it is about, each of which costs the same, where the reason is about notes on the beat.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// How many times it counts: once for each of the notes on the beat, an average for the notes around the moment, and the
    /// steps from the tonic.
    pub times: f64,
    /// What it costs in all, as a natural logarithm.
    pub amount: f64,
    /// The likeliest key, and what the chord is in it (`ChordInKey::place`), for `Reason::Steps`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_key: Option<(String, &'static str)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// Notes on the beat outside the chord.
    Outside,
    /// Notes on the beat outside the chord that move on by step to one of its members, and so cost less.
    StepsOn,
    /// The root or seventh that sounds on the beat but only decorates another chord: it counts as a note outside the chord.
    Decorating,
    /// The same note, which counts as a member that is missing too.
    DecoratingMissing,
    /// A chord whose seventh only decorates the triad comes later.
    DecoratedTriad,
    /// A seventh chord that lacks a member counts one more note outside it.
    Incomplete,
    /// Such a chord comes later.
    IncompleteLater,
    /// A seventh that goes on, but not down by step.
    Unresolved,
    /// Notes outside the chord that sound at the start of the beat and do not each time move straight on by step.
    Unconvincing,
    /// Members that do not sound on the beat.
    Missing,
    /// A chord no more stable than a six-four.
    SixFour,
    /// A note of the triad that the beat's essential notes make up is outside the chord.
    EssentialNotes,
    /// Another bass than the note sounding lowest.
    Bass,
    /// Notes outside the chord around the moment.
    AroundOutside,
    /// Members that do not sound around the moment.
    AroundMissing,
    /// The two changes of chord, away and back, that another chord takes where one is heard on both sides of the moment.
    Returning,
    /// The same two changes, where the dominant is heard elsewhere over the same bass note, its root.
    OverDominant,
    /// The same, where the bass goes from the dominant's root to the tonic, as at a cadence.
    CadenceDominant,
    /// The same, where the dominant has just gone to the tonic in the bass, as at a cadence.
    CadenceTonic,
    /// The steps of the chord from the tonic of the likeliest key.
    Steps,
}

impl Against {
    fn of_notes(about: Reason, notes: &[String], base: f64) -> Against {
        let times = notes.len() as f64;
        Against { about, notes: notes.to_vec(), times, amount: times * base.ln(), in_key: None }
    }

    pub(super) fn counted(about: Reason, times: f64, base: f64) -> Against {
        Against { about, notes: vec![], times, amount: times * base.ln(), in_key: None }
    }

    fn once_if(about: Reason, is_so: bool) -> Against {
        Against::counted(about, f64::from(u8::from(is_so)), NOTE)
    }
}

impl Standing {
    /// What the comparison finds against the reading, each thing costing as much as an unexplained note, or less for a note that
    /// steps on. The key and the distance from the tonic have costs of their own, and an inversion costs nothing, since
    /// listeners have no rule "preferring the bass note as root" (Temperley 2001, p. 295).
    fn against(&self) -> Vec<Against> {
        let of_notes = |about, notes: &[String]| Against::of_notes(about, notes, NOTE);
        match self.kind {
            "chord_tones" => {
                let [outside, steps_on, decorating, incomplete, unresolved] = self.tones_against(STEP_ON);
                vec![
                    outside,
                    steps_on,
                    decorating,
                    Against::once_if(Reason::DecoratedTriad, !self.decorating.is_empty()),
                    incomplete,
                    Against::once_if(Reason::IncompleteLater, self.is_incomplete),
                    unresolved,
                ]
            }
            "nonchord_tones" => vec![of_notes(Reason::Unconvincing, &self.outside)],
            "complete" => {
                let is_missing = |note: &&String| {
                    let mut stand_ins = self.stands_for.iter().chain(&self.in_place_of_fifth);
                    !stand_ins.any(|stand_in| stand_in.member == **note)
                };
                let missing: Vec<String> = self.missing.iter().filter(is_missing).cloned().collect();
                vec![
                    of_notes(Reason::Missing, &missing),
                    of_notes(Reason::DecoratingMissing, &self.members_not_counted()),
                ]
            }
            "six_four" => vec![Against::once_if(Reason::SixFour, self.is_unstable())],
            "essential_notes" => {
                vec![Against::once_if(Reason::EssentialNotes, self.leaves_essential_notes())]
            }
            "bass" => vec![Against::once_if(Reason::Bass, !on_the_bass(self))],
            _ => vec![],
        }
    }

    /// What counts as a note outside the reading's chord on the beat (`outside_chord`), a note that steps on costing `step_on`.
    pub(super) fn tones_against(&self, step_on: f64) -> [Against; 5] {
        let of_notes = |about, notes: &[String]| Against::of_notes(about, notes, NOTE);
        let stands_for = |note: &String| self.stands_for.iter().any(|stand_in| stand_in.note == *note);
        let is_plain = |note: &&String| !stands_for(note) && !self.ornamental.contains(note);
        let plain: Vec<String> = self.outside.iter().filter(is_plain).cloned().collect();
        [
            of_notes(Reason::Outside, &plain),
            Against::of_notes(Reason::StepsOn, &self.ornamental, step_on),
            of_notes(Reason::Decorating, &self.members_not_counted()),
            Against::once_if(Reason::Incomplete, self.is_incomplete),
            of_notes(Reason::Unresolved, &self.unresolved),
        ]
    }

    fn members_not_counted(&self) -> Vec<String> {
        self.apparent.iter().chain(&self.decorating).cloned().collect()
    }
}

/// All that speaks against a reading's chord, given what the comparisons found, the notes it leaves unexplained around the moment
/// and its steps from the tonic of the likeliest key.
pub(super) fn against_chord(
    moment: &Moment,
    label: &Label,
    found: &[Standing],
    around: &Unexplained,
) -> Vec<Against> {
    let key = moment.keys.likeliest();
    let steps = f64::from(moment.keys.steps_in(label, key));
    let in_key = Some((key_name(key, label.key.tonic), chords::place_name(label.chord(), key)));
    let mut listed: Vec<Against> = found.iter().flat_map(Standing::against).collect();
    let returning = moment.returning.filter(|returning| !returning.is_of(label.chord()));
    listed.extend(returning.map(|returning| Against {
        notes: returning.members().map(tpc_name).collect(),
        ..Against::counted(Reason::Returning, CHANGES_AWAY_AND_BACK, NOTE)
    }));
    // The same two changes aren't counted twice.
    let goes_on = moment.over_its_root.filter(|goes_on| returning.is_none() && goes_on.speaks_against(label));
    listed.extend(goes_on.map(|goes_on| {
        let about = match goes_on.stage {
            Stage::DominantHeard => Reason::OverDominant,
            Stage::DominantOfCadence => Reason::CadenceDominant,
            Stage::TonicOfCadence => Reason::CadenceTonic,
        };
        Against { notes: goes_on.notes(), ..Against::counted(about, CHANGES_AWAY_AND_BACK, NOTE) }
    }));
    listed.extend([
        Against::counted(Reason::AroundOutside, around.outside, NOTE),
        Against::counted(Reason::AroundMissing, around.missing, NOTE),
        Against { in_key, ..Against::counted(Reason::Steps, steps, STEP) },
    ]);
    listed.retain(|against| against.times > 0.0);
    listed
}
