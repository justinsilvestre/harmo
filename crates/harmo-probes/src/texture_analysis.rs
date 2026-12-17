//! A probe of the texture's analysis (`harmo::score::texture`) against the main expert's chords, before any chord
//! condition reads it (docs/design/listener-state.md, build order step 1). At each slice the expert labels with a
//! triad or seventh chord, and over each of the expert's chords as a whole, it counts, for the notes sounding and
//! for the notes found: how often the expert's triad is whole, how often a
//! triad outside the expert's chord is whole, how often the lowest note is the expert's bass, and how often a note
//! struck before the expert's chord began is still sounding or found, in all and among notes outside the chord.

use harmo::heard::lagged_slice;
use harmo::pitch::pitch_class;
use harmo::score::frames::FRAME;
use harmo::score::lines::onset_index;
use harmo::score::slicing::Slice;
use harmo::score::texture::{StruckBetween, TextureAnalysis, TextureNote, Why};
use harmo::theory::chord::Quality;
use harmo::theory::label::Label;
use harmo_bench::runner::BenchPiece;
use rayon::prelude::*;

/// What is counted under each condition, at each slice and over each span of an expert's chord.
pub const MEASURES: [&str; 5] =
    ["expert triad whole", "other triad whole", "expert bass lowest", "note carried", "outside note carried"];

/// The ways of analysis compared: the notes sounding alone, the analysis, then the analysis under a variant.
pub const CONDITIONS: [&str; 3] = ["sounding", "texture", "variant"];

