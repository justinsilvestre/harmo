//! Adds to the record of a reading how its key stands in the interpretations that hear it, from their accounts
//! (`harmo::engine::key::account`), once the search is done.

use harmo::engine::key::account::{Differs, KeyAccounts, KeyStanding};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::search::audit::Outcome;
use harmo::engine::search::listener::trace::{GivenUp, KeysHeld, KeysTold, KeysTried, Record, Standings};
use harmo::pitch::Tpc;

/// Tells the keys of a record, or fails where the steps of the search, called again, do not give the keys that it kept.
/// The keys of the interpretations after which the reading was tried are told only where asked for with `with_tried`.
pub fn tell(record: &mut Record, accounts: &KeyAccounts, with_tried: bool) -> Result<(), Differs> {
    let target = record.target;
    let layers = accounts.layers();
    let tonic = target.reading.key.tonic;
    // The interpretations of a slice that hear the reading's chord in its key, from a slice that `begins` accepts.
    let hearing = |slice: usize, begins: &dyn Fn(usize) -> bool| -> Vec<KeyHypothesisId> {
        let ranking = layers.key.ranking(slice).into_iter().flat_map(|ranking| ranking.iter());
        let hears = |id: &KeyHypothesisId| {
            let segment = layers.segment(*id);
            begins(segment.heard.start as usize) && target.holds_chord(&segment.label())
        };
        ranking.filter(hears).collect()
    };
    let mut after =
        (target.at..=target.until).map(|slice| (slice, hearing(slice, &|start| start <= target.at)));
    let given = after.find(|(_, hearing)| !hearing.is_empty());
    let begun: Vec<(usize, Vec<KeyHypothesisId>)> = match &given {
        Some((_, given)) => {
            let mut begun: Vec<(usize, Vec<KeyHypothesisId>)> = Vec::new();
            for id in accounts.beginnings(given) {
                let slice = accounts.slice_of(id);
                match begun.iter_mut().find(|(at, _)| *at == slice) {
                    Some((_, ids)) => ids.push(id),
                    None => begun.push((slice, vec![id])),
                }
            }
            begun
        }
        None => {
            let slices = record.openings.iter().map(|opening| opening.slice);
            slices.map(|slice| (slice, hearing(slice, &|start| start == slice))).collect()
        }
    };
    let stand = |(slice, ids): (usize, Vec<KeyHypothesisId>)| standings(accounts, slice, &ids, tonic);
    let begun: Vec<Standings> = begun.into_iter().map(stand).collect::<Result<_, _>>()?;
    let given = given.map(stand).transpose()?;
    let tried = if with_tried { keys_tried(record, accounts)? } else { Vec::new() };
    record.keys = KeysTold { begun, given, settled: accounts.settled_by(target.until), tried };
    let left = layers.keys_heard.iter().enumerate().take(target.until + 1);
    record.given_up = left
        .flat_map(|(at, heard)| heard.by_all.left.iter().map(move |left| (at, left)))
        .flat_map(|(at, left)| {
            left.keys()
                .iter()
                .map(move |key| GivenUp { at, key, to: left.to(), why: left.why() })
                .collect::<Vec<_>>()
        })
        .collect();
    Ok(())
}

/// Returns the keys of the interpretations after which the reading was tried and kept out for its key, those that hold the
/// same keys together.
fn keys_tried(record: &Record, accounts: &KeyAccounts) -> Result<Vec<KeysTried>, Differs> {
    let mut holding: Vec<(usize, KeysHeld, Vec<KeyHypothesisId>)> = Vec::new();
    for opening in &record.openings {
        for ((tried, _), after) in opening.tried.iter().zip(&opening.after) {
            let tells_keys = matches!(tried.outcome(), Some(Outcome::NoSign | Outcome::NotAdmitted));
            let Some(held) = tried.keys.filter(|_| tells_keys) else { continue };
            match holding.iter_mut().find(|(at, keys, _)| (*at, *keys) == (opening.slice, held)) {
                Some((_, _, ids)) => ids.extend(after),
                None => holding.push((opening.slice, held, after.clone())),
            }
        }
    }
    let tell = |(slice, held, ids): (usize, KeysHeld, Vec<KeyHypothesisId>)| {
        let mut tonics: Vec<Tpc> = Vec::new();
        for key in held.keys() {
            if !tonics.contains(&key.tonic) {
                tonics.push(key.tonic);
            }
        }
        let each: Result<Vec<Vec<KeyStanding>>, Differs> =
            tonics.into_iter().map(|tonic| accounts.of(&ids, tonic)).collect();
        Ok(KeysTried { slice, held, each: each?.concat() })
    };
    holding.into_iter().map(tell).collect()
}

fn standings(
    accounts: &KeyAccounts,
    slice: usize,
    hypotheses: &[KeyHypothesisId],
    tonic: Tpc,
) -> Result<Standings, Differs> {
    let layers = accounts.layers();
    let ranking = layers.key.ranking(slice).expect("the search stored the slice");
    let holds = |id: KeyHypothesisId| {
        let keys = layers.key_memory.keys_now(id);
        keys.is_some_and(|keys| !keys.play.opening && keys.play.established.tonic == tonic)
    };
    Ok(Standings { slice, each: accounts.of(hypotheses, tonic)?, in_all: ranking.iter().all(holds) })
}
