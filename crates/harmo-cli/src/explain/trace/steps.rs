//! The steps of a trace, written as lines: how the reading entered, was held and was offered, or where its path
//! ended. Each step is a plain sentence, then its condition's decision and source, then the code's name.

use super::Traced;
use super::words::{self, Music, cited, line, listed, reading, reading_over_bass};
use harmo::engine::search::listener::trace::conditions::{self as c, Condition};
use harmo::engine::search::listener::trace::{Fate, FateCount, KeyAtEntry, Opening, Record};
use harmo::theory::key::Key;

/// Returns the lines of the trace.
pub fn lines(traced: &Traced, music: Music) -> Vec<String> {
    let record = &traced.record;
    let target = record.target;
    let is_offered = traced.offered.iter().any(|(label, _)| *label == target.reading);
    let verdict = if is_offered { "offered" } else { "not offered" };
    let mut lines = vec![format!(
        "{}, at {}: {verdict} when the readings are offered, at {}.",
        reading_over_bass(&target.reading),
        music.place(target.at),
        music.place(target.until)
    )];
    let first_held = record.onward.iter().find(|o| o.states > 0).map(|o| o.slice);
    let steps = match first_held {
        Some(slice) if slice == target.at => [held_path(record, music), after_moment(record, music)].concat(),
        Some(slice) => {
            [unheld_path(record, music), vec![named_later(record, music, slice)], after_moment(record, music)]
                .concat()
        }
        None => unheld_path(record, music),
    };
    let held_at_moment = first_held.is_some();
    let steps = steps.into_iter().chain(offering(traced, music, held_at_moment));
    lines.extend(steps.map(|step| match step.starts_with("  ") {
        true => step,
        false => format!("- {step}"),
    }));
    lines
}

/// The steps of a reading held at the moment: the key it is named in, where its chord entered, how long it was held
/// and how it stood at the moment.
fn held_path(record: &Record, music: Music) -> Vec<String> {
    let target = record.target;
    let start = record.entry_starts.first().copied().unwrap_or(target.at);
    let mut steps: Vec<String> = key_step(record, music, start).into_iter().collect();
    steps.extend(entry_steps(record, music, start));
    if start < target.at {
        let ruled: usize = (record.fates.iter())
            .filter(|f| f.slice > start && f.slice <= target.at && is_drop(f.fate))
            .map(|f| f.count)
            .sum();
        let on_the_way = match ruled {
            0 => String::new(),
            1 => ", though one of the interpretations holding it was ruled out on the way".to_string(),
            n => format!(", though {n} of the interpretations holding it were ruled out on the way"),
        };
        steps.push(format!("Held from {} to the moment{on_the_way}.", music.place(start)));
    }
    steps.extend(sharpened(record, music, start));
    steps.push(at_moment(record, music));
    steps
}

/// The step at the moment: how many interpretations held give it the reading's chord, and over which basses.
fn at_moment(record: &Record, music: Music) -> String {
    let target = record.target;
    let onward = record.onward.iter().find(|o| o.slice == target.at).copied();
    let (states, held) = onward.map_or((0, 0), |o| (o.states, o.held));
    let mut readings: Vec<String> = Vec::new();
    for fate in record.fates_at(target.at).filter(|f| matches!(f.fate, Fate::Held | Fate::Answer)) {
        let named = reading_over_bass(&fate.reading);
        if !readings.contains(&named) {
            readings.push(named);
        }
    }
    let verb = if states == 1 { "holds" } else { "hold" };
    let sentence = format!(
        "{}, the moment: {states} of the {held} interpretations held after it {verb} this chord in {}, as {}",
        music.place(target.at),
        words::key(target.reading.key),
        listed(&readings)
    );
    line(&sentence, &c::of_fate(Fate::Held))
}

