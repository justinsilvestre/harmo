//! Which of the readings judged a run still offers, to find what the wrong ones share.

use super::{Found, Judged, Judgements, Subject};
use crate::compare_runs::position::place_at;
use crate::judging_point::JudgingPoint;
use crate::offered::lists::{ListRun, Offer};
use crate::report::RunRecord;
use crate::runner::BenchPiece;
use harmo::offers::label_relation::{keys_relation, label_relation};
use harmo::theory::label::Label;
use std::collections::HashMap;

/// A reading judged, with what a run offers at its moment.
pub struct AtRun<'a> {
    pub judged: &'a Judged,
    /// The place of the moment, MEASURE.BEAT, as `harmo table` reads it.
    pub place: String,
    pub piece: &'a str,
    /// The first reading offered that is the one judged, or has the chord or key judged.
    pub offered: Option<Offer>,
    /// How the reading differs from the main expert's label there: "key: relative". Empty where the expert gives none.
    pub kind: String,
}

/// Looks up each reading judged in the pieces of a run at its moment. Leaves out those of moments that no expert labels, at
/// which a run records nothing, and says how many they are.
pub fn at_run<'a>(
    judgements: &'a Judgements,
    pieces: &'a [BenchPiece],
    run: &RunRecord,
    point: JudgingPoint,
) -> Result<(Vec<AtRun<'a>>, usize), String> {
    let records: HashMap<&str, _> = run.pieces.iter().map(|record| (record.id.as_str(), record)).collect();
    let (mut found, mut unknown) = (Vec::new(), 0);
    for piece in pieces {
        let judged = judgements.of_piece(&piece.id);
        let Some(record) = records.get(piece.id.as_str()).filter(|_| !judged.is_empty()) else { continue };
        let Some(offers) = record.judged.at(point) else { continue };
        let runs = offers.lists.decode()?;
        for judged in judged {
            match offers_at(&runs, judged.frame()) {
                Some(offers) => found.push(looked_up(judged, piece, offers)),
                None => unknown += 1,
            }
        }
    }
    Ok((found, unknown))
}

fn offers_at(runs: &[ListRun], frame: usize) -> Option<&[Offer]> {
    let run = runs.iter().find(|run| run.first <= frame && frame < run.first + run.length)?;
    Some(&run.offers)
}

fn looked_up<'a>(judged: &'a Judged, piece: &'a BenchPiece, offers: &[Offer]) -> AtRun<'a> {
    let expert = piece.analyses.first().and_then(|(_, labels)| labels.get(judged.frame()).copied().flatten());
    let offered = offers.iter().find(|offer| judged.is_about(&offer.label)).copied();
    AtRun {
        judged,
        place: place_at(&piece.measures, judged.time).unwrap_or_default(),
        piece: &piece.id,
        offered,
        kind: offered
            .zip(expert)
            .map(|(offer, expert)| kind(judged, &offer.label, &expert))
            .unwrap_or_default(),
    }
}

/// How what was judged differs from the expert's label.
fn kind(judged: &Judged, label: &Label, expert: &Label) -> String {
    if label == expert {
        return "the expert's own label".to_string();
    }
    match judged.subject {
        Subject::Key => format!("key: {}", keys_relation(label.key, expert.key)),
        _ => {
            let (layer, relation) = label_relation(label, expert);
            format!("{layer}: {relation}")
        }
    }
}

/// How many readings the judges found so a run still offers, and how many it does not.
pub fn count(found: &[AtRun], verdict: Found) -> (usize, usize) {
    let of_verdict = || found.iter().filter(|at| at.judged.found() == verdict);
    let offered = of_verdict().filter(|at| at.offered.is_some()).count();
    (offered, of_verdict().count() - offered)
}

/// The readings that every judge found wrong and the run still offers, by how they differ from the expert's, the kinds with
/// the most first.
pub fn wrong_by_kind<'a, 'b>(found: &'b [AtRun<'a>]) -> Vec<(&'b str, Vec<&'b AtRun<'a>>)> {
    let mut kinds: Vec<(&str, Vec<&AtRun>)> = Vec::new();
    let wrong = |at: &&AtRun| at.offered.is_some() && at.judged.found() == Found::WrongByAll;
    for at in found.iter().filter(wrong) {
        match kinds.iter_mut().find(|(kind, _)| *kind == at.kind) {
            Some((_, readings)) => readings.push(at),
            None => kinds.push((&at.kind, vec![at])),
        }
    }
    kinds.sort_by_key(|(kind, readings)| (std::cmp::Reverse(readings.len()), *kind));
    kinds
}
