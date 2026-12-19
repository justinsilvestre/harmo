//! The new readings that the search proposes for a segment opening on a slice.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::key::contexts::KeySliceContext;
use crate::engine::key::hooks::HeldKey;
use crate::engine::model::{ChordSegment, Reading};
use crate::engine::moment::Moment;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::segment_extension::open_segment;
use crate::pitch::Tpc;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;

/// A score made of a part from each layer's rules.
#[derive(Clone, Copy, Default)]
pub struct LayerScores {
    pub chord: f32,
    pub key: f32,
}

impl LayerScores {
    /// The scores of a reading that may not open after a history.
    pub const BARRED: LayerScores = LayerScores { chord: f32::NEG_INFINITY, key: f32::NEG_INFINITY };

    #[track_caller]
    pub fn total(self) -> f32 {
        crate::engine::unscored::touched("layer scores total");
        self.chord + self.key
    }
}

/// A chord proposed for a segment opening on a slice.
pub struct ProposedChord {
    pub chord: Chord,
    /// The chord slice rules' score of the chord on the opening slice.
    pub fit: f32,
    /// The chord segment that the chord opens on the slice.
    pub segment: ChordSegment,
}

/// A new reading for a segment opening on a slice, with its fit to that slice.
pub struct Opening {
    pub reading: Reading,
    /// The slice rules' scores of the reading on the opening slice.
    pub fit: LayerScores,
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
    let fit = |reading: Reading| fit_opening(reading, &chords, moment, rules);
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
    let openings: Vec<Opening> = all.into_iter().filter(admitted).map(fit).collect();
    Proposals { chords, openings }
}

fn propose_chord(chord: Chord, moment: &Moment, rules: &RuleSet) -> ProposedChord {
    let fit = rules.chord.score_slice(&ChordSliceContext::at(moment.slices, moment.index, chord, true));
    ProposedChord { chord, fit, segment: open_segment(chord, moment, rules) }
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
    // Listing readings by key first decides the order of readings that fit the slice equally well.
    readings.sort_by_key(|r| (r.function.key, r.chord, r.function.tonicized, r.function.category));
    readings.dedup();
    readings
}

fn fit_opening(reading: Reading, chords: &[ProposedChord], moment: &Moment, rules: &RuleSet) -> Opening {
    let chord_index =
        chords.binary_search_by_key(&reading.chord, |c| c.chord).expect("a reading's chord was proposed");
    let context = KeySliceContext::at(moment.heard(), moment.index, &reading, true);
    let fit = LayerScores { chord: chords[chord_index].fit, key: rules.key.score_slice(&context) };
    let bass = chords[chord_index].segment.bass_tpc();
    Opening { reading, fit, chord_index, bass }
}