/// The steps after the moment: held on to the report point, or where the last interpretations holding it left.
fn after_moment(record: &Record, music: Music) -> Vec<String> {
    let target = record.target;
    let after: Vec<_> = record.onward.iter().filter(|o| o.slice > target.at).copied().collect();
    if let Some(lost) = after.iter().find(|o| o.states == 0) {
        let mut steps = vec![format!(
            "{}: the last interpretations that held it were ruled out, as follows.",
            music.where_sounding(lost.slice)
        )];
        steps.extend(dropped(record, lost.slice));
        return steps;
    }
    let Some(last) = after.last() else { return Vec::new() };
    let past_only = after.iter().find(|o| o.own == 0);
    let mut sentence = format!(
        "Held on to the report point, {}: of the {} interpretations held there, {} hold it in their own history or \
         among their pasts",
        music.place(last.slice),
        last.held,
        last.states
    );
    if let Some(past) = past_only {
        sentence += &format!(
            "; from {} on, only as a past kept beside interpretations that hear the moment otherwise",
            music.place(past.slice)
        );
        return vec![line(&sentence, &c::of_fate(Fate::Merged))];
    }
    vec![line(&sentence, &c::of_fate(Fate::Held))]
}

/// The step where interpretations come to name the moment's chord in the reading's key after the moment, at slice
/// `slice`.
fn named_later(record: &Record, music: Music, slice: usize) -> String {
    let sentence = format!(
        "{}: interpretations come to name the moment's chord in {}, from where it began, as that key comes into play",
        music.where_sounding(slice),
        words::key(record.target.reading.key)
    );
    line(&sentence, &c::NAMED_ANEW)
}

/// The steps of a reading no interpretation holds at the moment: where it last held and was ruled out, or why it
/// never entered.
fn unheld_path(record: &Record, music: Music) -> Vec<String> {
    let target = record.target;
    let last = record.fates.iter().filter(|f| f.slice <= target.at).map(|f| f.slice).max();
    let Some(last) = last else { return never_entered(record, music) };
    let entered =
        (record.openings.iter()).filter(|o| o.slice <= last && o.parents > 0).map(|o| o.slice).max();
    let mut steps: Vec<String> = Vec::new();
    if let Some(start) = entered {
        steps.extend(key_step(record, music, start));
        steps.extend(entry_steps(record, music, start));
    }
    let when = if last < target.at { ", so none holds it at the moment" } else { "" };
    steps.push(format!(
        "{}: the last interpretations that held this chord in {} were ruled out{when}, as follows.",
        music.where_sounding(last),
        words::key(target.reading.key)
    ));
    steps.extend(dropped(record, last));
    steps
}

/// The steps of a reading never held from the measure before the moment: the chord not proposed, not named so in its
/// key, not admitted, or opened after no interpretation, and why.
fn never_entered(record: &Record, music: Music) -> Vec<String> {
    let target = record.target;
    let wanted = target.reading;
    let chord = words::chord(wanted.chord());
    let proposed = record.proposals.iter().filter(|p| p.chord).max_by_key(|p| p.slice);
    let Some(proposal) = proposed else {
        let sentence = format!(
            "From {} to the moment, the notes never propose {chord}, so the reading never enters; at the moment, \
             at {}",
            music.place(target.from),
            music.where_sounding(target.at)
        );
        return vec![line(&sentence, &c::CHORD_PROPOSED)];
    };
    let at = music.where_sounding(proposal.slice);
    let mut steps = Vec::new();
    if proposal.slice < target.at {
        let sentence = format!(
            "At the moment, at {}, the notes do not propose {chord}",
            music.where_sounding(target.at)
        );
        steps.push(line(&sentence, &c::CHORD_PROPOSED));
    }
    if !proposal.named {
        let sentence =
            format!("{at}: the notes propose {chord}, but no reading of it is {}", reading(&wanted));
        steps.push(line(&sentence, &c::VOCABULARY));
        return steps;
    }
    if !proposal.admitted {
        let sentence =
            format!("{at}: {} is proposed, but no interpretation held there admits it", reading(&wanted));
        steps.push(line(&sentence, &c::of_outcome(Some(harmo::engine::search::audit::Outcome::NotAdmitted))));
        return steps;
    }
    match record.openings.iter().filter(|o| o.slice == proposal.slice).max_by_key(|o| o.parents) {
        Some(opening) => steps.extend(opening_steps(opening, music)),
        None => steps
            .push(format!("{at}: {} is proposed, but the trace records no opening of it.", reading(&wanted))),
    }
    steps
}

