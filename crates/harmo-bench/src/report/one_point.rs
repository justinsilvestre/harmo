//! Reads runs saved when the bench judged the readings offered at one point only, the delay their `settled_lag`
//! names: each figure is moved to the judging point it was made at, and the other point is left empty.

use crate::judging_point::JudgingPoint;
use serde_json::{Map, Value, json};

/// The delay, in quarter notes, from which such a run counts as judged at the end of the piece: longer than any piece.
const PAST_EVERY_END: f64 = 10_000.0;

/// Moves the figures of a run saved with one judging point to where a run with both keeps them. Leaves a run that
/// holds both as it is.
pub fn sort_by_point(run: &mut Value) {
    let lag = run.pointer("/settings/settled_lag").and_then(Value::as_f64);
    let point = match lag.is_some_and(|lag| lag >= PAST_EVERY_END) {
        true => JudgingPoint::End,
        false => JudgingPoint::TwoBars,
    };
    for (list, judged_of) in
        [("sets", set_offers as fn(&mut Map<String, Value>) -> _), ("pieces", judged_offers)]
    {
        for item in run.get_mut(list).and_then(Value::as_array_mut).into_iter().flatten() {
            let Some(item) = item.as_object_mut().filter(|item| !item.contains_key("judged")) else {
                continue;
            };
            if let Some(judged) = judged_of(item) {
                item.insert("judged".into(), json!({ point.key(): judged }));
            }
        }
    }
}

/// Takes a piece's figures out of where a run with one judging point keeps them, or returns `None` where it lacks some.
fn judged_offers(piece: &mut Map<String, Value>) -> Option<Value> {
    let [counts, lists, layers] =
        ["offered", "offered_lists", "layer_alternatives"].map(|name| piece.remove(name));
    let has_all = |experts: &Value| experts.get("layers").is_some() && experts.get("shared").is_some();
    let experts = piece.remove("coverage").filter(has_all);
    let closure = piece.get_mut("closure").and_then(Value::as_object_mut).and_then(|c| c.remove("offered"));
    Some(
        json!({ "counts": counts?, "lists": lists?, "layers": layers?, "experts": experts, "closure": closure }),
    )
}

/// Does the same for a set's figures.
fn set_offers(set: &mut Map<String, Value>) -> Option<Value> {
    let counts = set.remove("offered");
    let agreement = set.get_mut("agreement").and_then(Value::as_object_mut);
    let [layers, shared] = match agreement {
        Some(agreement) => ["layers", "shared"].map(|name| agreement.remove(name)),
        None => [None, None],
    };
    Some(json!({ "counts": counts?, "layers": layers, "shared": shared }))
}
