//! The new readings that the search proposes for a segment opening on a slice.

use crate::engine::chord::rules::Proposers;
use crate::engine::decision::{Decided, Reason, found_or};
use crate::engine::key::hooks::{Admitted, NotAdmitted};
use crate::engine::model::{ChordSegment, Reading};
use crate::engine::moment::Moment;
use crate::engine::parents::opens::KeptOut;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::listener::fires;
use crate::engine::search::segment_extension::open_segment;
use crate::pitch::Tpc;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use crate::theory::label::Label;

/// A chord proposed for a segment opening on a slice.
pub struct ProposedChord {
    pub chord: Chord,
    /// The proposers that offer it.
    pub by: Proposers,
    /// The chord segment that the chord opens on the slice.
    pub segment: ChordSegment,
}

/// A new reading for a segment opening on a slice.
pub struct Opening {
    pub reading: Reading,
    /// The index of the reading's chord in `Proposals::chords`.
    pub chord_index: usize,
    /// The bass of the reading's chord on the opening slice.
    pub bass: Tpc,
}

impl Opening {
    /// The reading, with its chord over its bass at the slice.
    pub fn label(&self) -> Label {
        let function = self.reading.function;
        Label::new(function.key, function.tonicized, self.reading.chord, self.bass)
    }
}

pub struct Proposals {
    /// The chords proposed, in order and without repeats.
    pub chords: Vec<ProposedChord>,
    /// The new readings considered, in the order proposed.
    pub openings: Vec<Opening>,
    /// The readings that no interpretation held lets the music enter, each with why.
    pub unentered: Vec<(Reading, NotAdmitted)>,
}

/// Proposes chords for a segment opening on the moment's slice, in order and without repeats.
pub fn propose_chords(moment: &Moment, rules: &RuleSet) -> Vec<ProposedChord> {
    let proposed = rules.chord.propose(moment.slices, moment.index);
    if fires::is_on() {
        rules.chord.report_held_resolutions(moment.slices, moment.index, &proposed);
    }
    let propose = |(chord, by)| ProposedChord { chord, by, segment: open_segment(chord, moment, rules) };
    proposed.into_iter().map(propose).collect()
}

/// Why a reading of a chord proposed is not considered: no interpretation holds a key from which it is admitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unentered(NotAdmitted);

impl Reason for Unentered {
    fn rule(&self) -> &'static str {
        KeptOut::NotAdmitted(self.0).rule()
    }
}

/// Which readings of the chords proposed are considered.
pub type Readings = Decided<Reading, Admitted, Unentered>;

/// Proposes new readings of the proposed chords for a segment opening on the moment's slice: those that the
/// admission hooks let open after some interpretation holding one of `held`.
pub fn propose(
    chords: Vec<ProposedChord>,
    moment: &Moment,
    rules: &RuleSet,
    held: &[Option<Key>],
) -> Proposals {
    let admits = |reading: &Reading| first_admitted(held.iter().copied(), reading, rules).map_err(Unentered);
    let all = readings(&chords, moment.slice(), rules);
    let decided = Decided::each(all, |reading| found_or(admits(reading)));
    let openings = decided.kept.iter().map(|(reading, _)| opening(*reading, &chords)).collect();
    let unentered = decided.left_out.into_iter().map(|(reading, Unentered(why))| (reading, why)).collect();
    Proposals { chords, openings, unentered }
}

/// Returns why a reading may be entered from the first of the keys held that admits it, or why it may not from the last.
pub fn first_admitted(
    mut held: impl Iterator<Item = Option<Key>>,
    reading: &Reading,
    rules: &RuleSet,
) -> Result<Admitted, NotAdmitted> {
    let mut admitted = rules.key.admits(held.next().expect("a key is held, or none"), reading);
    for key in held {
        if admitted.is_ok() {
            break;
        }
        admitted = rules.key.admits(key, reading);
    }
    admitted
}

/// Returns every reading of a proposed chord in a proposed key that the interpreters allow,
/// without repeats.
fn readings(chords: &[ProposedChord], slice: &Slice, rules: &RuleSet) -> Vec<Reading> {
    let keys = rules.key.propose(slice);
    let mut readings: Vec<Reading> = Vec::new();
    for &ProposedChord { chord, .. } in chords {
        for &key in &keys {
            for interpret in &rules.key.interpreters {
                readings
                    .extend(interpret(key, chord).into_iter().map(|function| Reading { chord, function }));
            }
        }
    }
    readings.sort_by_key(|r| (r.function.key, r.chord, r.function.tonicized, r.function.category));
    readings.dedup();
    readings
}

fn opening(reading: Reading, chords: &[ProposedChord]) -> Opening {
    let chord_index =
        chords.binary_search_by_key(&reading.chord, |c| c.chord).expect("a reading's chord was proposed");
    let bass = chords[chord_index].segment.bass_tpc();
    Opening { reading, chord_index, bass }
}
