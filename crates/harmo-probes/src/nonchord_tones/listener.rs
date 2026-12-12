//! The listener state's chord conditions (`chord::condition`) on the main expert's chords: each label is heard
//! as a hypothesis that follows the expert would hear it, slice by slice from where the label begins, and the
//! frames from the first slice where the conditions rule its chord out to the label's end are counted, by why.
//! Also counted are the frames of labels whose chord may not enter where they begin, by the listener's entry
//! (`search::listener::chord`): where the notes state a chord, nothing points away from the chord before;
//! where they state none, the chord before is not ruled out there.

use super::{Analysis, Place, count_one};
use harmo::engine::chord::hooks::{ChordSliceContext, members_sounding};
use harmo::engine::chord::listening::ChordListening;
use harmo::engine::model::HeldBass;
use harmo::rules::chord::condition::{Ruled, hear};
use harmo::rules::chord::contradiction::{points_to_new_chord, states_no_chord};
use harmo::score::frames::FRAME;
use harmo::theory::chord::Chord;
use harmo_bench::runner::BenchPiece;
use std::collections::BTreeMap;

/// What the listener's chord conditions do to the main expert's chords.
#[derive(Default)]
pub struct ListenerTallies {
    /// Frames from where the conditions rule the label's chord out to the label's end, by why.
    pub ruled: BTreeMap<String, u64>,
    /// Frames of labels whose chord may not enter where they begin, by why.
    pub refused: BTreeMap<String, u64>,
    /// The first slice where each label's chord is ruled out.
    pub places: Vec<Place>,
}

impl ListenerTallies {
    pub fn add(&mut self, part: ListenerTallies) {
        for (sum, part) in [(&mut self.ruled, part.ruled), (&mut self.refused, part.refused)] {
            for (name, n) in part {
                *sum.entry(name).or_default() += n;
            }
        }
        self.places.extend(part.places);
    }
}

/// A chord heard from where its label begins: what the listener holds of it after the last slice heard.
struct Hearing {
    chord: Chord,
    held_bass: Option<HeldBass>,
    members_heard: u8,
    listening: ChordListening,
}

impl Hearing {
    /// Hears one more slice, or returns why the notes rule the chord out there.
    fn hear(&mut self, piece: &BenchPiece, slice: usize, is_opening: bool) -> Result<(), Ruled> {
        self.members_heard |= members_sounding(self.chord, &piece.slices[slice]);
        let mut context =
            ChordSliceContext::at(&piece.slices, slice, self.chord, is_opening).over(self.held_bass);
        context.members_heard = self.members_heard;
        self.listening = hear(&context, if is_opening { ChordListening::default() } else { self.listening })?;
        Ok(())
    }
}

/// Hears each label of the main expert's analysis of a piece, given the slice at each frame.
pub(super) fn walk(
    piece_index: usize,
    piece: &BenchPiece,
    analysis: &Analysis,
    at: &[usize],
) -> ListenerTallies {
    let mut tallies = ListenerTallies::default();
    let mut before: Option<Hearing> = None;
    let mut previous: Option<(Chord, Option<HeldBass>)> = None;
    let mut start = 0;
    while start < analysis.labels.len() {
        let end = (start..analysis.labels.len())
            .find(|&f| analysis.run_starts[f] != start)
            .unwrap_or(analysis.labels.len());
        let Some(label) = analysis.labels[start] else {
            (before, previous, start) = (None, None, end);
            continue;
        };
        let frames = (end - start) as u64;
        if let Some(why) = refusal(piece, at[start], before.as_mut(), label.chord()) {
            count_one(&mut tallies.refused, why.to_string());
            *tallies.refused.get_mut(why).expect("counted") += frames - 1;
        }
        let until = end as f64 * FRAME - 1e-6;
        let slices =
            (at[start]..piece.slices.len()).take_while(|&s| s == at[start] || piece.slices[s].start < until);
        let chord = label.chord();
        let held_bass = held_bass(piece, at[start], previous, chord);
        previous = Some((chord, held_bass));
        let mut hearing =
            Hearing { chord, held_bass, members_heard: 0, listening: ChordListening::default() };
        let mut ruled = None;
        for slice in slices {
            if let Err(why) = hearing.hear(piece, slice, slice == at[start]) {
                ruled = Some((slice, why));
                break;
            }
        }
        before = None;
        match ruled {
            Some((slice, why)) => {
                let lost = (start..end).filter(|&f| at[f] >= slice).count() as u64;
                *tallies.ruled.entry(why.name().to_string()).or_default() += lost;
                let frame = (start..end).find(|&f| at[f] >= slice).unwrap_or(start);
                tallies.places.push(Place {
                    piece: piece_index,
                    frame,
                    slice,
                    note: 0,
                    label,
                    whole: Some(why.name()),
                });
            }
            None => before = Some(hearing),
        }
        start = end;
    }
    tallies
}

/// Returns the lowest note held or struck again at a slice from the slice before, under a change from the chord
/// before to `chord`, as the search hears it (`search::segment_extension::held_bass_after`).
fn held_bass(
    piece: &BenchPiece,
    slice: usize,
    previous: Option<(Chord, Option<HeldBass>)>,
    chord: Chord,
) -> Option<HeldBass> {
    let (before, held_before) = previous.filter(|(before, _)| *before != chord)?;
    let (then, now) = (piece.slices.get(slice.checked_sub(1)?)?.bass()?, piece.slices[slice].bass()?);
    if then.midi != now.midi {
        return None;
    }
    let began_as_chord_tone = match held_before {
        Some(held) if held.midi == now.midi => held.began_as_chord_tone,
        _ => before.member_index_enharmonic(now.tpc).is_some(),
    };
    Some(HeldBass { midi: now.midi, tpc: now.tpc, began_as_chord_tone })
}

/// Returns why a chord may not enter at a slice after the chord heard before it, if it may not.
fn refusal(
    piece: &BenchPiece,
    slice: usize,
    before: Option<&mut Hearing>,
    chord: Chord,
) -> Option<&'static str> {
    let before = before.filter(|before| before.chord != chord)?;
    if !states_no_chord(&piece.slices, slice) {
        let points = points_to_new_chord(&piece.slices, slice, before.chord);
        return (!points).then_some("nothing points away from the chord before");
    }
    before.hear(piece, slice, false).is_ok().then_some("no chord stated, and the chord before not ruled out")
}
