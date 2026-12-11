//! Assigns every wrong frame of a piece to exactly one error kind.

use crate::compare_runs::position::place_of;
use crate::differences::chord_relation::root_position_figure;
use crate::differences::error_kind::{ErrorKind, classify_difference};
use crate::differences::frame_runs::{count_changes, is_shifted};
use crate::differences::piece::context::PieceContext;
use crate::differences::spans::{Span, group_spans};
use crate::differences::tally::drawn::{DrawnPlace, draw_key, keep_drawn};
use crate::differences::tally::{ErrorTally, Example, KindTally, keep_longest};
use crate::equivalence::detail::JudgedReading;
use harmo::score::frames::FRAME;
use harmo::theory::label::Label;
use harmo::theory::label::matching::is_exact_match;

/// A chord change shifted by up to this many quarter notes counts as a timing error.
const TIMING_REACH: f64 = 1.0;

/// A wrong frame: its error kind, the expert's label and the engine's.
pub type WrongFrame = (ErrorKind, Label, Option<Label>);

pub fn tally_errors(context: &PieceContext) -> ErrorTally {
    let main = context.main_frames();
    let engine_frames = main.iter().zip(&context.top).map(|(m, t)| m.and(*t));
    let mut tally = ErrorTally {
        bars: context.piece.measures.len() as u64,
        expert_changes: count_changes(main.iter().copied()),
        engine_changes: count_changes(engine_frames),
        ..ErrorTally::default()
    };
    let view = context.piece.expert_view(0, context.judging);
    let reading = JudgedReading::new(&context.top);
    let mut wrong: Vec<(usize, WrongFrame)> = Vec::new();
    for (frame, expert) in main.iter().enumerate() {
        let Some(expert) = expert else {
            continue;
        };
        tally.frames += 1;
        let engine = context.top[frame];
        let credit = view.credit_in(&reading, frame);
        tally.equivalent += credit.is_some() as u64;
        if engine.is_some_and(|e| is_exact_match(&e, expert)) {
            tally.correct += 1;
            continue;
        }
        let kind = classify_frame(context, frame, expert, engine.as_ref());
        if let Some(credit) = credit {
            *tally.credits.entry(credit.name().to_string()).or_default() += 1;
            kind_entry(&mut tally, kind).equivalent += 1;
        }
        wrong.push((frame, (kind, *expert, engine)));
    }
    for span in group_spans(&wrong) {
        add_span(&mut tally, context, &span);
    }
    tally
}

/// Returns the error kind of every frame the reading ranked first at the end gets wrong against the main analyst.
pub fn frame_kinds(context: &PieceContext) -> Vec<Option<ErrorKind>> {
    let kind = |(frame, expert): (usize, &Option<Label>)| {
        let (expert, engine) = (expert.as_ref()?, context.top[frame]);
        let is_right = engine.is_some_and(|e| is_exact_match(&e, expert));
        (!is_right).then(|| classify_frame(context, frame, expert, engine.as_ref()))
    };
    context.main_frames().iter().enumerate().map(kind).collect()
}

fn classify_frame(context: &PieceContext, frame: usize, expert: &Label, engine: Option<&Label>) -> ErrorKind {
    classify_reading(context, (&context.top, &context.key_runs), frame, (expert, engine))
}

/// Classifies a wrong label of some reading of the piece, such as the reading held at the moment,
/// given the reading's labels and the lengths of its runs of key pairs with the main analyst.
pub fn classify_reading(
    context: &PieceContext,
    (frames, key_runs): (&[Option<Label>], &[usize]),
    frame: usize,
    (expert, engine): (&Label, Option<&Label>),
) -> ErrorKind {
    let reach = (TIMING_REACH / FRAME).round() as usize;
    if context.is_disagreement(frame) {
        return ErrorKind::Disagreement;
    }
    let Some(engine) = engine else {
        return ErrorKind::NoReading;
    };
    if is_shifted(context.main_frames(), frames, frame, reach) {
        ErrorKind::Timing
    } else if let Some(gap) = context.gaps[0][frame].joint_or_equivalent {
        ErrorKind::Unproducible(gap)
    } else {
        classify_difference(expert, engine, key_runs[frame] >= context.sustained_frames)
    }
}

pub fn kind_entry(tally: &mut ErrorTally, kind: ErrorKind) -> &mut KindTally {
    let group = kind.group().to_string();
    tally.kinds.entry(kind.name()).or_insert_with(|| KindTally { group, ..KindTally::default() })
}

pub fn add_span(tally: &mut ErrorTally, context: &PieceContext, span: &Span<WrongFrame>) {
    let (kind, expert, engine) = span.value;
    let kind_tally = kind_entry(tally, kind);
    kind_tally.frames += span.frames as u64;
    if let Some(pair) = pair_name(kind, &expert, engine.as_ref()) {
        *kind_tally.pairs.entry(pair).or_default() += span.frames as u64;
    }
    let example = Example {
        piece: context.piece.id.clone(),
        measure: context.measure_of(span.start),
        frames: span.frames as u64,
        expert: describe(Some(&expert)),
        engine: describe(engine.as_ref()),
    };
    keep_drawn(&mut kind_tally.places, &[drawn_place(context, span.start, &example)]);
    keep_longest(&mut kind_tally.examples, &[example]);
}

/// Places a span, given its first frame and its example, for the draw of its kind.
fn drawn_place(context: &PieceContext, first: usize, example: &Example) -> DrawnPlace {
    let at = place_of(&context.piece.measures, first).unwrap_or_else(|| format!("frame {first}"));
    let key = draw_key(&example.piece, first, example.frames);
    let Example { piece, frames, expert, engine, .. } = example.clone();
    DrawnPlace { piece, at, frames, expert, engine, key }
}

/// Names the pair of figures behind an error, such as "V vs viio", for kinds where pairs recur.
fn pair_name(kind: ErrorKind, expert: &Label, engine: Option<&Label>) -> Option<String> {
    let engine = engine?;
    match kind {
        ErrorKind::Root(_) | ErrorKind::Quality(_) | ErrorKind::Function => {
            Some(format!("{} vs {}", root_position_figure(expert), root_position_figure(engine)))
        }
        ErrorKind::Inversion => Some(format!("{} vs {}", expert.figure(), engine.figure())),
        ErrorKind::Unproducible(_) => Some(expert.figure()),
        ErrorKind::Key { .. } => Some(format!(
            "{}{} vs {}{}",
            mode_mark(expert),
            root_position_figure(expert),
            mode_mark(engine),
            root_position_figure(engine)
        )),
        _ => None,
    }
}

fn mode_mark(label: &Label) -> &'static str {
    match label.key.mode {
        harmo::theory::key::Mode::Major => "M:",
        harmo::theory::key::Mode::Minor => "m:",
    }
}

/// Formats a label with its key, such as "G: V65/V".
pub fn describe(label: Option<&Label>) -> String {
    label.map_or("-".into(), |l| format!("{}: {}", l.key.name(), l.figure()))
}