/// The steps where the reading's chord entered at slice `start`: after how many interpretations it opened, and what
/// kept it from opening after the others.
fn entry_steps(record: &Record, music: Music, start: usize) -> Vec<String> {
    match record.openings.iter().filter(|o| o.slice == start).max_by_key(|o| o.parents) {
        Some(opening) => opening_steps(opening, music),
        None if start < record.target.from => {
            vec![format!("Its chord began at {}, before the span the trace records.", music.place(start))]
        }
        None => {
            let sentence = format!(
                "{}: its chord began here in another key, and it is named in {} from here once that key comes into \
                 play",
                music.place(start),
                words::key(record.target.reading.key)
            );
            vec![line(&sentence, &c::NAMED_ANEW)]
        }
    }
}

/// The step of one opening, with a sub-step for each test that kept it from opening after a held interpretation.
fn opening_steps(opening: &Opening, music: Music) -> Vec<String> {
    let total: usize = opening.kept_from.iter().map(|(_, n)| n).sum();
    let chord = words::chord(opening.reading.chord());
    let sentence = format!(
        "{}: {chord} is proposed as {}, and opens after {} of the {total} interpretations held",
        music.where_sounding(opening.slice),
        reading_over_bass(&opening.reading),
        opening.parents
    );
    let mut steps = vec![line(&sentence, &c::CHORD_PROPOSED)];
    for &(outcome, count) in &opening.kept_from {
        match outcome {
            Some(_) => steps.push(format!("  not after {count}: {}", words_with(&c::of_outcome(outcome)))),
            None if count > opening.parents => {
                let merged = c::of_fate(Fate::Merged);
                let those = match opening.parents {
                    1 => "that one".to_string(),
                    n => format!("one of those {n}"),
                };
                let sentence = format!(
                    "  after {} more, it leaves the same state as after {those} and is kept as its past {}. · {}",
                    count - opening.parents,
                    cited(&merged),
                    merged.code
                );
                steps.push(sentence);
            }
            None => {}
        }
    }
    steps
}

/// The most chords named for the interpretations a condition dropped at a slice.
const CHORDS_NAMED: usize = 4;

/// The sub-steps of the interpretations dropped at a slice, one for each condition: how many, and the chords they
/// held then where those are no longer the moment's.
fn dropped(record: &Record, slice: usize) -> Vec<String> {
    let drops: Vec<&FateCount> = record.fates_at(slice).filter(|f| is_drop(f.fate)).collect();
    if drops.is_empty() {
        return vec!["  (the trace records no test that dropped them)".to_string()];
    }
    let mut fates: Vec<Fate> = Vec::new();
    for f in &drops {
        if !fates.contains(&f.fate) {
            fates.push(f.fate);
        }
    }
    let step = |fate: Fate| {
        let of_fate: Vec<&&FateCount> = drops.iter().filter(|f| f.fate == fate).collect();
        let count: usize = of_fate.iter().map(|f| f.count).sum();
        let mut held: Vec<String> = Vec::new();
        for f in of_fate.iter().filter(|f| f.now != f.reading) {
            let name = reading(&f.now);
            if !held.contains(&name) {
                held.push(name);
            }
        }
        let then = match held.len() {
            0 => String::new(),
            n if n > CHORDS_NAMED => {
                format!(
                    " (holding by then {} and {} more)",
                    held[..CHORDS_NAMED].join(", "),
                    n - CHORDS_NAMED
                )
            }
            _ => format!(" (holding by then {})", listed(&held)),
        };
        format!("  {count}{then}: {}", words_with(&c::of_fate(fate)))
    };
    fates.into_iter().map(step).collect()
}

