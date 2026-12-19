//! The new readings that the search proposes for a segment opening on a slice.

use crate::engine::key::hooks::HeldKey;
use crate::engine::model::{ChordSegment, Reading};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::segment_extension::open_segment;
use crate::pitch::Tpc;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;

/// A chord proposed for a segment opening on a slice.
pub struct ProposedChord {
    pub chord: Chord,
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

pub struct Proposals {
    /// The chords proposed, in order and without repeats.
    pub chords: Vec<ProposedChord>,
    /// The new readings considered, in the order proposed.
    pub openings: Vec<Opening>,
}

/// Proposes chords for a segment opening on the moment's slice, in order and without repeats.
pub fn propose_chords(moment: &Moment, rules: &RuleSet) -> Vec<ProposedChord> {
    let propose = |chord| propose_chord(chord, moment, rules);
    rules.chord.propose(moment.slices, moment.index).into_iter().map(propose).collect()
}

/// Proposes new readings of the proposed chords for a segment opening on the moment's slice: those that the
/// admission hooks let open after some interpretation holding one of `held`, or whose chord is itself a sign of
/// its key.
pub fn propose(
    chords: Vec<ProposedChord>,
    moment: &Moment,
    rules: &RuleSet,
    held: &[Option<HeldKey>],
) -> Proposals {
    let open = |reading: Reading| opening(reading, &chords);
    let own_sign = |reading: &Reading| crate::rules::key::entry::is_own_sign(reading);
    let admitted =
        |reading: &Reading| own_sign(reading) || held.iter().any(|&key| rules.key.admits(key, reading));
    let all = readings(&chords, moment.slice(), rules);
    if crate::engine::search::listener::trace::is_on() {
        let proposed: Vec<Chord> = chords.iter().map(|c| c.chord).collect();
        let (slices, index) = (moment.slices, moment.index);
        let by = |chord: Chord| {
            (rules.chord.proposers_of(slices, index, chord), rules.chord.unproposed(slices, index, chord))
        };
        crate::engine::search::listener::trace::proposed(moment, &proposed, &all, (&admitted, &by));
    }
    let openings: Vec<Opening> = all.into_iter().filter(admitted).map(open).collect();
    Proposals { chords, openings }
}

fn propose_chord(chord: Chord, moment: &Moment, rules: &RuleSet) -> ProposedChord {
    ProposedChord { chord, segment: open_segment(chord, moment, rules) }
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
