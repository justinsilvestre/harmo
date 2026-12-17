//! The steps of a trace, written as lines: how the reading entered, was held and was offered, or where its path
//! ended. Each step is a plain sentence, then its condition's decision and source, then the code's name.

use super::Traced;
use super::words::{self, Music, cited, line, listed, reading, reading_over_bass};
use harmo::engine::search::audit::Outcome;
use harmo::engine::search::listener::trace::conditions::{self as c, Condition};
use harmo::engine::search::listener::trace::{Fate, FateCount, KeyAtEntry, KeysHeld, Opening, Record, Tried};
use harmo::rules::chord::condition::Ruled;
use harmo::rules::chord::condition::stated::Missing;
use harmo::rules::key::sign::{SignTest, is_diatonic_chord};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;

/// Returns the lines of the trace.
pub fn lines(traced: &Traced, music: Music) -> Vec<String> {
    let record = &traced.record;
    let target = record.target;
    let is_offered = traced.offered.iter().any(|(label, _)| *label == target.reading);
    let verdict = if is_offered { "among" } else { "not among" };
    let mut lines = vec![format!(
        "{}, at {}: {verdict} the readings offered for this moment (the readings offered for a moment are \
         those held {} quarter notes later, here at {}).",
        reading_over_bass(&target.reading),
        music.place(target.at),
        traced.lag,
        music.place(target.until)
    )];
    if !is_offered {
        lines.push(format!("- {}", ending(traced, music)));
    }
    let first_held = record.onward.iter().find(|o| o.states > 0).map(|o| o.slice);
    let steps = match first_held {
        Some(slice) if slice == target.at => [held_path(record, music), after_moment(record, music)].concat(),
        Some(slice) => {
            [unheld_path(record, music), vec![named_later(record, music, slice)], after_moment(record, music)]
                .concat()
        }
        None => unheld_path(record, music),
    };
    let steps = steps.into_iter().chain(offering(traced, music, is_offered));
    lines.extend(steps.map(|step| match step.starts_with("  ") {
        true => step,
        false => format!("- {step}"),
    }));
    lines
}

/// The summary of the trace of a reading not offered: where its path ended, and by which condition.
fn ending(traced: &Traced, music: Music) -> String {
    let record = &traced.record;
    let target = record.target;
    let after = record.onward.iter().filter(|o| o.slice >= target.at);
    let held = after.clone().position(|o| o.states > 0);
    let lost = held.and_then(|first| after.clone().skip(first).find(|o| o.states == 0));
    if let Some(lost) = lost {
        return format!(
            "Summary: ruled out at {}, {}",
            music.place(lost.slice),
            first_drop(record, lost.slice)
        );
    }
    if held.is_some() {
        let (sentence, condition) = left_out(record, music);
        let until = music.place(target.until);
        return format!(
            "Summary: followed until {until}, but not offered there, because {}",
            with_cite(&sentence, &condition)
        );
    }
    let last = record.fates.iter().filter(|f| f.slice <= target.at && is_drop(f.fate)).map(|f| f.slice).max();
    if let Some(last) = last {
        return format!(
            "Summary: ruled out at {}, before the moment, {}",
            music.place(last),
            first_drop(record, last)
        );
    }
    format!("Summary: {}", never_entered_reason(record, music))
}

/// The first condition that dropped interpretations at a slice, as a clause with its citation.
fn first_drop(record: &Record, slice: usize) -> String {
    let drops = distinct_fates(record.fates_at(slice).filter(|f| is_drop(f.fate)).map(|f| f.fate));
    let count =
        |fate: Fate| record.fates_at(slice).filter(|f| f.fate == fate).map(|f| f.count).sum::<usize>();
    match drops.into_iter().max_by_key(|&fate| count(fate)) {
        Some(fate) => {
            let condition = c::of_fate(fate);
            with_cite(&format!("because {}", condition.says), &condition)
        }
        None => "by a test the trace does not record.".to_string(),
    }
}

/// Writes a clause with its condition's citation and code's name, ending the line.
fn with_cite(clause: &str, condition: &Condition) -> String {
    format!("{} {}. · {}", clause.trim_end_matches('.'), cited(condition), condition.code)
}