/// Writes a condition's clause with its citation and code's name.
fn words_with(condition: &Condition) -> String {
    format!("{} {}. · {}", condition.says, cited(condition), condition.code)
}

/// Reports whether a fate drops the interpretation.
fn is_drop(fate: Fate) -> bool {
    !matches!(fate, Fate::Held | Fate::Answer | Fate::Merged)
}

/// The step that says how the reading's key stood where its chord entered at slice `start`.
fn key_step(record: &Record, music: Music, start: usize) -> Option<String> {
    let key = record.target.reading.key;
    let is_key = |other: Key| other.tonic == key.tonic;
    let holds = |k: &&KeyAtEntry| is_key(k.after.established) || k.after.locals.has_tonic(key.tonic);
    let at_start = || record.keys.iter().filter(|k| k.slice == start);
    let entry = at_start().find(holds).or_else(|| at_start().next())?;
    let (before, after) = (entry.before, entry.after);
    let name = words::key(key);
    if after.opening && is_key(after.established) {
        let sentence = format!("{}: {name} is one of the opening keys", music.place(start));
        return Some(line(&sentence, &c::OPENING_READING));
    }
    if is_key(after.established) {
        return Some(held_key_step(record, music, start));
    }
    let sign = (record.signs.iter()).filter(|s| s.slice <= start && is_key(s.key)).max_by_key(|s| s.slice);
    let in_play =
        before.locals.has_tonic(key.tonic) || after.locals.has_tonic(key.tonic) || is_key(after.established);
    match (sign, in_play) {
        (Some(sign), true) => {
            let since = match sign.start < sign.slice {
                true => format!(", sounding since {},", music.place(sign.start)),
                false => String::new(),
            };
            let sentence = format!(
                "{}: {name} is in play as a local tonic beside {}; the last sign of it before: at {}, {}{since} {}",
                music.place(start),
                words::key(after.established),
                music.place(sign.slice),
                words::chord(sign.chord),
                c::of_sign(sign.sign).says
            );
            Some(line(&sentence, &c::of_sign(sign.sign)))
        }
        _ => {
            let sentence = format!(
                "{}: {name} is not in play, and the chord is named in it before a sign of it",
                music.place(start)
            );
            Some(line(&sentence, &c::of_fate(Fate::PivotUnborne)))
        }
    }
}

/// The step that says how the reading's key came to be the key held, by the last event before slice `start`.
fn held_key_step(record: &Record, music: Music, start: usize) -> String {
    let key = record.target.reading.key;
    let name = words::key(key);
    let is_key = |other: Key| other.tonic == key.tonic;
    let settled = record.settled.iter().filter(|s| s.0 <= start && is_key(s.1)).map(|s| s.0).max();
    let confirmed = record.confirmed.iter().filter(|s| s.0 <= start && is_key(s.1)).map(|s| s.0).max();
    match (settled, confirmed) {
        (_, Some(at)) if settled.is_none_or(|s| s < at) => {
            let sentence = format!(
                "{}: {name} is the key held; at {}, {}",
                music.place(start),
                music.where_sounding(at),
                c::CONFIRMED.says
            );
            line(&sentence, &c::CONFIRMED)
        }
        (Some(at), _) => {
            let way = record.settle_ways.iter().filter(|w| is_key(w.1) && w.0 <= at).max_by_key(|w| w.0);
            let condition = c::of_settle(way.map(|w| w.2));
            let at = way.map_or(at, |w| w.0);
            let sentence = format!(
                "{}: {name} is the key held; the opening reading settled on it at {}: {}",
                music.place(start),
                music.where_sounding(at),
                condition.says
            );
            line(&sentence, &condition)
        }
        _ => line(&format!("{}: {name} is the key held", music.place(start)), &c::KEY_HELD),
    }
}