/// The counts of one piece: slices, spans, then for each condition the counts of `MEASURES` per slice and then per
/// span.
#[derive(Clone, Debug)]
pub struct PieceCounts {
    pub id: String,
    pub counts: Vec<f64>,
    /// Places where the analysis differs from the notes sounding in a way the measures count
    /// against it: the slice's place, the expert's label, the measure, and the notes found.
    pub places: Vec<(String, String, &'static str, String)>,
}

/// Where each count of a condition lies in `PieceCounts::counts`.
pub fn column(condition: usize, measure: usize, per_span: bool) -> usize {
    2 + condition * 2 * MEASURES.len() + usize::from(per_span) * MEASURES.len() + measure
}

/// Counts every piece, the report point `lag` quarter notes after each slice.
/// The variant reads the notes struck between a figure's notes by `variant`.
pub fn probe(pieces: &[BenchPiece], lag: f64, variant: StruckBetween) -> Vec<PieceCounts> {
    pieces.par_iter().map(|piece| piece_counts(piece, lag, variant)).collect()
}

/// The expert's chord at a slice: its triad's pitch classes, all its pitch classes, and its bass's.
struct Expert {
    label: Label,
    triad: Vec<u8>,
    members: Vec<u8>,
    bass: u8,
}

fn expert_at(labels: &[Option<Label>], slice: &Slice) -> Option<Expert> {
    let label = (*labels.get((slice.start / FRAME + 1e-6).floor() as usize)?)?;
    let chord = label.chord();
    let has_triad =
        matches!(chord.quality, Quality::Major | Quality::Minor | Quality::Diminished | Quality::Augmented)
            || chord.quality.triad().is_some();
    let members: Vec<u8> = chord.members().map(pitch_class).collect();
    let bass = *members.get(label.inversion as usize)?;
    has_triad.then(|| Expert { label, triad: members[..3].to_vec(), members, bass })
}

fn piece_counts(piece: &BenchPiece, lag: f64, variant: StruckBetween) -> PieceCounts {
    let slices = &piece.slices;
    let analysis = TextureAnalysis::new(slices);
    let varied = TextureAnalysis::reading_struck_between(slices, variant);
    let conditions = CONDITIONS.len();
    let labels = &piece.analyses[0].1;
    let mut counts = vec![0.0; column(conditions, 0, false)];
    let mut places = Vec::new();
    let mut span: Option<(usize, Label)> = None;
    let mut span_seen = vec![[false; MEASURES.len()]; conditions];
    for (index, slice) in slices.iter().enumerate() {
        let Some(expert) = expert_at(labels, slice) else {
            span = None;
            continue;
        };
        let report = lagged_slice(slices, index, lag);
        let begins = span.is_none_or(|(_, label)| label.chord() != expert.label.chord());
        if begins {
            span = Some((index, expert.label));
            counts[1] += 1.0;
            span_seen.iter_mut().for_each(|seen| *seen = [false; MEASURES.len()]);
        }
        let start = span.expect("a span is open").0;
        counts[0] += 1.0;
        let mut found = Vec::new();
        for condition in 0..conditions {
            let notes = match condition {
                0 => sounding(slices, index),
                1 => analysis.notes_at(slices, index, report),
                _ => varied.notes_at(slices, index, report),
            };
            let measured = measure(&expert, &notes, (slices, index, start));
            for (m, &is) in measured.iter().enumerate() {
                counts[column(condition, m, false)] += f64::from(u8::from(is));
                let counts_at_first = m == 2;
                let counts_span = if counts_at_first { begins && is } else { is && !span_seen[condition][m] };
                if counts_span {
                    counts[column(condition, m, true)] += 1.0;
                    span_seen[condition][m] = true;
                }
            }
            found.push((measured, notes));
        }
        let worse = [(1, true), (2, false), (4, true)];
        for (m, worse_when) in worse {
            if found[2].0[m] == worse_when && found[1].0[m] != worse_when {
                let place = harmo_bench::compare_runs::position::place_at(&piece.measures, slice.start);
                let label = harmo_bench::offered::lists::label_text(&expert.label);
                places.push((place.unwrap_or_default(), label, MEASURES[m], notes_text(&found[2].1)));
            }
        }
    }
    PieceCounts { id: piece.id.clone(), counts, places }
}

fn sounding(slices: &[Slice], index: usize) -> Vec<TextureNote> {
    slices[index].notes.iter().map(|&note| TextureNote { note, why: Why::Sounding }).collect()
}

/// Returns, for the notes found at slice `index` of a span of the expert's chord that began at slice `start`, the
/// values of `MEASURES`.
fn measure(
    expert: &Expert,
    found: &[TextureNote],
    (slices, index, start): (&[Slice], usize, usize),
) -> [bool; 5] {
    let mut pcs = 0u16;
    found.iter().for_each(|h| pcs |= 1 << pitch_class(h.note.tpc));
    let has = |pc: u8| pcs & (1 << (pc % 12)) != 0;
    let triad_whole = expert.triad.iter().all(|&pc| has(pc));
    let other_triad = (0..12u8).any(|root| {
        [[4, 7], [3, 7], [3, 6]].iter().any(|[third, fifth]| {
            let triad = [root, (root + third) % 12, (root + fifth) % 12];
            triad.iter().all(|&pc| has(pc)) && !triad.iter().all(|pc| expert.members.contains(pc))
        })
    });
    let lowest = found.iter().min_by_key(|h| h.note.midi).map(|h| pitch_class(h.note.tpc));
    let struck = |h: &TextureNote| match h.why {
        Why::Sounding => onset_index(slices, index, &h.note),
        Why::ImpliedVoice { struck, .. } => struck,
    };
    let carried: Vec<&TextureNote> = found.iter().filter(|h| struck(h) < start).collect();
    let outside = carried.iter().any(|h| !expert.members.contains(&pitch_class(h.note.tpc)));
    [triad_whole, other_triad, lowest == Some(expert.bass), !carried.is_empty(), outside]
}

fn notes_text(found: &[TextureNote]) -> String {
    let name = |h: &TextureNote| {
        let mark = if matches!(h.why, Why::ImpliedVoice { .. }) { "+" } else { "" };
        format!("{mark}{}{}", harmo::pitch::tpc_name(h.note.tpc), h.note.midi / 12 - 1)
    };
    found.iter().map(name).collect::<Vec<_>>().join(" ")
}