/// Why a reading never entered, as one clause with its citation.
fn never_entered_reason(record: &Record, music: Music) -> String {
    let target = record.target;
    let wanted = target.reading;
    let name = words::key(wanted.key);
    let chord = words::chord(wanted.chord());
    let Some(proposal) = record.proposals.iter().filter(|p| p.chord).max_by_key(|p| p.slice) else {
        return with_cite(
            &format!("{chord} is never considered from {} to the moment", music.place(target.from)),
            &c::CHORD_PROPOSED,
        );
    };
    let at = music.place(proposal.slice);
    if !proposal.named {
        return with_cite(&format!("at {at}, {chord} is never named {}", reading(&wanted)), &c::VOCABULARY);
    }
    let opening = record.openings.iter().filter(|o| o.slice == proposal.slice).max_by_key(|o| o.parents);
    let Some(opening) = opening else {
        return with_cite(&format!("at {at}, no interpretation being followed admits it"), &c::KEY_ENTRY);
    };
    let kept = opening.kept_from();
    let Some(&(Some(outcome), _)) = kept.iter().filter(|(o, _)| o.is_some()).max_by_key(|(_, n)| *n) else {
        return format!(
            "at {at}, no interpretation being followed could take it as a new chord, for a reason the trace does not \
             record."
        );
    };
    let clause = match outcome {
        Outcome::NoSign => format!("nothing at {at} signals a move to {name}"),
        Outcome::NotAdmitted => format!("at {at}, the keys followed do not let the music enter {name}"),
        Outcome::Restated => {
            format!("at {at}, the chord already followed goes on, so it does not begin as a new chord")
        }
        _ => format!("at {at}, a test kept it out"),
    };
    let condition = match outcome {
        Outcome::NotAdmitted => c::KEY_ENTRY,
        Outcome::NoSign => match why_key_absent_condition(record, wanted.key, proposal.slice, music) {
            Some(condition) => {
                let (condition, dropped) = condition;
                return with_cite(&format!("{name} {dropped}, and {clause}"), &condition);
            }
            None => c::of_outcome(Some(outcome)),
        },
        _ => c::of_outcome(Some(outcome)),
    };
    with_cite(&clause, &condition)
}

/// Where the reading's key left the opening keys before slice `at`, as a condition and a clause.
fn why_key_absent_condition(
    record: &Record,
    key: Key,
    at: usize,
    music: Music,
) -> Option<(Condition, String)> {
    let left =
        record.opening_out.iter().filter(|(slice, k, _)| *k == key && *slice <= at).max_by_key(|o| o.0)?;
    let notes: Vec<String> = left.2.iter().map(|&n| words::pitch(n)).collect();
    let clause = format!(
        "was dropped as a possible key at {}, when {} sounded outside its scale",
        music.place(left.0),
        listed(&notes)
    );
    Some((c::of_fate(Fate::OpeningScale), clause))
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
            1 => ", though one of the interpretations considering it was ruled out on the way".to_string(),
            n => format!(", though {n} of the interpretations considering it were ruled out on the way"),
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
    let verb = if states == 1 { "considers" } else { "consider" };
    let sentence = format!(
        "{}, the moment: {states} of the {held} interpretations followed after it {verb} this chord in {}, as {}",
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
            "{}: the last interpretations considering it were ruled out, as follows.",
            music.where_sounding(lost.slice)
        )];
        steps.extend(dropped(record, lost.slice, music));
        return steps;
    }
    let Some(last) = after.last() else { return Vec::new() };
    let past_only = after.iter().find(|o| o.own == 0);
    let mut sentence = format!(
        "Followed on to {}: of the {} interpretations followed there, {} consider it in their own history or \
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
        "{}: interpretations come to name the moment's chord in {}, from where it began, as that key is put in play",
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
    let when = if last < target.at { ", so none considers it at the moment" } else { "" };
    steps.push(format!(
        "{}: the last interpretations considering this chord in {} were ruled out{when}, as follows.",
        music.where_sounding(last),
        words::key(target.reading.key)
    ));
    steps.extend(dropped(record, last, music));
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
        let sentence = format!(
            "{at}: {} is considered, but no interpretation followed there admits it",
            reading(&wanted)
        );
        steps.push(line(&sentence, &c::of_outcome(Some(harmo::engine::search::audit::Outcome::NotAdmitted))));
        return steps;
    }
    match record.openings.iter().filter(|o| o.slice == proposal.slice).max_by_key(|o| o.parents) {
        Some(opening) => steps.extend(opening_steps(record, opening, music)),
        None => steps
            .push(format!("{at}: {} is proposed, but the trace records no opening of it.", reading(&wanted))),
    }
    steps
}