/// The step where the opening reading sharpened to the reading's key after its chord entered at slice `start`.
fn sharpened(record: &Record, music: Music, start: usize) -> Option<String> {
    let key = record.target.reading.key;
    let &(at, _) = record
        .settled
        .iter()
        .find(|s| s.1.tonic == key.tonic && s.0 > start && s.0 <= record.target.until)?;
    let way = record.settle_ways.iter().filter(|w| w.1.tonic == key.tonic && w.0 <= at).max_by_key(|w| w.0);
    let condition = c::of_settle(way.map(|w| w.2));
    let sentence = format!(
        "{}: the opening reading sharpens to {}: {}",
        music.where_sounding(at),
        words::key(key),
        condition.says
    );
    Some(line(&sentence, &condition))
}

/// The steps of the offering at the report point: offered and by which step, or left out and why.
fn offering(traced: &Traced, music: Music, held_at_moment: bool) -> Vec<String> {
    let record = &traced.record;
    let target = record.target;
    let until = music.place(target.until);
    if let Some((_, step)) = traced.offered.iter().find(|(label, _)| *label == target.reading) {
        let (sentence, condition) = match *step {
            "held" | "past" => (
                format!(
                    "Offered at {until}: a state held at the moment that leads on there gives it, and the notes bear it out"
                ),
                c::BORNE_OUT,
            ),
            step => (
                format!("Offered at {until} as another answer to an open question of a reading held"),
                c::of_offer_step(step),
            ),
        };
        return vec![line(&sentence, &condition)];
    }
    if !held_at_moment {
        return vec![format!("Not offered at {until}: no interpretation held at the moment gives it.")];
    }
    vec![left_out(record, music)]
}

/// The step that says why the offering left out a reading held at the moment.
fn left_out(record: &Record, music: Music) -> String {
    let target = record.target;
    let until = music.place(target.until);
    let exact: Vec<_> = record.offer_entries.iter().filter(|e| e.label == target.reading).collect();
    if exact.is_empty() {
        let others: Vec<String> = (record.offer_entries.iter()).map(|e| reading_over_bass(&e.label)).fold(
            Vec::new(),
            |mut seen, name| {
                if !seen.contains(&name) {
                    seen.push(name);
                }
                seen
            },
        );
        let sentence = match others.is_empty() {
            true => {
                format!("Not offered at {until}: no state held at the moment that leads on there gives it")
            }
            false => format!(
                "Not offered at {until}: the states that lead on there give this chord only as {}",
                listed(&others)
            ),
        };
        let condition = if others.is_empty() { c::OFFERED_FROM_STATES } else { c::BASS_HEARD };
        return line(&sentence, &condition);
    }
    let spans: Vec<_> = exact.iter().flat_map(|e| e.spans.iter().copied()).collect();
    if !spans.is_empty() && spans.iter().all(|s| !s.2) {
        let sentence = format!(
            "Not offered at {until}: {} is not in play there on any way the music went on",
            words::key(target.reading.key)
        );
        return line(&sentence, &c::KEY_HEARD);
    }
    if !spans.is_empty() && !spans.iter().any(|s| s.2 && s.3) {
        let span = spans.iter().find(|s| s.2).copied().unwrap_or(spans[0]);
        let sentence = format!(
            "Not offered at {until}: over its chord's span, from {} to {}, the notes do not bear it out",
            music.place(span.0),
            music.place(span.1)
        );
        return line(&sentence, &c::BORNE_OUT);
    }
    if exact.iter().any(|e| e.lacks_member == Some(true)) {
        return line(
            &format!("Not offered at {until}: its root or seventh has not sounded"),
            &c::IDENTIFYING_MEMBER,
        );
    }
    format!("Not offered at {until}, though the offering's tests the trace records passed it.")
}
