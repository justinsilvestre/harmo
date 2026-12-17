//! A probe of the bass a figure gives (docs/design/listener-state.md, build order step 5): at each slice the main
//! expert labels with a chord, whether the expert's bass is heard as the bass with the expert's chord as the reading,
//! under decision 25's beat and with the first note of a turn in its place, beside the lowest note at the moment or
//! alone.

use harmo::heard::lagged_slice;
use harmo::offers::added::figure::BEAT_LEVEL;
use harmo::pitch::pitch_class;
use harmo::score::frames::FRAME;
use harmo::score::slicing::Slice;
use harmo::score::texture::TextureAnalysis;
use harmo::theory::label::Label;
use harmo_bench::runner::BenchPiece;
use rayon::prelude::*;

/// The ways of hearing the bass compared.
pub const WAYS: [&str; 3] = ["beat", "turn beside lowest", "turn alone"];

/// The counts of one piece: slices labelled, slices where a turn gives the bass, then for each of `WAYS` the slices
/// where the expert's bass is heard.
#[derive(Clone, Debug)]
pub struct BassCounts {
    pub id: String,
    pub counts: [f64; 2 + WAYS.len()],
    /// Where the turn beside the lowest note loses the expert's bass that the beat hears: the slice's place, the
    /// expert's label, the turn's first note and the lowest note sounding.
    pub losses: Vec<(String, String, String, String)>,
}

/// Counts every piece, the report point `lag` quarter notes after each slice.
pub fn probe(pieces: &[BenchPiece], lag: f64) -> Vec<BassCounts> {
    pieces.par_iter().map(|piece| piece_counts(piece, lag)).collect()
}

fn piece_counts(piece: &BenchPiece, lag: f64) -> BassCounts {
    let slices = &piece.slices;
    let analysis = TextureAnalysis::new(slices);
    let labels = &piece.analyses[0].1;
    let mut counts = [0.0; 2 + WAYS.len()];
    let mut losses = Vec::new();
    let name = |note: Option<&harmo::score::slicing::SliceNote>| {
        note.map_or("-".into(), |n| format!("{}{}", harmo::pitch::tpc_name(n.tpc), n.midi / 12 - 1))
    };
    for (now, slice) in slices.iter().enumerate() {
        let Some(label) = labels.get((slice.start / FRAME + 1e-6).floor() as usize).copied().flatten() else {
            continue;
        };
        let report = lagged_slice(slices, now, lag);
        let bass = pitch_class(label.bass());
        let lowest = slice.bass().map(|note| pitch_class(note.tpc));
        let beat = lowest == Some(bass) || beat_member(slices, (now, report), label) == Some(bass);
        let turn_note = analysis.turn_bass(slices, now, report);
        let turn = turn_note.map(|note| pitch_class(note.tpc));
        counts[0] += 1.0;
        counts[1] += f64::from(u8::from(turn.is_some()));
        let heard = match turn {
            Some(turn) => [beat, turn == bass || lowest == Some(bass), turn == bass],
            None => [beat; 3],
        };
        if heard[0] && !heard[1] {
            let place = harmo_bench::compare_runs::position::place_at(&piece.measures, slice.start);
            let label_text = harmo_bench::offered::lists::label_text(&label);
            losses.push((
                place.unwrap_or_default(),
                label_text,
                name(turn_note.as_ref()),
                name(slice.bass()),
            ));
        }
        heard.iter().enumerate().for_each(|(way, &is)| counts[2 + way] += f64::from(u8::from(is)));
    }
    BassCounts { id: piece.id.clone(), counts, losses }
}

/// The pitch class of the member of the label's chord lowest in register among the notes sounding lowest in the
/// beat of slice `now`, up to the report point (decision 25).
fn beat_member(slices: &[Slice], (now, report): (usize, usize), label: Label) -> Option<u8> {
    let onset = (0..=now).rev().find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(now);
    let end = (now + 1..=report).find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(report + 1);
    let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
    let basses = slices[onset..end].iter().filter_map(Slice::bass);
    let lowest =
        basses.filter(|note| members.contains(&pitch_class(note.tpc))).min_by_key(|note| note.midi)?;
    Some(pitch_class(lowest.tpc))
}