/// The steps where the reading's chord entered at slice `start`: after how many interpretations it opened, and what
/// kept it from opening after the others.
fn entry_steps(record: &Record, music: Music, start: usize) -> Vec<String> {
    match record.openings.iter().filter(|o| o.slice == start).max_by_key(|o| o.parents) {
        Some(opening) => opening_steps(record, opening, music),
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

/// The step of one opening, with a sub-step for each test that kept it from opening after held interpretations.
fn opening_steps(record: &Record, opening: &Opening, music: Music) -> Vec<String> {
    let total: usize = opening.tried.iter().map(|(_, n)| n).sum();
    let chord = words::chord(opening.reading.chord());
    let can = match opening.parents {
        0 => format!("None of the {total} interpretations being followed can take it as a new chord"),
        1 => format!("One of the {total} interpretations being followed can take it as a new chord"),
        n => format!("{n} of the {total} interpretations being followed can take it as a new chord"),
    };
    let sentence = format!(
        "{}: {chord} is considered here, as {}. {can}",
        music.where_sounding(opening.slice),
        reading_over_bass(&opening.reading)
    );
    let kept = opening.kept_from();
    let alone = match kept.as_slice() {
        [(Some(outcome @ (Outcome::NoSign | Outcome::NotAdmitted)), count)] if *count == total => {
            Some(*outcome)
        }
        _ => None,
    };
    if let Some(outcome) = alone {
        let name = words::key(opening.reading.key);
        let as_reading = reading(&opening.reading);
        let (none, code) = match (total, outcome) {
            (1, Outcome::NoSign) => (
                format!(
                    "The one interpretation being followed cannot move to {name} here, so it cannot read this chord as {as_reading}"
                ),
                "exits::has_sign",
            ),
            (_, Outcome::NoSign) => (
                format!(
                    "None of the {total} interpretations being followed can move to {name} here, so none can read this chord as {as_reading}"
                ),
                "exits::has_sign",
            ),
            (1, _) => (
                format!(
                    "The one interpretation being followed cannot read this chord as {as_reading}, because the keys it follows do not let the music enter {name} here"
                ),
                "key.entry",
            ),
            _ => (
                format!(
                    "None of the {total} interpretations being followed can read this chord as {as_reading}, because the keys they follow do not let the music enter {name} here"
                ),
                "key.entry",
            ),
        };
        let sentence = format!(
            "{}: {chord} is considered here, as {} {}. {none}. · {}, {code}",
            music.where_sounding(opening.slice),
            reading_over_bass(&opening.reading),
            cited(&c::CHORD_PROPOSED),
            c::CHORD_PROPOSED.code
        );
        let mut steps = vec![sentence];
        steps.extend(
            kept_out(record, opening, (outcome, ""), music)
                .into_iter()
                .skip(1)
                .map(|step| step[2..].to_string()),
        );
        return steps;
    }
    let mut steps = vec![line(&sentence, &c::CHORD_PROPOSED)];
    for (outcome, count) in kept {
        match outcome {
            None if count > opening.parents => {
                let merged = c::of_fate(Fate::Merged);
                let first = match opening.parents {
                    1 => "the first".to_string(),
                    n => format!("one of the first {n}"),
                };
                let others = match count - opening.parents {
                    1 => "One other can take it too, but then hears the same from here on as {first}, and merges"
                        .replace("{first}", &first),
                    n => format!("{n} others can take it too, but then hear the same from here on as {first}, and merge"),
                };
                let sentence = format!(
                    "  {others} into it (kept as one of its pasts) {}. · {}",
                    cited(&merged),
                    merged.code
                );
                steps.push(sentence);
            }
            None => {}
            Some(outcome) => {
                let who = who_cannot(count, total, opening.parents);
                steps.extend(kept_out(record, opening, (outcome, &who), music));
            }
        }
    }
    steps
}

/// Writes who cannot take a reading as a new chord: "None of the 117 can take it", "33 others cannot take it".
fn who_cannot(count: usize, total: usize, parents: usize) -> String {
    match (count, parents) {
        (1, _) if total == 1 => "The one interpretation followed cannot take it".to_string(),
        (n, _) if n == total => format!("None of the {n} can take it"),
        (1, 0) => "One of them cannot take it".to_string(),
        (1, _) => "One other cannot take it".to_string(),
        (n, 0) => format!("{n} of them cannot take it"),
        (n, _) => format!("{n} others cannot take it"),
    }
}

/// The most groups of keys held named under a test that kept a reading out.
const KEY_GROUPS_NAMED: usize = 4;

/// The sub-steps of the interpretations after which a test kept the reading from opening: the keys they hold and
/// since where, and what the test found.
fn kept_out(
    record: &Record,
    opening: &Opening,
    (outcome, who): (Outcome, &str),
    music: Music,
) -> Vec<String> {
    let target_key = opening.reading.key;
    let name = words::key(target_key);
    let chord = words::chord(opening.reading.chord());
    let tried: Vec<&(Tried, usize)> =
        opening.tried.iter().filter(|(t, _)| t.outcome == Some(outcome)).collect();
    if outcome == Outcome::Restated {
        let held: Vec<String> = distinct(tried.iter().filter_map(|(t, _)| t.previous.map(|p| reading(&p))));
        let condition = c::of_outcome(Some(outcome));
        let sentence = format!(
            "  {who}: the chord they follow ({}) goes on, so no new chord begins here {}. · {}",
            listed(&held),
            cited(&condition),
            condition.code
        );
        return vec![sentence];
    }
    if !matches!(outcome, Outcome::NoSign | Outcome::NotAdmitted) {
        return vec![format!("  {who}: {}", words_with(&c::of_outcome(Some(outcome))))];
    }
    let mut steps = vec![match outcome {
        Outcome::NoSign => {
            format!("  {who}: nothing here signals a move to {name} after them. · exits::has_sign")
        }
        _ => format!("  {who}: the keys they follow do not let the music enter {name} here. · key.entry"),
    }];
    let mut groups: Vec<(&Option<KeysHeld>, usize)> = Vec::new();
    for (t, n) in &tried {
        match groups.iter_mut().find(|(k, _)| *k == &t.keys) {
            Some(group) => group.1 += n,
            None => groups.push((&t.keys, *n)),
        }
    }
    let total: usize = groups.iter().map(|(_, n)| n).sum();
    let holds_key = |k: &KeysHeld| keys_read(k).iter().any(|held| held.tonic == target_key.tonic);
    if opening.parents > 0 && !opening.tried.iter().any(|(t, _)| t.keys.as_ref().is_some_and(holds_key)) {
        steps.extend(why_key_absent(record, target_key, opening.slice, music));
    }
    let all_opening = groups.iter().all(|(k, _)| k.as_ref().is_none_or(|k| k.opening && k.locals.is_empty()));
    let mut parts: Vec<String> = Vec::new();
    for &(keys, count) in groups.iter().take(KEY_GROUPS_NAMED) {
        let verb = if count == 1 { "follows" } else { "follow" };
        let part = match keys {
            None => format!("{count} {verb} no key yet"),
            Some(keys) if all_opening => match parts.is_empty() {
                true => format!("{count} {verb} {}", words::key(keys.established)),
                false => format!("{count} {}", words::key(keys.established)),
            },
            Some(keys) => format!("{count} {verb} {}", keys_held(record, keys, music)),
        };
        parts.push(part);
    }
    if groups.len() > KEY_GROUPS_NAMED {
        let rest: usize = groups[KEY_GROUPS_NAMED..].iter().map(|(_, n)| n).sum();
        parts.push(format!("{rest} other keys"));
    }
    let of = match groups.len() {
        1 if total == 1 => String::new(),
        _ => format!("Of the {total}: "),
    };
    match all_opening {
        true => {
            let sentence = format!(
                "    {of}{}, each a key still possible from the start (one whose scale holds every note so far), none \
                 yet settled by any sign",
                listed(&parts)
            );
            steps.push(line(&sentence, &c::OPENING_READING));
        }
        false => steps.push(format!("    {of}{}.", parts.join("; "))),
    }
    let mut also: Vec<Key> = Vec::new();
    for (t, _) in &tried {
        let Some(keys) = &t.keys else { continue };
        for key in t.signs.iter().map(|(k, _)| *k) {
            if !keys_read(keys).contains(&key) && !also.contains(&key) {
                also.push(key);
            }
        }
    }
    let example = tried.iter().find_map(|(t, _)| {
        let keys = t.keys.as_ref()?;
        let previous = t.previous?;
        (!keys_read(keys).contains(&previous.key)).then(|| (reading(&previous), words::key(keys.established)))
    });
    if let Some((previous, followed)) = example.filter(|_| !also.is_empty()) {
        steps.push(format!(
            "    (Some interpretations name their last chord in a second key, such as {previous} while following \
             {followed}; signs are checked from that key too.)"
        ));
    }
    if outcome == Outcome::NotAdmitted {
        let mut held: Vec<String> = Vec::new();
        for (t, _) in &tried {
            for key in t.keys.iter().flat_map(keys_read).chain(t.signs.iter().map(|(k, _)| *k)) {
                let key = words::key(key);
                if !held.contains(&key) {
                    held.push(key);
                }
            }
        }
        let sentence = format!(
            "    {chord} does not lie wholly in {name}'s scale, and is no chord of {}",
            words::listed_or(&held)
        );
        steps.push(line(&sentence, &c::KEY_ENTRY));
    }
    if outcome == Outcome::NoSign {
        steps.extend(signs_missing(opening, &tried.iter().collect::<Vec<_>>(), music));
    }
    steps
}

/// The sub-step that says why no interpretation tried holds the reading's key: where it left the opening reading,
/// if it did before slice `at`.
fn why_key_absent(record: &Record, key: Key, at: usize, music: Music) -> Option<String> {
    let name = words::key(key);
    let left =
        record.opening_out.iter().filter(|(slice, k, _)| *k == key && *slice <= at).max_by_key(|o| o.0);
    let Some((slice, _, notes)) = left else {
        return Some(format!(
            "    None of them follows {name}, and the trace records no place where it was dropped."
        ));
    };
    let notes: Vec<String> = notes.iter().map(|&n| words::pitch(n)).collect();
    let sentence = format!(
        "    None of them follows {name}: it was dropped as a possible key at {}, when {} sounded outside its scale",
        music.place(*slice),
        listed(&notes)
    );
    Some(line(&sentence, &c::of_fate(Fate::OpeningScale)))
}

/// The keys an interpretation reads as held: the key established, then its local tonics.
fn keys_read(keys: &KeysHeld) -> Vec<Key> {
    std::iter::once(keys.established).chain(keys.locals.iter().map(|(k, _)| *k)).collect()
}

/// Describes the keys an interpretation holds and how each came into play: "G minor, on which a sign settled the
/// opening reading at m. 2, beat 1 (its tonic triad after its dominant), with no other key in play".
fn keys_held(record: &Record, keys: &KeysHeld, music: Music) -> String {
    let key = keys.established;
    let name = words::key(key);
    let since = keys.since;
    let established = if keys.opening {
        format!("{name}, a key still possible from the start, not yet settled by any sign (decision 4)")
    } else if keys.settled_at_since {
        let way = (record.settle_ways.iter()).filter(|w| w.1 == key && w.0 <= since + 1).max_by_key(|w| w.0);
        let condition = c::of_settle(way.map(|w| w.2));
        format!(
            "{name}, on which a sign settled the keys still possible at {}: {} {}",
            music.where_sounding(way.map_or(since, |w| w.0)),
            condition.says,
            cited(&condition)
        )
    } else if let Some(&(at, _)) =
        record.confirmed.iter().filter(|s| s.1 == key && s.0 <= since + 1).max_by_key(|s| s.0)
    {
        format!(
            "{name}, the key held since {}, where {} {}",
            music.place(at),
            c::CONFIRMED.says,
            cited(&c::CONFIRMED)
        )
    } else {
        format!("{name}, the key held since {}", music.place(since))
    };
    let locals: Vec<String> =
        keys.locals.iter().map(|&(local, since)| local_key(record, (local, since), music)).collect();
    match locals.is_empty() {
        true => format!("{established}, with no other key in play"),
        false => format!("{established}, with {}", listed(&locals)),
    }
}

/// Describes a local tonic in play and the sign that brought it in.
fn local_key(record: &Record, (key, since): (Key, usize), music: Music) -> String {
    let name = words::key(key);
    let sign = (record.signs.iter())
        .filter(|s| s.key.tonic == key.tonic && s.slice <= since + 1)
        .max_by_key(|s| s.slice);
    match sign {
        Some(sign) => {
            let condition = c::of_sign(sign.sign);
            format!(
                "{name} in play as a local tonic since {}, where {} {} {}",
                music.place(sign.slice),
                words::chord(sign.chord),
                condition.says,
                cited(&condition)
            )
        }
        None => format!("{name} in play as a local tonic since {}", music.place(since)),
    }
}

/// The most chords before the reading named where they are no dominant of its key.
const BEFORE_NAMED: usize = 6;

/// The sub-steps that say which signs of the reading's key the code looked for from the keys held and did not find,
/// one for each test, naming the keys it was made from.
fn signs_missing(opening: &Opening, tried: &[&&(Tried, usize)], music: Music) -> Vec<String> {
    let target = opening.reading;
    let key = target.key;
    let name = words::key(key);
    let chord = target.chord();
    let chord_name = words::chord(chord);
    let is_tonic = chord.root == key.tonic && target.tonicized.is_none() && is_diatonic_chord(chord, key);
    let mut befores: [Vec<String>; 2] = [Vec::new(), Vec::new()];
    let mut found: Vec<(String, Condition, Vec<Key>, SignTest)> = Vec::new();
    let mut example: Option<String> = None;
    let ahead = "at the chord or in the two quarter notes after it";
    for t in tried.iter().map(|t| &t.0) {
        for (held, tests) in &t.signs {
            let relative = held.mode == Mode::Minor && key == Key::new(held.tonic - 3, Mode::Major);
            for &(test, _) in tests.iter().filter(|(_, passed)| !passed) {
                let said = match test {
                    SignTest::ForeignSounds => {
                        let foreign: Vec<String> =
                            chord.members().filter(|&m| !held.is_scale_tone(m)).map(words::pitch).collect();
                        format!(
                            "{chord_name}'s notes outside the key followed ({}) do not all sound {ahead}",
                            listed(&foreign)
                        )
                    }
                    SignTest::PointOfModulation if is_diatonic_chord(chord, key) => "POINT".to_string(),
                    SignTest::PointOfModulation => {
                        format!("{chord_name} is not a chord of {name}'s own scale")
                    }
                    SignTest::AugmentedSixth => {
                        format!("{chord_name} is no augmented sixth chord leading to {name}'s dominant")
                    }
                    SignTest::TonicSixFour if !is_tonic => continue,
                    SignTest::TonicSixFour => format!(
                        "it is not {name}'s cadential six-four: that needs {name}'s fifth in the bass and its dominant \
                         over that bass {ahead}"
                    ),
                    SignTest::TonicAfterDominant if !is_tonic => {
                        format!(
                            "{chord_name} is not {name}'s tonic triad, so it is not its tonic after its dominant"
                        )
                    }
                    SignTest::TonicAfterDominant => {
                        let befores = &mut befores[usize::from(relative)];
                        if let Some(before) = t.previous.map(|p| reading(&p))
                            && !befores.contains(&before)
                        {
                            befores.push(before);
                        }
                        format!("BEFORE{}", usize::from(relative))
                    }
                    SignTest::CommonChordBeforeAccidental if relative => format!(
                        "{name} and its relative minor, {}, share one scale, so no note can mark the change",
                        words::key(*held)
                    ),
                    SignTest::CommonChordBeforeAccidental
                        if !(is_diatonic_chord(chord, key) && is_diatonic_chord(chord, *held)) =>
                    {
                        format!("{chord_name} is not a chord of both keys, so it is no common chord")
                    }
                    SignTest::CommonChordBeforeAccidental => {
                        let note = (key.tonic - 7..=key.tonic + 7)
                            .find(|&t| key.is_scale_tone(t) && !held.is_scale_tone(t))
                            .map(|t| format!(" (such as {} against {})", words::pitch(t), words::key(*held)))
                            .unwrap_or_default();
                        example.get_or_insert(note);
                        format!(
                            "no note that belongs to {name} but not to the key followed EXAMPLE sounds {ahead}"
                        )
                    }
                    SignTest::Opening => format!("{chord_name} is neither {name}'s tonic nor its dominant"),
                };
                let condition = c::of_sign_test(test, relative);
                match found.iter_mut().find(|(s, c, _, _)| *s == said && c.basis == condition.basis) {
                    Some((_, _, keys, _)) if keys.contains(held) => {}
                    Some((_, _, keys, _)) => keys.push(*held),
                    None => found.push((said, condition, vec![*held], test)),
                }
            }
        }
    }
    let before = |befores: &[String]| match befores.len() {
        0 => "nothing".to_string(),
        n if n > BEFORE_NAMED => {
            format!("{} and {} others", befores[..BEFORE_NAMED].join(", "), n - BEFORE_NAMED)
        }
        _ => listed(befores),
    };
    let order = |test: SignTest| found.iter().position(|f| f.3 == test);
    let mut found: Vec<_> = found.iter().cloned().map(|f| (order(f.3), f)).collect();
    found.sort_by_key(|(at, _)| *at);
    let mut steps = Vec::new();
    for (_, (said, condition, keys, _)) in found {
        let said = said.replace(" EXAMPLE", example.as_deref().unwrap_or(""));
        let said = match said.strip_prefix("BEFORE") {
            Some(i) => {
                let befores = &befores[usize::from(i == "1")];
                format!("the chord before it ({}) is not a dominant of {name}", before(befores))
            }
            None => said,
        };
        let said = match said.as_str() {
            "POINT" => {
                let named: Vec<String> =
                    keys.iter().map(|&k| reading(&Label::new(k, None, chord, chord.root))).collect();
                format!(
                    "it is already a chord of each key followed ({}), so it marks no move to {name}",
                    listed(&named)
                )
            }
            _ => said,
        };
        let from: Vec<String> = keys.into_iter().map(words::key).collect();
        let basis = cited(&condition);
        let basis = basis.trim_start_matches('(').trim_end_matches(')');
        steps.push(format!("      - {said} (checked from {}; {basis}). · {}", listed(&from), condition.code));
    }
    if !steps.is_empty() {
        steps.insert(0, format!("    Signs of a move to {name} checked, none found:"));
    }
    if steps.is_empty() {
        let place = music.place(opening.slice);
        steps.push(format!(
            "    The trace records no test of a sign made from the keys they hold, at {place}."
        ));
    }
    steps
}

/// The names, each once, in order.
fn distinct(names: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for name in names {
        if !seen.contains(&name) {
            seen.push(name);
        }
    }
    seen
}

/// The most notes, or chords lacking a member, named for the interpretations a condition dropped at a slice.
const NOTES_NAMED: usize = 2;

/// The most chords named for the interpretations a condition dropped at a slice.
const CHORDS_NAMED: usize = 4;

/// The sub-steps of the interpretations dropped at a slice, one for each condition: how many, the chords they held
/// then where those are no longer the moment's, and the note that ruled them out.
fn dropped(record: &Record, slice: usize, music: Music) -> Vec<String> {
    let drops: Vec<&FateCount> = record.fates_at(slice).filter(|f| is_drop(f.fate)).collect();
    if drops.is_empty() {
        return vec!["  (the trace records no test that dropped them)".to_string()];
    }
    let fates = distinct_fates(drops.iter().map(|f| f.fate));
    let step = |fate: Fate| {
        let of_fate: Vec<&&FateCount> = drops.iter().filter(|f| f.fate == fate).collect();
        let count: usize = of_fate.iter().map(|f| f.count).sum();
        let held = distinct(of_fate.iter().filter(|f| f.now != f.reading).map(|f| reading(&f.now)));
        let then = match held.len() {
            0 => String::new(),
            n if n > CHORDS_NAMED => {
                format!(
                    ", holding by then {} and {} more,",
                    held[..CHORDS_NAMED].join(", "),
                    n - CHORDS_NAMED
                )
            }
            _ => format!(", holding by then {},", listed(&held)),
        };
        let which = match count {
            1 => format!("One interpretation{then} is ruled out"),
            n => format!("{n} interpretations{then} are ruled out"),
        };
        let culprits = distinct(of_fate.iter().filter_map(|f| f.culprit.as_ref()).map(|c| music.culprit(c)));
        let missing = distinct(of_fate.iter().filter_map(|f| missing_member(fate, f)));
        let detail = match (culprits.as_slice(), missing.as_slice()) {
            ([], []) => String::new(),
            ([], members) if members.len() > NOTES_NAMED => {
                format!("; here, for one, {}, and {} other chords lack theirs", members[0], members.len() - 1)
            }
            ([], members) => format!("; here {}", words::listed_or(members)),
            ([one], _) => format!("; the note: {one}"),
            (notes, _) if notes.len() > NOTES_NAMED => format!(
                "; the notes: {}; and {} more",
                notes[..NOTES_NAMED].join("; "),
                notes.len() - NOTES_NAMED
            ),
            (notes, _) => format!("; the notes: {}", notes.join("; ")),
        };
        let condition = c::of_fate(fate);
        format!("  {which}: {}{detail} {}. · {}", condition.says, cited(&condition), condition.code)
    };
    fates.into_iter().map(step).collect()
}

/// The member that a chord ruled out as unstated lacks: "its seventh, C, has not sounded".
fn missing_member(fate: Fate, f: &FateCount) -> Option<String> {
    let chord = f.now.chord();
    let (name, index) = match fate {
        Fate::Ruled(Ruled::Unstated(Missing::Root)) => ("root", 0),
        Fate::Ruled(Ruled::Unstated(Missing::Fifth)) => ("raised fifth", 2),
        Fate::Ruled(Ruled::Unstated(Missing::Seventh)) => ("seventh", 3),
        _ => return None,
    };
    let member = chord.members().nth(index)?;
    Some(format!("the {name} of {}, {}, has not sounded", words::chord(chord), words::pitch(member)))
}

/// The fates, each once, in order.
fn distinct_fates(fates: impl Iterator<Item = Fate>) -> Vec<Fate> {
    let mut seen: Vec<Fate> = Vec::new();
    for fate in fates {
        if !seen.contains(&fate) {
            seen.push(fate);
        }
    }
    seen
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
        let sentence = format!(
            "{}: {name} is one of the keys still possible from the start (those whose scale holds every note so far)",
            music.place(start)
        );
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
                "{}: {name} is the key held; a sign settled the keys still possible on it at {}: {}",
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
        "{}: the keys still possible narrow to {}: {}",
        music.where_sounding(at),
        words::key(key),
        condition.says
    );
    Some(line(&sentence, &condition))
}

/// The steps of the offering at the report point: offered and by which step, or where the path ended.
fn offering(traced: &Traced, music: Music, is_offered: bool) -> Vec<String> {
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
    debug_assert!(!is_offered);
    Vec::new()
}

/// The step that says why the offering left out a reading held at the moment.
fn left_out(record: &Record, music: Music) -> (String, Condition) {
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
            true => format!("no state held at the moment that leads on to {until} gives it"),
            false => {
                format!("the states that lead on to {until} give this chord only as {}", listed(&others))
            }
        };
        let condition = if others.is_empty() { c::OFFERED_FROM_STATES } else { c::BASS_HEARD };
        return (sentence, condition);
    }
    let spans: Vec<_> = exact.iter().flat_map(|e| e.spans.iter().copied()).collect();
    if !spans.is_empty() && spans.iter().all(|s| !s.2) {
        let sentence = format!(
            "{} is not in play at {until} on any way the music went on",
            words::key(target.reading.key)
        );
        return (sentence, c::KEY_HEARD);
    }
    if !spans.is_empty() && !spans.iter().any(|s| s.2 && s.3) {
        let span = spans.iter().find(|s| s.2).copied().unwrap_or(spans[0]);
        let sentence = format!(
            "over its chord's span, from {} to {}, the notes do not bear it out",
            music.place(span.0),
            music.place(span.1)
        );
        return (sentence, c::BORNE_OUT);
    }
    if exact.iter().any(|e| e.lacks_member == Some(true)) {
        return ("its root or seventh has not sounded".to_string(), c::IDENTIFYING_MEMBER);
    }
    ("the offering's tests the trace records passed it".to_string(), c::OFFERED_FROM_STATES)
}
