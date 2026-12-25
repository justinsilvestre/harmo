//! The steps of a trace, written as lines: how the reading entered, was held and was offered, or where its path
//! ended. Each step is a plain sentence, then its condition's rule and source; its decision and the code's name end
//! the line, shown only under `--code`.

use super::Traced;
use super::words::{self, Music, cited, code, line, listed, reading, reading_over_bass};
use harmo::engine::search::audit::Outcome;
use harmo::engine::search::listener::chord::NoEntry;
use harmo::engine::search::listener::trace::conditions::{self as c, Condition};
use harmo::engine::search::listener::trace::{
    Fate, FateCount, KeyAtEntry, KeysHeld, LocalLeft, Opening, Record, SignHeard, Tried,
};
use harmo::offers::evidence::notes::{BassHeard, Lacking};
use harmo::offers::offer::pool::reasons::{LeftOut, Offered};
use harmo::offers::offered::reasons::{LetIn, NotOffered};
use harmo::pitch::Tpc;
use harmo::rules::chord::condition::Ruled;
use harmo::rules::chord::condition::stated::Missing;
use harmo::rules::chord::condition::stray::{Stray, Why};
use harmo::rules::chord::let_go::LetGo;
use harmo::rules::chord::proposal::Unproposed;
use harmo::rules::key::given_up::Left;
use harmo::rules::key::in_play::Sign;
use harmo::rules::key::in_play::key_of_augmented_sixth;
use harmo::rules::key::sign::{SignTest, is_diatonic_chord};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;

/// Returns the lines of the trace: the readings offered, each with why, then the steps to each reading asked about,
/// and with `all` to each reading offered too. Where several readings are traced, the steps their traces share are
/// written once, first, each naming the readings it applies to.
pub fn lines(traced: &Traced, music: Music, all: bool) -> Vec<String> {
    let mut lines = offered_lines(traced, music);
    let mut chains: Vec<(Label, Vec<String>)> = Vec::new();
    for record in std::iter::once(&traced.record).chain(&traced.others) {
        if !chains.iter().any(|(label, _)| *label == record.target.reading) {
            chains.push((record.target.reading, chain(traced, record, music)));
        }
    }
    let offered = traced.offered.iter().filter(|_| all);
    for (label, _, record) in offered {
        if chains.iter().any(|(done, _)| done == label) {
            continue;
        }
        let steps = match record {
            Some(record) => chain(traced, record, music),
            None => vec![format!("Reading: {}: the trace kept no record of it.", reading_over_bass(label))],
        };
        chains.push((*label, steps));
    }
    lines.extend(shared(&chains));
    lines
}

/// A reading's trace split into its heading and its steps, each with the lines under it.
type Split<'a> = (Label, Option<&'a String>, Vec<Vec<String>>);

/// Writes the traces of several readings with the steps they share written once, first: a step, with the lines under
/// it, that two or more traces give word for word, under a line naming the readings it applies to.
fn shared(chains: &[(Label, Vec<String>)]) -> Vec<String> {
    let blocks = |steps: &[String]| -> Vec<Vec<String>> {
        let mut blocks: Vec<Vec<String>> = Vec::new();
        for step in &steps[1.min(steps.len())..] {
            match (step.starts_with("  "), blocks.last_mut()) {
                (true, Some(block)) => block.push(step.clone()),
                _ => blocks.push(vec![step.clone()]),
            }
        }
        blocks
    };
    let split: Vec<Split> =
        chains.iter().map(|(label, steps)| (*label, steps.first(), blocks(steps))).collect();
    let mut common: Vec<(Vec<String>, Vec<Label>)> = Vec::new();
    for (label, _, blocks) in &split {
        for block in blocks {
            let holders: Vec<Label> = split
                .iter()
                .filter(|(_, _, others)| others.contains(block))
                .map(|(other, _, _)| *other)
                .collect();
            if holders.len() > 1 && !common.iter().any(|(seen, _)| seen == block) {
                debug_assert!(holders.contains(label));
                common.push((block.clone(), holders));
            }
        }
    }
    let mut lines = Vec::new();
    let mut groups: Vec<&Vec<Label>> = Vec::new();
    for (_, holders) in &common {
        if !groups.contains(&holders) {
            groups.push(holders);
        }
    }
    for holders in groups {
        let names: Vec<String> = holders.iter().map(reading).collect();
        lines.push(format!("Shared by {}:", listed(&names)));
        let blocks = common.iter().filter(|(_, those)| those == holders);
        lines.extend(blocks.flat_map(|(block, _)| block.iter().cloned()));
    }
    for (_, heading, blocks) in &split {
        lines.extend(heading.cloned());
        let own = blocks.iter().filter(|block| !common.iter().any(|(seen, _)| seen == *block));
        lines.extend(own.flatten().cloned());
    }
    lines
}

/// Returns the steps to one reading, under a heading that names it: "Reading: I in B♭ major, over B♭, at m. 4, beat
/// 1: not among the readings offered for this moment."
pub fn chain(traced: &Traced, record: &Record, music: Music) -> Vec<String> {
    let offered: Vec<Label> = traced.offered.iter().map(|(label, _, _)| *label).collect();
    let music = Music { offered: &offered, ..music };
    let target = record.target;
    let is_offered = traced.offered.iter().any(|(label, _, _)| *label == target.reading);
    let verdict = if is_offered { "among" } else { "not among" };
    let mut lines = vec![format!(
        "Reading: {}, at {}: {verdict} the readings offered for this moment.",
        reading_over_bass(&target.reading),
        music.place(target.at),
    )];
    let unsuggested = unsuggested(record, music);
    if !is_offered {
        lines.push(format!("- Summary: {}", summary(record, music)));
    }
    let first_held = record.onward.iter().find(|o| o.states > 0).map(|o| o.slice);
    let steps = match first_held {
        Some(slice) if slice == target.at => held_path(record, music),
        Some(slice) => [
            unheld_path(record, music),
            vec![named_later(record, music, slice)],
            after_moment(record, music, None),
        ]
        .concat(),
        None => unheld_path(record, music),
    };
    let steps = steps.into_iter().chain(start_told(traced, record, music));
    let earlier = unsuggested.map(|_| format!("Earlier, before {}:", music.place(target.at)));
    // A reading offered has its key's history in the list of readings offered, so it is not told again here.
    let told = (record.entry_starts.first())
        .filter(|_| is_offered && traced.offered.iter().any(|(_, _, r)| r.is_some()))
        .and_then(|&start| key_step(record, music, start));
    let steps = steps.into_iter().filter(|step| Some(step) != told.as_ref());
    let steps = earlier.into_iter().chain(steps).chain(offering(traced, record, music, is_offered));
    lines.extend(steps.map(|step| match step.starts_with("  ") {
        true => step,
        false => format!("- {step}"),
    }));
    lines
}

/// Why a reading is not offered, as a sentence with its citation: the summary of its trace.
pub fn why_not_offered(record: &Record, music: Music) -> String {
    capitalized(&summary(record, music))
}

/// The summary of the trace of a reading not offered: that the notes do not suggest its chord, or where its path ended.
fn summary(record: &Record, music: Music) -> String {
    unsuggested(record, music).unwrap_or_else(|| ending(record, music))
}

/// Where the explanation tells the reading's chord to begin at another place than the first interpretation traced begins
/// it, says where and why.
fn start_told(traced: &Traced, record: &Record, music: Music) -> Option<String> {
    let entered = record.entry_starts.first()?;
    let (_, start) = traced.starts.iter().find(|(label, _)| *label == record.target.reading)?;
    let sentence = format!(
        "The explanation tells its chord to begin at {}, where other interpretations begin it",
        music.place(*start)
    );
    (start != entered).then(|| line(&sentence, &c::START_TOLD))
}

/// Where no interpretation hears the reading at the moment and the notes there do not suggest its chord, says so, with
/// the test each proposer failed there, as one clause with its citation.
fn unsuggested(record: &Record, music: Music) -> Option<String> {
    let target = record.target;
    let held = record.onward.iter().any(|o| o.slice == target.at && o.states > 0);
    let proposal = record.proposals.iter().find(|p| p.slice == target.at)?;
    if held || proposal.chord {
        return None;
    }
    let chord = target.reading.chord();
    let misses = &proposal.missed;
    let sounding: Vec<i32> = music.slices[target.at].notes.iter().map(|n| n.tpc).collect();
    let says = |&test| unproposed_says(test, (chord, &sounding), music.place(target.at));
    let reasons: Vec<String> = misses
        .iter()
        // That nothing sounds is said already, as none of the chord's notes sounding.
        .flat_map(|(_, tests)| tests.iter().filter(|test| **test != Unproposed::Silent).map(says))
        .collect();
    let ids: Vec<&str> = misses.iter().map(|(id, _)| *id).collect();
    let sentence = format!(
        "at {}, the notes do not suggest {}, so no chord begins there as {}: {}",
        music.where_sounding(target.at),
        words::chord(chord),
        reading(&target.reading),
        reasons.join("; ")
    );
    Some(format!("{} {}.{}", sentence, cited(&c::CHORD_PROPOSED), proposers_code(&ids)))
}

/// Says a test by which the notes of a slice do not suggest a chord.
pub fn unproposed_says(
    test: Unproposed,
    (chord, sounding): (harmo::theory::chord::Chord, &[i32]),
    place: String,
) -> String {
    match test {
        Unproposed::TooFewPitches { needed, .. } => {
            let mut members: Vec<i32> =
                sounding.iter().copied().filter(|&tpc| chord.member_index(tpc).is_some()).collect();
            members.sort();
            members.dedup();
            let named: Vec<String> = members.into_iter().map(words::pitch).collect();
            let needed = if needed == 1 { "one is" } else { "two are" };
            match named.as_slice() {
                [] => "none of its notes sounds there".to_string(),
                [one] => format!("of its notes only {one} sounds there, where {needed} needed"),
                notes => format!("of its notes only {} sound there, where {needed} needed", listed(notes)),
            }
        }
        Unproposed::NotOnBeat { .. } => format!(
            "{place} is not counted as a beat in the score's metre, so the chords its voices move into are not \
             looked at"
        ),
        Unproposed::SingleLine => {
            "a single line sounds there, so the chords its voices move into are not looked at".to_string()
        }
        Unproposed::NothingResolves { at_edge: false } => {
            "and no upper voice moves by step within a half note".to_string()
        }
        Unproposed::NothingResolves { at_edge: true } => {
            "and the upper voices move by step exactly a half note later, which the engine reckons as just \
             past the half note it looks ahead"
                .to_string()
        }
        Unproposed::StatesTriad => {
            "and the notes there already state a whole triad over its root, so the voices that move go on to the \
             next chord rather than resolve into it"
                .to_string()
        }
        Unproposed::Silent => "nothing sounds there".to_string(),
        Unproposed::ResolvesElsewhere => {
            "and the notes its voices move into do not make this chord over its bass".to_string()
        }
    }
}

/// Where the path of a reading not offered ended, and by which condition.
fn ending(record: &Record, music: Music) -> String {
    let target = record.target;
    let after = record.onward.iter().filter(|o| o.slice >= target.at);
    let held = after.clone().position(|o| o.states > 0);
    let lost = held.and_then(|first| after.clone().skip(first).find(|o| o.states == 0));
    if let Some(lost) = lost {
        return format!("ruled out at {}, {}", music.place(lost.slice), first_drop(record, lost.slice));
    }
    if held.is_some() {
        let (sentence, condition) = left_out(record, music);
        let until = music.place(target.until);
        return format!(
            "heard so until {until}, but not offered there, because {}",
            with_cite(&sentence, &condition)
        );
    }
    let last = record.fates.iter().filter(|f| f.slice <= target.at && is_drop(f.fate)).map(|f| f.slice).max();
    if let Some(last) = last {
        return format!(
            "ruled out at {}, before the moment, {}",
            music.place(last),
            first_drop(record, last)
        );
    }
    never_entered_reason(record, music)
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
    format!("{} {}.{}", clause.trim_end_matches('.'), cited(condition), code(condition))
}

/// Why a reading never entered, as one clause with its citation.
fn never_entered_reason(record: &Record, music: Music) -> String {
    let target = record.target;
    let wanted = target.reading;
    let name = words::key(wanted.key);
    let chord = words::chord(wanted.chord());
    let Some(proposal) = record.proposals.iter().filter(|p| p.chord).max_by_key(|p| p.slice) else {
        return with_cite(
            &format!("the notes do not suggest {chord} from {} to the moment", music.place(target.from)),
            &c::CHORD_PROPOSED,
        );
    };
    let at = music.place(proposal.slice);
    if !proposal.named {
        return with_cite(&format!("at {at}, {chord} is never named {}", reading(&wanted)), &c::VOCABULARY);
    }
    let opening = record.openings.iter().filter(|o| o.slice == proposal.slice).max_by_key(|o| o.parents);
    let Some(opening) = opening else {
        return with_cite(
            &format!("at {at}, the music does not enter its key from the keys of any interpretation so far"),
            &c::KEY_ENTRY,
        );
    };
    let kept = opening.kept_from();
    let Some(&(Some(outcome), _)) = kept.iter().filter(|(o, _)| o.is_some()).max_by_key(|(_, n)| *n) else {
        return format!(
            "at {at}, no interpretation so far hears a new chord begin there, for a reason the trace does not record."
        );
    };
    let clause = match outcome {
        Outcome::NoSign => format!("nothing at {at} signals a move to {name}"),
        Outcome::NotAdmitted => format!("at {at}, the music does not enter {name} from the current keys"),
        Outcome::Restated => {
            format!("at {at}, the chord already sounding continues, so it does not begin as a new chord")
        }
        Outcome::Unresolved => {
            format!("at {at}, a note outside the chord before it has not yet resolved, so that chord goes on")
        }
        Outcome::PedalLeft => format!(
            "at {at}, a pedal point under the chord before it moves on, and {} does not agree with it",
            words::chord(opening.reading.chord())
        ),
        Outcome::OutsideOpeningScale => {
            format!("at {at}, where the music begins, a note sounds outside {name}'s scale")
        }
        _ => format!("at {at}, a test kept it out"),
    };
    let condition = match outcome {
        Outcome::NotAdmitted => c::KEY_ENTRY,
        Outcome::NoSign => match why_key_absent_condition(
            record,
            (
                wanted.key,
                &opening
                    .tried
                    .iter()
                    .filter_map(|t| t.0.keys.as_ref())
                    .flat_map(keys_read)
                    .collect::<Vec<_>>(),
            ),
            proposal.slice,
            music,
        ) {
            Some((condition, sentence)) => {
                let no_sign = c::of_outcome(Some(outcome));
                return format!(
                    "{sentence} {}. Nothing at {at} points back to {name}; see below.{}{}",
                    cited(&condition),
                    code(&condition),
                    code(&no_sign)
                );
            }
            None => c::of_outcome(Some(outcome)),
        },
        _ => c::of_outcome(Some(outcome)),
    };
    with_cite(&clause, &condition)
}

/// The last change before slice `at` by which the reading's key stopped standing in every interpretation kept, as a
/// condition and a clause: dropped as a possible opening key by notes outside its scale, a local key lapsing, or the
/// key established giving way.
fn why_key_absent_condition(
    record: &Record,
    (key, alive): (Key, &[Key]),
    at: usize,
    music: Music,
) -> Option<(Condition, String)> {
    let standing = &record.standing;
    let lost = (1..standing.len())
        .rev()
        .find(|&i| standing[i].0 <= at && standing[i - 1].1.any() && !standing[i].1.any())?;
    let (slice, before) = (standing[lost].0, standing[lost - 1].1);
    let given_up =
        record.given_up.iter().filter(|g| g.key.tonic == key.tonic && g.at <= slice).max_by_key(|g| g.at);
    if let Some(given_up) = given_up.filter(|_| before.established) {
        let clause = format!(
            "{} was given up for {} at {}",
            words::key(key),
            words::key(given_up.to),
            music.place(given_up.at)
        );
        return Some((c::of_given_up(given_up.why), clause));
    }
    if before.established {
        let clause = format!("{} stopped being the current key at {}", words::key(key), music.place(slice));
        return Some((c::KEY_HELD, clause));
    }
    if before.local {
        return Some(local_left(record, key, lost, music));
    }
    let left = record.opening_out.iter().filter(|(s, k, _)| *k == key && *s <= slice).max_by_key(|o| o.0)?;
    let notes: Vec<String> = left.2.iter().map(|&n| words::pitch_against(n, key)).collect();
    let clause = format!(
        "{} at {} ruled {} out as a key{}",
        listed(&notes),
        music.place(left.0),
        words::key(key),
        raised_degree(&left.2, alive)
    );
    Some((c::of_fate(Fate::OpeningScale), clause))
}

/// How the reading's key, a local key, left the interpretations that lead to those held at the moment, by the last
/// time it left them, as a condition and a clause: a sign of a third key bringing that key in in its
/// place, the lapse after its applied chord, or the music going on in the key held. Where it was possible as a local
/// key only in other interpretations, the clause says so, by where it last stood in any (`standing[lost]`).
pub fn local_left(record: &Record, key: Key, lost: usize, music: Music) -> (Condition, String) {
    let standing = &record.standing;
    let name = words::key(key);
    let moment = music.place(record.target.at);
    // Where the key, possible as a local key in some interpretation up to slice `until`, last began to be.
    let begun = |until: usize| {
        let last = standing.iter().rposition(|s| s.0 < until).filter(|&i| standing[i].1.local)?;
        let first = (0..=last).rev().take_while(|&i| standing[i].1.local).last()?;
        Some(standing[first].0)
    };
    let Some((slice, whys)) = record.local_left.as_ref() else {
        let slice = standing[lost].0;
        let from = begun(slice).map_or(String::new(), |from| format!(" from {}", music.place(from)));
        let clause = format!(
            "{name} was last possible as a local key{from} until {}, and only in interpretations that do not lead \
             to those followed at {moment}",
            music.place(slice)
        );
        return (c::OFFERED_FROM_STATES, clause);
    };
    let from = begun(*slice).map_or(String::new(), |from| format!(" from {}", music.place(from)));
    let lead = format!(
        "{name} was last possible as a local key{from} until {}, in the interpretations that lead to those followed \
         at {moment}",
        music.place(*slice)
    );
    // A sign of a third key decides wherever it took the key's place; the lapse or the music going on otherwise.
    let replaced = whys.iter().find_map(|why| match why {
        LocalLeft::Replaced(sign, held) => Some((sign, *held)),
        _ => None,
    });
    if let Some((sign, held)) = replaced {
        let clause = format!(
            "{lead}, where {} {}, and {} took its place",
            sign_brings(sign, held),
            cited(&c::of_sign(sign.sign)),
            words::key(sign.key)
        );
        return (c::LOCAL_REPLACED, clause);
    }
    match whys.contains(&LocalLeft::Lapsed) {
        true => (c::LOCAL_LAPSED, format!("{lead}, where it lapsed")),
        false => (c::LOCAL_ENDED, format!("{lead}, where the music went on in the key held")),
    }
}

/// Says, for a note that ruled a key out at the start, the minor keys still possible that keep it as their raised
/// sixth or seventh, which a minor key's scale holds beside the natural ones: "; F minor and G minor allow E♮, as their
/// raised seventh and sixth".
fn raised_degree(notes: &[i32], alive: &[Key]) -> String {
    let mut keys: Vec<String> = Vec::new();
    let mut degrees: Vec<&str> = Vec::new();
    let mut allowed: Vec<String> = Vec::new();
    for &note in notes {
        for key in
            alive.iter().filter(|k| k.mode == Mode::Minor && (note == k.tonic + 3 || note == k.tonic + 5))
        {
            let name = words::key(*key);
            if !keys.contains(&name) {
                keys.push(name);
                degrees.push(if note == key.tonic + 3 { "sixth" } else { "seventh" });
                let pitch = words::pitch_against(note, Key::new(key.tonic - 3, Mode::Major));
                if !allowed.contains(&pitch) {
                    allowed.push(pitch);
                }
            }
        }
    }
    if keys.is_empty() {
        return String::new();
    }
    let degrees: Vec<String> = degrees.into_iter().map(String::from).collect();
    format!(
        "; {} {} {}, as {} raised {}",
        listed(&keys),
        if keys.len() == 1 { "allows" } else { "allow" },
        listed(&allowed),
        if keys.len() == 1 { "its" } else { "their" },
        listed(&degrees)
    )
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
            0 => "",
            _ => ", though some interpretations hearing it so were ruled out on the way",
        };
        steps.push(format!(
            "Heard so from {} to {}{on_the_way}.",
            music.place(start),
            music.place(target.at)
        ));
    }
    steps.extend(sharpened(record, music, start));
    steps.extend(unfitted(record, music, start));
    // Where the chord begins at the moment, the step of its beginning already says who hears it so there.
    let lead = (start < target.at).then(|| at_moment(record, music));
    steps.extend(after_moment(record, music, lead));
    steps
}

/// The step where the notes fit no chord that any interpretation holds or could begin, after slice `start`, so that each
/// goes on with the chord it held: the first such place up to the report point.
fn unfitted(record: &Record, music: Music, start: usize) -> Option<String> {
    let heard = start + 1..=record.target.until;
    let slice = record.unfitted.iter().copied().find(|slice| heard.contains(slice))?;
    Some(line(&format!("{}: {}", music.where_sounding(slice), c::UNFITTED.says), &c::UNFITTED))
}

/// The clause at the moment: whether every interpretation or only some hear the reading's chord in its key there, and
/// over which basses.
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
    let who = match states == held {
        true => "every interpretation hears",
        false => "only some interpretations hear",
    };
    format!("At {}, {who} this chord as {}", music.place(target.at), listed(&readings))
}

/// The step after the moment, led by the clause at the moment where one is given: held on to the report point, kept
/// only when interpretations were combined, or where the last interpretations holding it were ruled out.
fn after_moment(record: &Record, music: Music, lead: Option<String>) -> Vec<String> {
    let target = record.target;
    let after: Vec<_> = record.onward.iter().filter(|o| o.slice > target.at).copied().collect();
    let joined = |tail: String| match &lead {
        Some(lead) => format!("{lead}; {tail}"),
        None => capitalized(&tail),
    };
    if let Some(lost) = after.iter().find(|o| o.states == 0) {
        let mut steps: Vec<String> =
            lead.iter().map(|lead| words::quiet(lead, &c::of_fate(Fate::Held))).collect();
        steps.push(format!(
            "{}: the last interpretations hearing it so were ruled out, as follows.",
            music.where_sounding(lost.slice)
        ));
        steps.extend(dropped(record, lost.slice, music));
        return steps;
    }
    if let Some(past) = after.iter().find(|o| o.own == 0) {
        let sentence = joined(kept_as_past(music, record, combined_at(record, past.slice)));
        return vec![words::quiet(&sentence, &c::of_fate(Fate::Merged))];
    }
    // How the reading stands at the report point is the step of the offering's, or the summary's.
    lead.iter().map(|lead| words::quiet(lead, &c::of_fate(Fate::Held))).collect()
}

/// The step where interpretations come to name the moment's chord in the reading's key after the moment, at slice
/// `slice`.
fn named_later(record: &Record, music: Music, slice: usize) -> String {
    let sentence = format!(
        "{}: interpretations come to name the moment's chord in {}, from where it began, as that key is brought in",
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
    let when = if last < target.at { ", so none hears it so at the moment" } else { "" };
    steps.push(format!(
        "{}: the last interpretations hearing this chord in {} were ruled out{when}, as follows.",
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
            "From {} to the moment, the notes never suggest {chord}, so the reading never begins; at the moment, \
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
            "At the moment, at {}, the notes do not suggest {chord}",
            music.where_sounding(target.at)
        );
        steps.push(line(&sentence, &c::CHORD_PROPOSED));
    }
    if !proposal.named {
        let sentence = format!("{at}: the notes suggest {chord}, but it is never named {}", reading(&wanted));
        steps.push(line(&sentence, &c::VOCABULARY));
        return steps;
    }
    if proposal.admitted.is_none() {
        let sentence = format!(
            "{at}: the notes suggest {}, but the music does not enter its key there from the keys of any interpretation",
            reading(&wanted)
        );
        steps.push(line(&sentence, &c::of_outcome(Some(harmo::engine::search::audit::Outcome::NotAdmitted))));
        return steps;
    }
    match record.openings.iter().filter(|o| o.slice == proposal.slice).max_by_key(|o| o.parents) {
        Some(opening) => steps.extend(opening_steps(record, opening, music)),
        None => steps.push(format!(
            "{at}: the notes suggest {}, but the trace records no beginning of it.",
            reading(&wanted)
        )),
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
    let as_reading = reading(&opening.reading);
    let can = match opening.parents {
        0 => format!("No interpretation so far hears a new chord begin here as {as_reading}"),
        n if n == total => {
            format!("Every interpretation so far hears a new chord begin here as {as_reading}")
        }
        _ => format!("In some interpretations, a new chord begins here as {as_reading}"),
    };
    let by: Vec<&str> =
        (record.proposals.iter()).find(|p| p.slice == opening.slice).map_or_else(Vec::new, |p| p.by.clone());
    let suggest = suggested(&by);
    let proposed_code = proposers_code(&by);
    let members = |slice: usize| {
        let mut heard: Vec<i32> = (music.slices[slice].notes.iter())
            .map(|n| n.tpc)
            .filter(|&t| opening.reading.chord().member_index(t).is_some())
            .collect();
        heard.sort();
        heard.dedup();
        heard.len()
    };
    let proposed = match c::of_proposers(&by) {
        condition if condition.code == c::CHORD_PROPOSED.code && members(opening.slice) < 2 => c::CHORD_ALONE,
        condition => condition,
    };
    let kept = opening.kept_from();
    let alone = match kept.as_slice() {
        [(Some(outcome @ (Outcome::NoSign | Outcome::NotAdmitted)), count)] if *count == total => {
            Some(*outcome)
        }
        _ => None,
    };
    if let Some(outcome) = alone {
        let name = words::key(opening.reading.key);
        let (none, condition) = match outcome {
            // The sub-steps say that no interpretation hears it so, with the keys they follow.
            Outcome::NoSign => (String::new(), c::of_outcome(Some(outcome))),
            _ => (
                format!(
                    "From the keys of every interpretation so far, the music does not enter {name} here, so none \
                     hears this chord as {as_reading}"
                ),
                c::KEY_ENTRY,
            ),
        };
        let none = if none.is_empty() { String::new() } else { format!(" {none}.") };
        let sentence = format!(
            "{}: {suggest} {chord}, as {} {}.{none}{proposed_code}{}",
            music.where_sounding(opening.slice),
            reading_over_bass(&opening.reading),
            cited(&proposed),
            code(&condition).replacen(" · principle 1", "", 1)
        );
        let mut steps = vec![sentence];
        steps.extend(
            kept_out(record, opening, (outcome, ""), music, true)
                .into_iter()
                .skip(1)
                .map(|step| step[2..].to_string()),
        );
        return steps;
    }
    let sentence = format!(
        "{}: {suggest} {chord}, as {} {}. {can}.{proposed_code}",
        music.where_sounding(opening.slice),
        reading_over_bass(&opening.reading),
        cited(&proposed)
    );
    let mut steps = vec![sentence];
    if opening.tried.iter().any(|(t, _)| t.is_reheard()) {
        let sentence = format!(
            "  {}: in some interpretations the notes rule out the chord held before, so they hear it give way here, \
             in the keys they hold",
            music.place(opening.slice)
        );
        steps.push(line(&sentence, &c::REHEARD));
    }
    for (outcome, count) in kept {
        match outcome {
            None => {}
            Some(outcome) => {
                let who = who_cannot(count, total, opening.parents);
                steps.extend(kept_out(record, opening, (outcome, &who), music, false));
            }
        }
    }
    steps
}

/// Says what suggested a chord, by the rules that proposed it: the notes sounding, or, where only the resolution
/// proposer did, the notes the beat's suspensions or appoggiaturas resolve into.
fn suggested(by: &[&str]) -> &'static str {
    match by {
        ["chord.propose_resolution"] => "the notes this beat resolves into suggest",
        _ => "the notes suggest",
    }
}

/// The code suffix of a chord's proposal: its principle and the rules that proposed it.
fn proposers_code(by: &[&str]) -> String {
    let by = if by.is_empty() { vec![c::CHORD_PROPOSED.code] } else { by.to_vec() };
    format!(" · principle 1 · {}", by.join(" · "))
}

/// Names the interpretations a test applies to: "For every interpretation so far", "For other interpretations".
fn who_cannot(count: usize, total: usize, parents: usize) -> String {
    match (count, parents) {
        (n, _) if n == total => "For every interpretation so far",
        (_, 0) => "For some interpretations",
        _ => "For other interpretations",
    }
    .to_string()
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
    alone: bool,
) -> Vec<String> {
    let target_key = opening.reading.key;
    let name = words::key(target_key);
    let chord = words::chord(opening.reading.chord());
    let tried: Vec<&(Tried, usize)> =
        opening.tried.iter().filter(|(t, _)| t.outcome() == Some(outcome)).collect();
    if outcome == Outcome::Restated {
        let previous: Vec<Label> = {
            let mut seen: Vec<Label> = Vec::new();
            for label in tried.iter().filter_map(|(t, _)| t.previous) {
                if !seen.contains(&label) {
                    seen.push(label);
                }
            }
            seen
        };
        let held: Vec<String> = previous.iter().map(reading).collect();
        let starts: Vec<String> =
            distinct(tried.iter().filter_map(|(t, _)| t.previous_start).map(|s| music.place(s)));
        let since = match starts.as_slice() {
            [] => String::new(),
            starts => format!(", at {}", words::listed_or(starts)),
        };
        let condition = c::of_outcome(Some(outcome));
        let who = match who {
            "For other interpretations" => "In other interpretations",
            "For every interpretation so far" => "In every interpretation so far",
            who => who,
        };
        let sentence = format!(
            "  {who}, {chord} had begun earlier{since}, heard as {}, and continues {}.{}",
            words::listed_or(&held),
            cited(&words::stated(condition)),
            code(&condition)
        );
        let mut items: Vec<(Label, usize)> = Vec::new();
        for (t, _) in &tried {
            if let (Some(label), Some(start)) = (t.previous, t.previous_start)
                && !items.contains(&(label, start))
            {
                items.push((label, start));
            }
        }
        let gone = not_offered(record, &items, music).map(|gone| format!("    {gone}"));
        return [sentence].into_iter().chain(gone).collect();
    }
    if matches!(outcome, Outcome::Unresolved | Outcome::PedalLeft) {
        let mut owed: Vec<String> = Vec::new();
        for culprit in tried.iter().filter_map(|(t, _)| t.owed.as_ref()) {
            let said = music.culprit(culprit);
            if !owed.contains(&said) {
                owed.push(said);
            }
        }
        let first = format!("  {who}, {}", words_with(&c::of_outcome(Some(outcome))));
        return [first].into_iter().chain(owed.into_iter().map(|said| format!("    {said}."))).collect();
    }
    if !matches!(outcome, Outcome::NoSign | Outcome::NotAdmitted) {
        return vec![format!("  {who}, {}", words_with(&c::of_outcome(Some(outcome))))];
    }
    let mut steps = vec![match outcome {
        Outcome::NoSign => {
            format!("  {who}, nothing here signals a move to {name}.{}", code(&c::of_outcome(Some(outcome))))
        }
        _ => format!("  {who}, the music does not enter {name} here from their keys.{}", code(&c::KEY_ENTRY)),
    }];
    let mut groups: Vec<(&Option<KeysHeld>, usize)> = Vec::new();
    for (t, n) in &tried {
        match groups.iter_mut().find(|(k, _)| *k == &t.keys) {
            Some(group) => group.1 += n,
            None => groups.push((&t.keys, *n)),
        }
    }
    let holds_key = |k: &KeysHeld| keys_read(k).iter().any(|held| held.tonic == target_key.tonic);
    if opening.parents > 0 && !opening.tried.iter().any(|(t, _)| t.keys.as_ref().is_some_and(holds_key)) {
        steps.extend(why_key_absent(record, target_key, opening.slice, music));
    }
    let all_opening = groups.iter().all(|(k, _)| k.as_ref().is_none_or(|k| k.opening && k.locals.is_empty()));

    let mut parts: Vec<String> = Vec::new();
    for &(keys, _) in groups.iter().take(KEY_GROUPS_NAMED) {
        let part = match keys {
            None => "no key yet".to_string(),
            Some(keys) if all_opening => words::key(keys.established),
            Some(keys) => keys_held(record, keys, music),
        };
        parts.push(part);
    }
    if groups.len() > KEY_GROUPS_NAMED {
        parts.push("other keys".to_string());
    }
    // Where this test alone kept the reading out, the heading of the signs checked says that none hears it so.
    let intro = match (alone && outcome == Outcome::NoSign, all_opening) {
        (true, true) => Some(format!(
            "    No interpretation, in any of the possible keys ({}), hears it as {}, since nothing signals \
             a move to {name} from them:",
            listed(&parts),
            reading(&opening.reading)
        )),
        (true, false) => {
            Some(format!("    Nothing signals a move to {name} from their keys, so none hears it so:"))
        }
        _ => None,
    };
    match all_opening {
        true if intro.is_some() => {}
        true => {
            let sentence = format!(
                "    The possible keys here are {} (those whose scale holds every note so far, or whose tonic opened the music), none yet settled by any sign",
                listed(&parts)
            );
            steps.push(line(&sentence, &words::stated(c::OPENING_READING)));
        }
        false => steps.push(format!("    Their keys: {}.", parts.join("; "))),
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
        let mut signs = signs_missing(opening, &tried.iter().collect::<Vec<_>>(), (music, all_opening));
        if let Some(intro) = intro {
            match signs.first().is_some_and(|line| line.starts_with("    Nothing signals")) {
                true => signs[0] = intro,
                false => signs.insert(0, intro),
            }
        }
        steps.extend(signs);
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
            "    None of them is in {name}, and the trace records no place where it was ruled out."
        ));
    };
    let notes: Vec<String> = notes.iter().map(|&n| words::pitch_against(n, key)).collect();
    let sentence = format!(
        "    None of them is in {name}: it was ruled out as a key at {}, when {} sounded outside its scale",
        music.place(*slice),
        listed(&notes)
    );
    Some(line(&sentence, &c::of_fate(Fate::OpeningScale)))
}

/// Says a sign that settles the opening's open choice of key, in the key's name: "a cadence in B♭ major".
fn settle_says(condition: &Condition, name: &str) -> String {
    condition.says.replace("the key's", &format!("{name}'s")).replace("the key", name)
}

/// Says that a reading of the moment at slice `at` survives only as a past from slice `past` on: the interpretations
/// that heard the moment so were merged there into others that hear it otherwise, the same from then on.
fn kept_as_past(music: Music, record: &Record, combined: usize) -> String {
    let target = record.target;
    format!(
        "its interpretations were combined at {} with others that are still followed at {}, and those kept this \
         reading of {}",
        music.place(combined),
        music.place(target.until),
        music.place(target.at)
    )
}

/// The keys an interpretation reads as held: the key established, then its local tonics.
fn keys_read(keys: &KeysHeld) -> Vec<Key> {
    std::iter::once(keys.established).chain(keys.locals.iter().map(|(k, _)| *k)).collect()
}

/// Describes the keys an interpretation holds and how each came into play: "G minor, on which a sign settled the
/// opening reading at m. 2, beat 1 (its tonic triad after its dominant), with no other key possible".
fn keys_held(record: &Record, keys: &KeysHeld, music: Music) -> String {
    let key = keys.established;
    let name = words::key(key);
    let since = keys.since;
    let established = if keys.opening {
        format!("{name}, one of the possible keys from the start, not yet settled by any sign")
    } else if keys.settled_at_since {
        let way = (record.settle_ways.iter()).filter(|w| w.1 == key && w.0 <= since + 1).max_by_key(|w| w.0);
        let condition = c::of_settle(way.map(|w| w.2));
        format!(
            "{name}, confirmed as the key at {} by {} {}",
            music.where_sounding(way.map_or(since, |w| w.0)),
            settle_says(&condition, &name),
            cited(&words::stated(condition))
        )
    } else if let Some(&(at, _)) =
        record.confirmed.iter().filter(|s| s.1 == key && s.0 <= since + 1).max_by_key(|s| s.0)
    {
        format!(
            "{name}, the current key since {}, where {} {}",
            music.place(at),
            c::CONFIRMED.says,
            cited(&c::CONFIRMED)
        )
    } else if let Some(given_up) =
        record.given_up.iter().filter(|g| g.to == key && g.at <= since + 1).max_by_key(|g| g.at)
    {
        format!(
            "{name}, the current key since {}, where {} was given up for it {}",
            music.place(given_up.at),
            words::key(given_up.key),
            cited(&c::of_given_up(given_up.why))
        )
    } else {
        format!("{name}, the current key since {}", music.place(since))
    };
    let locals: Vec<String> = keys
        .locals
        .iter()
        .map(|&(local, since)| local_key(record, (local, since), keys.established, music))
        .collect();
    match locals.is_empty() {
        true => format!("{established}, with no other key possible"),
        false => format!("{established}, with {}", listed(&locals)),
    }
}

/// Describes a local tonic in play and the sign that brought it in.
fn local_key(record: &Record, (key, since): (Key, usize), established: Key, music: Music) -> String {
    let name = words::key(key);
    let sign = (record.signs.iter())
        .filter(|s| s.key.tonic == key.tonic && s.slice <= since + 1)
        .max_by_key(|s| s.slice);
    match sign {
        Some(sign) => {
            let condition = c::of_sign(sign.sign);
            format!(
                "{name}, also possible as a local key since {}, {} {}",
                music.where_sounding(sign.slice),
                sign_by(sign, established),
                cited(&condition)
            )
        }
        None => format!("{name}, also possible as a local key since {}", music.place(since)),
    }
}

/// Says the chord by which a sign brought a key in, beside the key `established`: for an applied chord, its figure in
/// the key it tonicizes and its notes outside the established key's scale, "by the C dominant seventh chord (V7 in F
/// major), whose E♮ lies outside B♭ major"; for another sign, what the sign is.
fn sign_by(sign: &SignHeard, established: Key) -> String {
    if sign.sign != Sign::Applied {
        let chord = words::chord(sign.chord);
        return format!("through {chord}, which {}", c::of_sign(sign.sign).says);
    }
    // The goal is the key the chord is applied to as the key established reads it; the sign does not wait for the
    // goal's chord to sound (`rules::key::in_play::applied_goal`).
    let applied = Label::new(established, Some(sign.key), sign.chord, sign.chord.root).figure();
    let goal = words::key(sign.key);
    let notes: Vec<String> = sign.chord.members().map(words::pitch).collect();
    let figure = format!("{applied} in {} ({})", words::key(established), notes.join("–"));
    let foreign: Vec<String> = (sign.chord.members())
        .filter(|&m| !established.is_scale_tone(m))
        .map(|m| words::pitch_against(m, established))
        .collect();
    match foreign.as_slice() {
        [] => format!("through {figure}, which points to {goal}"),
        notes => format!(
            "through {figure}, whose {} {} outside {}, even before any {goal} chord sounds",
            listed(notes),
            if notes.len() == 1 { "lies" } else { "lie" },
            words::key(established)
        ),
    }
}

/// Says, as a sentence's body, how a sign brought a key in beside the key `established`: "V7/V in B♭ major (C–E–G–B♭)
/// brings in E♮, which lies outside B♭ major, and so F major, even before any F major chord sounds".
fn sign_brings(sign: &SignHeard, established: Key) -> String {
    let goal = words::key(sign.key);
    if sign.sign != Sign::Applied {
        return format!("{} {}", words::chord(sign.chord), c::of_sign(sign.sign).says);
    }
    let applied = Label::new(established, Some(sign.key), sign.chord, sign.chord.root).figure();
    let notes: Vec<String> = sign.chord.members().map(words::pitch).collect();
    let figure = format!("{applied} in {} ({})", words::key(established), notes.join("–"));
    let foreign: Vec<String> = (sign.chord.members())
        .filter(|&m| !established.is_scale_tone(m))
        .map(|m| words::pitch_against(m, established))
        .collect();
    match foreign.as_slice() {
        [] => format!("{figure} brings in {goal}"),
        notes => format!(
            "{figure} brings in {}, which {} outside {}, and so {goal}, even before any {goal} chord sounds",
            listed(notes),
            if notes.len() == 1 { "lies" } else { "lie" },
            words::key(established)
        ),
    }
}

/// The signs checked from a set of keys, each sentence with its condition.
type SignsFrom = (Vec<Key>, Vec<(String, Condition)>);

/// The most chords before the reading named where they are no dominant of its key.
const BEFORE_NAMED: usize = 3;

/// The sub-steps that say which signs of the reading's key the code looked for from the keys held and did not find,
/// one for each test, naming the keys it was made from.
fn signs_missing(
    opening: &Opening,
    tried: &[&&(Tried, usize)],
    (music, opening_keys): (Music, bool),
) -> Vec<String> {
    let current = if opening_keys { "possible" } else { "current" };
    let target = opening.reading;
    let key = target.key;
    let name = words::key(key);
    let chord = target.chord();
    let chord_name = words::chord(chord);
    let is_tonic = chord.root == key.tonic && target.tonicized.is_none() && is_diatonic_chord(chord, key);
    let mut befores: [Vec<(Label, Option<usize>)>; 2] = [Vec::new(), Vec::new()];
    let mut found: Vec<(String, Condition, Vec<Key>, SignTest)> = Vec::new();
    let mut example: Option<String> = None;
    let mut raised: Vec<String> = Vec::new();
    let window = music.half_note(opening.slice);
    let ahead = format!("at the chord or within {window} after it");
    for t in tried.iter().map(|t| &t.0) {
        for (held, tests) in &t.signs {
            let relative = held.mode == Mode::Minor && key == Key::new(held.tonic - 3, Mode::Major);
            for &(test, _) in tests.iter().filter(|(_, passed)| !passed) {
                let said = match test {
                    SignTest::ForeignSounds => {
                        let foreign: Vec<String> =
                            chord.members().filter(|&m| !held.is_scale_tone(m)).map(words::pitch).collect();
                        format!(
                            "{chord_name}'s notes outside the current key ({}) do not all sound {ahead}",
                            listed(&foreign)
                        )
                    }
                    SignTest::PointOfModulation if is_diatonic_chord(chord, key) => "POINT".to_string(),
                    SignTest::PointOfModulation => {
                        format!("{chord_name} is not a chord of {name}'s own scale")
                    }
                    SignTest::TonicSixFour if !is_tonic => continue,
                    SignTest::TonicSixFour if target.bass() != key.tonic + 1 => continue,
                    SignTest::TonicSixFour => {
                        let third = if key.mode == Mode::Major { key.tonic + 4 } else { key.tonic - 3 };
                        let fifth = words::pitch(key.tonic + 1);
                        format!(
                            "it is not {name}'s cadential six-four: that needs {fifth} in the bass with {} and {} \
                             above, followed within {window} by {name}'s dominant over the same {fifth}",
                            words::pitch(key.tonic),
                            words::pitch(third)
                        )
                    }
                    SignTest::TonicAfterDominant if !is_tonic => {
                        format!(
                            "{chord_name} is not {name}'s tonic triad, so it is not its tonic after its dominant"
                        )
                    }
                    SignTest::TonicAfterDominant => {
                        let befores = &mut befores[usize::from(relative)];
                        if let Some(before) = t.previous.map(|p| (p, t.previous_start))
                            && !befores.iter().any(|b| b.0 == before.0)
                        {
                            befores.push(before);
                        }
                        format!("BEFORE{}", usize::from(relative))
                    }
                    SignTest::CommonChordBeforeAccidental if relative => format!(
                        "{name} is the relative major of {held}. The two keys use the same notes, so no note can show a \
                         move to {name}. The music moves to {name} only when {name}'s dominant chord leads to its \
                         tonic chord, or when a cadence in {name} sounds",
                        held = words::key(*held)
                    ),
                    SignTest::CommonChordBeforeAccidental
                        if !(is_diatonic_chord(chord, key) && is_diatonic_chord(chord, *held)) =>
                    {
                        format!("{chord_name} is not a chord of both keys, so it is no common chord")
                    }
                    SignTest::CommonChordBeforeAccidental => {
                        let note = (key.tonic - 7..=key.tonic + 7)
                            .find(|&t| key.is_scale_tone(t) && !held.is_scale_tone(t))
                            .map(|t| {
                                format!(", such as {}, foreign to {},", words::pitch(t), words::key(*held))
                            })
                            .unwrap_or_default();
                        example.get_or_insert(note);
                        // A minor key's scale holds its raised sixth and seventh too, so those notes of the new
                        // key's scale count as the minor key's own.
                        for t in (key.tonic - 7..=key.tonic + 7).filter(|&t| key.is_scale_tone(t)) {
                            let degree = if t == held.tonic + 3 { "sixth" } else { "seventh" };
                            if held.mode == Mode::Minor && (t == held.tonic + 3 || t == held.tonic + 5) {
                                let said = format!(
                                    "{} belongs to {}, as its raised {degree}",
                                    words::pitch_against(t, *held),
                                    words::key(*held)
                                );
                                if !raised.contains(&said) {
                                    raised.push(said);
                                }
                            }
                        }
                        format!("no note that belongs to {name} but not to that key EXAMPLE sounds {ahead}")
                    }
                    // Only an augmented sixth chord of another key is told to be none of this one.
                    SignTest::AugmentedSixth => match key_of_augmented_sixth(chord) {
                        Some(other) => format!("{chord_name} leads to the dominant of {}", words::key(other)),
                        None => continue,
                    },
                    SignTest::Opening => format!("{chord_name} is neither {name}'s tonic nor its dominant"),
                };
                let condition = c::of_sign_test(test, relative);
                match found.iter_mut().find(|(s, c, _, _)| *s == said && c.name == condition.name) {
                    Some((_, _, keys, _)) if keys.contains(held) => {}
                    Some((_, _, keys, _)) => keys.push(*held),
                    None => found.push((said, condition, vec![*held], test)),
                }
            }
        }
    }
    // The chord heard just before the moment, in the interpretations tried from the line's keys: the same chord
    // heard in another key, or another chord, with where it began; at most `BEFORE_NAMED` readings.
    let before = |befores: &[(Label, Option<usize>)], keys: &[Key], again: bool| {
        let mine: Vec<&(Label, Option<usize>)> =
            befores.iter().filter(|(label, _)| keys.contains(&label.key)).collect();
        let (same, other): (Vec<&&(Label, Option<usize>)>, Vec<_>) =
            mine.iter().partition(|(label, _)| label.chord() == chord);
        let mut by_start: Vec<(Option<usize>, Vec<String>)> = Vec::new();
        for (label, start) in other.iter().take(BEFORE_NAMED) {
            let named = reading_sounding(label, start.map(|start| (start, opening.slice)), music);
            match by_start.iter_mut().find(|(s, _)| s == start) {
                Some((_, names)) => names.push(named),
                None => by_start.push((*start, vec![named])),
            }
        }
        let names: Vec<String> = (by_start.iter())
            .map(|(start, names)| match start {
                Some(start) => format!("{} from {}", words::listed_or(names), music.place(*start)),
                None => words::listed_or(names),
            })
            .collect();
        let names = names.join(", or ");
        // Said a second time, under another set of keys, only the chords not yet named are given.
        let none = match again {
            true => format!("nor did a dominant of {name} come just before it here"),
            false => format!("no dominant of {name} came just before it"),
        };
        match (same.is_empty() || again, names.is_empty()) {
            (false, true) => format!("{none}, as {chord_name} was already sounding"),
            (true, true) => none.clone(),
            (true, false) => format!("{none}; the chord just before it was {names}"),
            (false, false) => format!(
                "{none}; in some interpretations {chord_name} was already sounding, and in others the chord just \
                 before it was {names}"
            ),
        }
    };
    let mut every: Vec<Key> = Vec::new();
    for key in found.iter().flat_map(|f| f.2.iter()) {
        if !every.contains(key) {
            every.push(*key);
        }
    }
    let order = |test: SignTest| found.iter().position(|f| f.3 == test);
    let mut found: Vec<_> = found.iter().cloned().map(|f| (order(f.3), f)).collect();
    found.sort_by_key(|(at, _)| *at);
    let mut steps = Vec::new();
    let mut sets: Vec<SignsFrom> = Vec::new();
    let mut told_before = false;
    for (_, (said, condition, keys, _)) in found {
        let said = match said.contains(" EXAMPLE") && !raised.is_empty() {
            true => format!("{said}. {}", capitalized(&raised.join("; "))),
            false => said,
        };
        let said = said.replace(" EXAMPLE", example.as_deref().unwrap_or(""));
        let said = match said.strip_prefix("BEFORE") {
            Some(i) => {
                let befores = &befores[usize::from(i == "1")];
                let said = before(befores, &keys, told_before);
                told_before = true;
                said
            }
            None => said,
        };
        let said = match said.as_str() {
            "POINT" => {
                let named: Vec<String> =
                    keys.iter().map(|&k| reading(&Label::new(k, None, chord, chord.root))).collect();
                format!(
                    "it is already a chord of each {current} key ({}), so it marks no move to {name}",
                    listed(&named)
                )
            }
            _ => said,
        };
        let mut keys = keys;
        keys.sort_by_key(|k| every.iter().position(|e| e == k));
        match sets.iter_mut().find(|(set, _)| *set == keys) {
            Some((_, lines)) => lines.push((said, condition)),
            None => sets.push((keys, vec![(said, condition)])),
        }
    }
    let one_set = sets.len() == 1;
    for (keys, lines) in sets {
        if !one_set {
            let from: Vec<String> = keys.iter().map(|&k| words::key(k)).collect();
            steps.push(format!("      From {}:", listed(&from)));
        }
        let indent = if one_set { "      - " } else { "        - " };
        // The relative major's two tests rest on one rule, which the first of them states: they are told as one.
        let relative = c::of_sign_test(SignTest::TonicAfterDominant, true).name;
        let (theirs, rest): (Vec<_>, Vec<_>) = lines.into_iter().partition(|(_, c)| c.name == relative);
        steps.extend(rest.iter().map(|(said, condition)| line(&format!("{indent}{said}"), condition)));
        if let Some((_, condition)) = theirs.first() {
            let mut said: Vec<&String> = theirs.iter().map(|(said, _)| said).collect();
            said.sort_by_key(|said| !said.contains("use the same notes"));
            let said: Vec<String> = said.into_iter().cloned().collect();
            let said: Vec<String> = said
                .iter()
                .enumerate()
                .map(|(i, s)| if i == 0 { s.clone() } else { capitalized(s) })
                .collect();
            steps.push(line(&format!("{indent}{}", said.join(". ")), &words::stated(*condition)));
        }
    }
    if !steps.is_empty() {
        let from: Vec<String> = every.iter().map(|&k| words::key(k)).collect();
        let heading = match one_set {
            true => format!("    Nothing signals a move to {name}, checked from {}:", listed(&from)),
            false => format!("    Nothing signals a move to {name}:"),
        };
        steps.insert(0, heading);
    }
    if steps.is_empty() {
        let place = music.place(opening.slice);
        steps.push(format!("    The trace records no test of a sign made from their keys, at {place}."));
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
                let _ = n;
                format!(", by then hearing such chords as {},", listed(&held[..CHORDS_NAMED]))
            }
            _ => format!(", by then hearing {},", listed(&held)),
        };
        let which = match count {
            1 => format!("One interpretation hearing it so{then} is ruled out"),
            _ => format!("Ways of hearing it{then} are ruled out"),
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
        format!("  {which}: {}{detail} {}.{}", condition.says, cited(&condition), code(&condition))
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
    format!("{} {}.{}", condition.says, cited(condition), code(condition))
}

/// Reports whether a fate drops the interpretation.
fn is_drop(fate: Fate) -> bool {
    !matches!(fate, Fate::Held | Fate::Answer | Fate::Merged)
}

/// The step that says how the reading's key stood where its chord entered at slice `start`.
fn key_step(record: &Record, music: Music, start: usize) -> Option<String> {
    let (clause, condition) = key_clause(record, music, start)?;
    Some(line(&format!("{}: {clause}", music.place(start)), &condition))
}

/// How the reading's key stood where its chord entered at slice `start`, as a clause with its condition.
fn key_clause(record: &Record, music: Music, start: usize) -> Option<(String, Condition)> {
    let key = record.target.reading.key;
    let is_key = |other: Key| other.tonic == key.tonic;
    let holds = |k: &&KeyAtEntry| is_key(k.after.established) || k.after.locals.has_tonic(key.tonic);
    let at_start = || record.keys.iter().filter(|k| k.slice == start);
    let holds_exactly = |k: &&KeyAtEntry| k.after.opening && k.after.established == key;
    let entry =
        at_start().find(holds_exactly).or_else(|| at_start().find(holds)).or_else(|| at_start().next())?;
    let (before, after) = (entry.before, entry.after);
    let name = words::key(key);
    if after.opening && is_key(after.established) && after.established != key {
        return Some(other_mode_clause(key, after.established));
    }
    if after.opening && is_key(after.established) {
        let clause = format!(
            "{name} is one of the possible keys from the start, those whose scale holds every note so far, or whose tonic opened the music"
        );
        return Some((clause, c::OPENING_READING));
    }
    if is_key(after.established) {
        return Some(held_key_clause(record, music, start));
    }
    let sign = (record.signs.iter()).filter(|s| s.slice <= start && is_key(s.key)).max_by_key(|s| s.slice);
    let in_play =
        before.locals.has_tonic(key.tonic) || after.locals.has_tonic(key.tonic) || is_key(after.established);
    match (sign, in_play) {
        (Some(sign), true) => {
            let since = match sign.start < sign.slice {
                true => format!(" (sounding since {})", music.place(sign.start)),
                false => String::new(),
            };
            let clause = format!(
                "{name} is also possible here, as a local key beside {}. At {}{since}, {}",
                words::key(after.established),
                music.place(sign.slice),
                sign_brings(sign, after.established)
            );
            Some((clause, c::of_sign(sign.sign)))
        }
        _ => {
            let clause =
                format!("{name} has not been brought in, and the chord is named in it before a sign of it");
            Some((clause, c::of_fate(Fate::PivotUnborne)))
        }
    }
}

/// That the reading's key is the other mode of a key possible from the start, as a clause with its condition.
fn other_mode_clause(key: Key, possible: Key) -> (String, Condition) {
    let clause = format!(
        "{} is the other mode of {}, one of the possible keys from the start",
        words::key(key),
        words::key(possible)
    );
    (clause, c::PARALLEL_MODE)
}

/// How the reading's key stands at the moment, as a clause with its condition: as it stood where its chord began, at slice
/// `start`, or, where it was only possible then and is so no longer, as the key it has since been confirmed as.
fn key_clause_at_moment(record: &Record, music: Music, start: usize) -> Option<(String, Condition)> {
    let key = record.target.reading.key;
    let at_start = key_clause(record, music, start)?;
    let was_possible = at_start.1.says == c::OPENING_READING.says;
    match was_possible && !record.possible_keys.contains(&key) {
        true => Some(held_key_clause(record, music, record.target.at)),
        false => Some(at_start),
    }
}

/// How the reading's key came to be the key held, by the last event before slice `start`, as a clause with its
/// condition.
fn held_key_clause(record: &Record, music: Music, start: usize) -> (String, Condition) {
    let key = record.target.reading.key;
    let name = words::key(key);
    let is_key = |other: Key| other.tonic == key.tonic;
    let settled = record.settled.iter().filter(|s| s.0 <= start && is_key(s.1)).map(|s| s.0).max();
    let confirmed = record.confirmed.iter().filter(|s| s.0 <= start && is_key(s.1)).map(|s| s.0).max();
    let taken_over = record.given_up.iter().filter(|g| g.at <= start && is_key(g.to)).max_by_key(|g| g.at);
    let last = settled.max(confirmed);
    if let Some(taken_over) = taken_over.filter(|g| last.is_none_or(|last| last < g.at)) {
        let (at, before) = (music.where_sounding(taken_over.at), words::key(taken_over.key));
        let heard = match taken_over.why {
            Left::Cadence => "after a cadence in it, the notes stated a chord that it has",
            Left::OpeningTonic => "the notes stated a dominant of it, a chord that it has",
        };
        let clause = format!(
            "{name} is the current key: at {at}, {heard} and {before} lacks, and \
             {before} was given up"
        );
        return (clause, c::of_given_up(taken_over.why));
    }
    match (settled, confirmed) {
        (_, Some(at)) if settled.is_none_or(|s| s < at) => {
            let clause =
                format!("{name} is the current key: at {}, {}", music.where_sounding(at), c::CONFIRMED.says);
            (clause, c::CONFIRMED)
        }
        (Some(at), _) => {
            let way = record.settle_ways.iter().filter(|w| is_key(w.1) && w.0 <= at).max_by_key(|w| w.0);
            let condition = c::of_settle(way.map(|w| w.2));
            let at = way.map_or(at, |w| w.0);
            let says = settle_says(&condition, &name);
            let says = says.strip_prefix("a ").map_or(says.clone(), |rest| format!("the {rest}"));
            let clause = format!("{name} is the key: {says} at {} confirmed it", music.place(at));
            (clause, words::stated(condition))
        }
        _ => (format!("{name} is the current key"), c::KEY_HELD),
    }
}

/// The step where the opening reading sharpened to the reading's key after its chord entered at slice `start`.
fn sharpened(record: &Record, music: Music, start: usize) -> Option<String> {
    let (clause, condition) = sharpened_clause(record, music, start)?;
    Some(line(&format!("A{}", &clause[1..]), &condition))
}

/// The keys still possible narrowing to the reading's key after its chord entered at slice `start`, as a clause with
/// its condition.
fn sharpened_clause(record: &Record, music: Music, start: usize) -> Option<(String, Condition)> {
    let key = record.target.reading.key;
    let &(at, _) = record
        .settled
        .iter()
        .find(|s| s.1.tonic == key.tonic && s.0 > start && s.0 <= record.target.until)?;
    let way = record.settle_ways.iter().filter(|w| w.1.tonic == key.tonic && w.0 <= at).max_by_key(|w| w.0);
    let condition = c::of_settle(way.map(|w| w.2));
    let name = words::key(key);
    let clause = format!(
        "at {}, {} confirmed {name} as the key",
        music.where_sounding(at),
        settle_says(&condition, &name)
    );
    Some((clause, words::stated(condition)))
}

/// The steps of the offering at the report point: offered and by which step, or where the path ended.
fn offering(traced: &Traced, record: &Record, music: Music, is_offered: bool) -> Vec<String> {
    let target = record.target;
    let until = music.place(target.until);
    if let Some((_, why, _)) = traced.offered.iter().find(|(label, _, _)| *label == target.reading) {
        let at = music.place(target.at);
        let every = record.onward.iter().rfind(|o| o.slice > target.at).is_some_and(|o| o.states == o.held);
        let who = if every { "every interpretation" } else { "an interpretation" };
        let clause = match why {
            LetIn::Held(offered) => {
                held_clause(offered, (&target.reading, target.at), (&at, &until, who), music)
            }
            LetIn::Answer { .. } => "it is the other answer to a question the music leaves open".to_string(),
        };
        let condition = match why {
            LetIn::Held(_) => words::stated(c::of_let_in(why)),
            LetIn::Answer { .. } => c::of_let_in(why),
        };
        return vec![line(&format!("Offered because {clause}"), &condition)];
    }
    debug_assert!(!is_offered);
    Vec::new()
}

/// Why the offering at the report point `until` gives the reading `label` of slice `now`, which `who` hears so, as a clause:
/// "an interpretation still followed at m. 21, beat 1 includes this reading of m. 19, beat 1 among the readings it keeps, and
/// the chord's bass and identifying notes, B♭ and D, sound at m. 19, beat 1".
fn held_clause(
    offered: &Offered,
    (label, now): (&Label, usize),
    (at, until, who): (&str, &str, &str),
    music: Music,
) -> String {
    let notes = listed(&identifying_notes(label));
    let because = match offered {
        Offered::LeftOpen => format!(
            "although its chord's bass and identifying notes, {notes}, have not all sounded, it holds every note sounding \
             at {at}, while every chord that the notes bear out there leaves out one that does not go on by step to a note \
             of that chord"
        ),
        Offered::BorneOut { bass: BassHeard::TonicPedal, .. } => format!(
            "the notes above the bass at {at} state its chord, {notes}, while the bass stays on the tonic, {}, as a pedal point",
            words::pitch(label.key.tonic)
        ),
        Offered::BorneOut { bass: BassHeard::LedChord, .. } => format!(
            "its chord still lasts over {}, the lowest bass it has had, struck on as strong a beat as any since, though that \
             note no longer sounds lowest at {at}",
            words::pitch(label.bass())
        ),
        Offered::BorneOut { over, .. } => format!(
            "the chord's bass and identifying notes, {notes}, sound {}",
            where_borne((label, now), *over, music)
        ),
        Offered::NoneBorneOut => format!(
            "although its chord's bass and identifying notes, {notes}, have not all sounded, the notes bear out no \
             reading of {at}, so they leave none out, and every reading whose key is in force is offered"
        ),
        Offered::GoesOnAs(let_go) => format!(
            "{}, so the seventh chord held there goes on as this triad, {notes}",
            let_go_of(let_go, music)
        ),
        Offered::InKeyHeld(stray) => {
            return format!(
                "an interpretation still followed at {until} hears {} at {at}; the {}, struck at {}, keeps that \
                 interpretation's own chord from being offered, and this names the chord that the notes state there in its key",
                words::key(label.key),
                words::pitch(stray.note.tpc),
                music.place(stray.onset)
            );
        }
    };
    format!(
        "{who} still followed at {until} includes this reading of {at} among the readings it keeps, and {because}"
    )
}

/// Where the notes that identify a reading's chord sound: at slice `now` where they all sound there, or else over the span of
/// the chord over which the offering judged that they bear it out.
pub fn where_borne((label, now): (&Label, usize), (start, end): (usize, usize), music: Music) -> String {
    let chord = label.chord();
    let sounding: Vec<i32> = music.slices[now].notes.iter().map(|n| n.tpc).collect();
    let bass = music.slices[now].notes.iter().min_by_key(|n| n.midi).map(|n| n.tpc);
    let root = chord.root;
    let needed = chord.members().enumerate().filter(|&(i, m)| !(i == 2 && m - root == 1)).map(|(_, m)| m);
    let all_here = bass == Some(label.bass()) && needed.into_iter().all(|m| sounding.contains(&m));
    if all_here {
        return format!("at {}", music.place(now));
    }
    match start < end {
        true => format!("while the chord lasts, from {} to {}", music.place(start), music.place(end)),
        false => format!("on the beat of {}", music.place(now)),
    }
}

/// The notes the offering needs to have sounded for a reading: its bass, then the members that identify its chord,
/// its root, third and any seventh, and its fifth unless that is a perfect fifth (as `offers::evidence::notes` tests).
pub fn identifying_notes(label: &Label) -> Vec<String> {
    let chord = label.chord();
    let mut notes = vec![words::pitch(label.bass())];
    let root = chord.root;
    for (i, member) in chord.members().enumerate() {
        let perfect_fifth = i == 2 && (member - root) == 1;
        let name = words::pitch(member);
        if !perfect_fifth && !notes.contains(&name) {
            notes.push(name);
        }
    }
    notes
}

/// The readings offered for the moment: the history of each key once, then under it each reading offered in that key,
/// with its chord's notes, where the chord began and why the reading is still offered at the report point.
fn offered_lines(traced: &Traced, music: Music) -> Vec<String> {
    let target = traced.record.target;
    let mut lines = vec![format!(
        "Readings offered for {}, as heard by {}:",
        music.place(target.at),
        music.place(traced.given)
    )];
    if traced.offered.is_empty() {
        lines.push("- none.".to_string());
    }
    let pasts: Vec<Option<String>> =
        traced.offered.iter().map(|(_, _, record)| record.as_ref().and_then(|r| past_of(r, music))).collect();
    let combined = match pasts.iter().any(Option::is_some) {
        true => format!(
            " Where interpretations come to hear the music the same way, the engine combines them, and the combined \
             interpretation keeps each one's reading of {}.",
            music.place(target.at)
        ),
        false => String::new(),
    };
    lines.push(format!(
        "The engine follows several interpretations of the music at once. The readings offered are those of the \
         interpretations still followed at {}; other interpretations, mentioned below, hear the music differently, \
         and their readings are not offered.{combined}",
        music.place(target.until)
    ));
    let mut groups: Vec<(Option<String>, Vec<String>)> = Vec::new();
    // Where each chord began, in the readings offered and in those continuing at the moment.
    let mut starts: Vec<(usize, Label)> = Vec::new();
    for (label, _, record) in &traced.offered {
        for &start in record.iter().flat_map(|r| r.entry_starts.first()) {
            starts.push((start, *label));
        }
    }
    let at_moment = traced.record.openings.iter().filter(|o| o.slice == target.at);
    // The chord heard at the moment that began earlier, continuing there.
    for (t, _) in
        at_moment.flat_map(|o| o.tried.iter()).filter(|(t, _)| t.outcome() == Some(Outcome::Restated))
    {
        if let (Some(label), Some(start)) = (t.previous, t.previous_start) {
            starts.push((start, label));
        }
    }
    for (label, why, record) in &traced.offered {
        let start = record.as_ref().and_then(|r| r.entry_starts.first().copied().map(|start| (r, start)));
        let key = start.and_then(|(record, start)| key_clause_at_moment(record, music, start)).map(
            |(clause, condition)| match clause
                .ends_with("from the start, those whose scale holds every note so far, or whose tonic opened the music")
            {
                true => format!(
                    "- Keys possible from the start, those whose scale holds every note up to {}, or whose tonic opened the music {}: {}.{}",
                    music.place(target.at),
                    cited(&words::stated(condition)),
                    possible_keys(traced, music).0,
                    code(&condition)
                ),
                false => format!("- {} {}:{}", clause, cited(&condition), code(&condition)),
            },
        );
        let line = offered_reading((label, why), record.as_ref(), music, &starts);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, readings)) => readings.push(line),
            None => groups.push((key, vec![line])),
        }
    }
    // A reading whose chord sounds just as an earlier one's does says so, rather than giving the span again.
    let mut spans: Vec<(String, String)> = Vec::new();
    for (_, readings) in groups.iter_mut() {
        for line in readings.iter_mut() {
            let (Some(open), Some(close)) = (line.find('\u{1}'), line.find('\u{2}')) else { continue };
            let span = line[open + 1..close].to_string();
            let name = line.trim_start().split(" (").next().unwrap_or("").to_string();
            let told = match spans.iter().find(|(seen, _)| *seen == span) {
                Some((_, first)) => format!("its chord sounds as for {first}"),
                None => {
                    spans.push((span.clone(), name));
                    span
                }
            };
            *line = format!("{}{told}{}", &line[..open], &line[close + 1..]);
        }
    }
    for (key, readings) in groups {
        // The possible keys that give no reading offered are told each on its own line, after the keys.
        let opening = key.as_ref().is_some_and(|key| key.starts_with("- Keys possible from the start"));
        lines.push(key.unwrap_or_else(|| "- Readings whose key the trace has no record of:".to_string()));
        if opening {
            lines.extend(possible_keys(traced, music).1.into_iter().map(|line| format!("  {line}")));
        }
        lines.extend(readings);
    }
    lines
}

/// Where a reading's chord sounds up to the moment `at`, from slice `start`: "its chord sounds from m. 1, beat 1 to m. 4,
/// beat 1". The notes are named only where some lie outside the chord, or its root or bass is missing: "from m. 18,
/// the second half of beat 1 (F and A, with G outside the chord) to m. 19, beat 1 (B♭ and D there outside the chord)".
fn chord_span(
    (chord, bass): (harmo::theory::chord::Chord, i32),
    (start, at): (usize, usize),
    music: Music,
    also: &[String],
) -> String {
    let split = |slice: usize| {
        let (mut ours, mut others): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
        for note in &music.slices[slice].notes {
            let name = words::pitch(note.tpc);
            let list = if chord.member_index(note.tpc).is_some() { &mut ours } else { &mut others };
            if !list.contains(&name) {
                list.push(name);
            }
        }
        (ours, others)
    };
    let (ours, others) = split(start);
    let whole = |tpc: i32| ours.contains(&words::pitch(tpc));
    let verb = |notes: &[String]| if notes.len() == 1 { "sounds" } else { "sound" };
    let these = match ours.len() + others.len() {
        1 => format!("this {}", ours.first().or(others.first()).cloned().unwrap_or_default()),
        _ => "these notes".to_string(),
    };
    let heard_otherwise = match also {
        [] => None,
        also => {
            Some(format!("Other interpretations hear {these} as the start of {}", words::listed_or(also)))
        }
    };
    let begins = match (ours.as_slice(), others.as_slice()) {
        (_, []) if whole(chord.root) && whole(bass) && heard_otherwise.is_none() => String::new(),
        ([], []) => ", where nothing sounds".to_string(),
        (ours, []) if ours.len() == 1 => format!(", where only {} sounds", ours[0]),
        (ours, []) => format!(", where {} sound", listed(ours)),
        ([], others) => format!(", where only {}, outside the chord, {}", listed(others), verb(others)),
        (ours, others) => {
            let is = if others.len() == 1 { "is" } else { "are" };
            format!(", where {} {} ({} {is} outside the chord)", listed(ours), verb(ours), listed(others))
        }
    };
    // A root that never sounds up to the moment is said so; one that sounds later is not told.
    let sounds = |tpc: i32| (start..=at).any(|slice| music.slices[slice].notes.iter().any(|n| n.tpc == tpc));
    let mut later: Vec<String> = heard_otherwise.into_iter().collect();
    if !sounds(chord.root) {
        later.push(format!("Its root, {}, does not sound", words::pitch(chord.root)));
    }
    let later = match later.is_empty() {
        true => String::new(),
        false => format!(". {}", later.join(". ")),
    };
    if start == at {
        return format!("its chord begins at {}{begins}{later}", music.place(start));
    }
    let (_, outside) = split(at);
    let lowest = music.slices[at].notes.iter().min_by_key(|n| n.midi).map(|n| words::pitch(n.tpc));
    let ends = match outside.as_slice() {
        [] => String::new(),
        [note] if Some(note) == lowest.as_ref() => {
            format!(", where {note}, in the bass, is a note outside the chord")
        }
        [note] => format!(", where {note} is a note outside the chord"),
        notes => format!(", where {} are notes outside the chord", listed(notes)),
    };
    let comma = if begins.is_empty() { "" } else { "," };
    format!("its chord sounds from {}{begins}{comma} to {}{ends}{later}", music.place(start), music.place(at))
}

/// One reading offered, under its key: its chord's notes over its bass, where the chord began, how the keys narrowed to
/// its key or it came to be named in it after the moment, and why it is still offered at the report point. The
/// conditions a reader does not need go with the code, shown only under `--code`.
fn offered_reading(
    (label, why): (&Label, &LetIn),
    record: Option<&Record>,
    music: Music,
    starts: &[(usize, Label)],
) -> String {
    let mut bass_heard = true;
    let chord = label.chord();
    let notes: Vec<String> = chord.members().map(words::pitch).collect();
    let mut clauses: Vec<String> = Vec::new();
    let mut quiet: Vec<Condition> = Vec::new();
    let mut codes = String::new();
    let cite = |clause: String, condition: Condition, codes: &mut String| {
        *codes += &code(&condition);
        format!("{clause} {}", cited(&condition))
    };
    let until = record.map(|r| music.place(r.target.until));
    let mut held = None;
    if let Some(record) = record {
        let target = record.target;
        if let Some(&start) = record.entry_starts.first() {
            let also: Vec<String> = distinct(
                (starts.iter()).filter(|(s, l)| *s == start && l.chord() != chord).map(|(_, l)| reading(l)),
            );
            // Marked, so that a span told word for word for an earlier reading is told once (`offered_lines`).
            clauses.push(format!(
                "\u{1}{}\u{2}",
                chord_span((chord, label.bass()), (start, target.at), music, &also)
            ));
            bass_heard = (music.slices[start..=target.at.max(start)].iter())
                .any(|slice| slice.notes.iter().any(|n| n.tpc == label.bass()));
            // Where the key was confirmed by the moment, the heading it is listed under says so.
            let confirmed = sharpened_clause(record, music, start)
                .filter(|_| record.possible_keys.contains(&target.reading.key));
            if let Some((clause, condition)) = confirmed {
                clauses.push(cite(clause, condition, &mut codes));
            }
        }
        let first_held = record.onward.iter().find(|o| o.states > 0).map(|o| o.slice);
        if let Some(slice) = first_held.filter(|&slice| slice > target.at) {
            let clause = format!(
                "came to be named in {} at {}, as that key was brought in",
                words::key(target.reading.key),
                music.where_sounding(slice)
            );
            clauses.push(cite(clause, c::NAMED_ANEW, &mut codes));
        }
        let after: Vec<_> = record.onward.iter().filter(|o| o.slice > target.at).copied().collect();
        held = after.last().map(|last| match after.iter().find(|o| o.own == 0 && o.states > 0) {
            Some(past) => {
                quiet.push(c::of_fate(Fate::Merged));
                format!("offered: {}", kept_as_past(music, record, combined_at(record, past.slice)))
            }
            None => {
                let who =
                    if last.states == last.held { "every interpretation" } else { "some interpretations" };
                format!(
                    "at {}, {who} still followed include{} this reading of {} among the readings {} keep{}",
                    music.place(last.slice),
                    if who == "every interpretation" { "s" } else { "" },
                    music.place(target.at),
                    if who == "every interpretation" { "it" } else { "they" },
                    if who == "every interpretation" { "s" } else { "" }
                )
            }
        });
    }
    let at = until.map_or(String::new(), |until| format!(" at {until}"));

    match why {
        LetIn::Held(Offered::InKeyHeld(_)) => {
            quiet.push(c::of_let_in(why));
            clauses.push(format!(
                "offered{at}, where an interpretation still followed hears {}, as the name in that key of the chord that \
                 the notes state",
                words::key(label.key)
            ));
        }
        LetIn::Held(_) => {
            quiet.push(c::of_let_in(why));
            clauses.push(held.unwrap_or_else(|| format!("still offered{at}")));
        }
        LetIn::Answer { .. } => {
            let condition = c::of_let_in(why);
            let held = held.map_or(String::new(), |held| format!("{held}; "));
            let clause = format!("{held}offered{at} as the other answer to a question the music leaves open");
            clauses.push(cite(clause, condition, &mut codes));
        }
    }
    let hidden: String = quiet.iter().map(code).collect();
    let bass = words::pitch(label.bass());
    let bass = match bass_heard {
        true => format!(" over {bass}"),
        false => format!(", figured with {bass} in the bass, though {bass} does not sound"),
    };
    // A clause of more than one sentence ends its own, and those after it begin new ones.
    let mut said = String::new();
    let mut sentences = false;
    for clause in &clauses {
        match (said.is_empty(), sentences) {
            (true, _) => said.push_str(clause),
            (false, true) => said.push_str(&format!(". {}", capitalized(clause))),
            (false, false) => said.push_str(&format!("; {clause}")),
        }
        sentences |= clause.split(". ").skip(1).any(|rest| rest.starts_with(char::is_uppercase));
    }
    format!("  {} ({}{bass}): {said}.{codes}{hidden}", reading(label), notes.join("–"))
}

/// Where the reading's interpretations were last combined with others, up to slice `past`, from which it lives on only
/// as kept in others; `past` itself where the record holds no combining.
fn combined_at(record: &Record, past: usize) -> usize {
    let reading = record.target.reading;
    (record.fates.iter())
        .filter(|f| {
            f.fate == Fate::Merged && f.reading == reading && f.slice >= record.target.at && f.slice <= past
        })
        .map(|f| f.slice)
        .max()
        .unwrap_or(past)
}

/// The sentence that says a reading offered survives only as kept when interpretations were combined, if it does.
fn past_of(record: &Record, music: Music) -> Option<String> {
    let target = record.target;
    let past = record.onward.iter().find(|o| o.slice > target.at && o.own == 0 && o.states > 0)?;
    Some(kept_as_past(music, record, combined_at(record, past.slice)))
}

/// The sentence with its first letter in capitals.
fn capitalized(sentence: &str) -> String {
    let mut chars = sentence.chars();
    chars.next().map_or(String::new(), |first| first.to_uppercase().chain(chars).collect())
}

/// The step that says why the offering left out a reading held at the moment.
fn left_out(record: &Record, music: Music) -> (String, Condition) {
    let target = record.target;
    let until = music.place(target.until);
    let Some(why) = record.not_offered() else { return not_given(record, &until) };
    let sentence = match why {
        NotOffered::TooCostly(reason) => reason.trim_end_matches('.').to_string(),
        NotOffered::LeftBehind(why) => words::left_behind(why),
        NotOffered::LacksMember(_) => "its root or seventh has not sounded".to_string(),
        NotOffered::Pool(LeftOut::KeyNotInPlay) => format!(
            "{} is not in force at {until} in any interpretation that continues there",
            words::key(target.reading.key)
        ),
        NotOffered::Pool(LeftOut::NotBorneOut { lacking, over }) => {
            not_borne_out(&target.reading, *lacking, *over, music)
        }
        NotOffered::Pool(LeftOut::LetGo(let_go)) => {
            format!("{} and does not come back before the chord ends", let_go_of(let_go, music))
        }
        NotOffered::Pool(LeftOut::KeptOut(stray)) => kept_from_moment(stray, music),
    };
    (sentence, c::of_not_offered(why))
}

/// Says that no interpretation gives the moment the reading, and how those that give its chord in its key name it.
fn not_given(record: &Record, until: &str) -> (String, Condition) {
    let others = distinct(record.offer_entries.iter().map(|entry| reading_over_bass(&entry.label)));
    if others.is_empty() {
        let sentence = format!("no interpretation at the moment that continues to {until} hears it so");
        return (sentence, c::OFFERED_FROM_STATES);
    }
    let sentence =
        format!("the interpretations that continue to {until} name this chord only as {}", listed(&others));
    (sentence, c::BASS_HEARD)
}

/// Says which notes a reading would need that do not sound over the span of its chord.
pub fn not_borne_out(label: &Label, lacking: Lacking, (start, end): (usize, usize), music: Music) -> String {
    let over = match start == end {
        true => format!("at {}", music.place(start)),
        false => format!("from {} to {}", music.place(start), music.place(end)),
    };
    match words_of_missing(label, (start, end), music).1.as_slice() {
        [] if lacking == Lacking::Bass => format!(
            "{}, the bass it names, is not heard as the bass at the moment",
            words::pitch(label.bass())
        ),
        [] if lacking == Lacking::Gathering => format!(
            "the notes that identify its chord, {}, sound only one after another, {over}: a line moves on by step from one \
             before the last comes, and the notes of the moment state another chord",
            listed(&identifying_notes(label))
        ),
        [] => format!(
            "the notes that identify its chord, {}, do not all sound together with its bass, neither in its beat nor over \
             the chord, {over}",
            listed(&identifying_notes(label))
        ),
        notes => format!(
            "{} of its chord {} not sound over the chord, {over}, and its beat does not hold its bass and \
             identifying notes either",
            listed(notes),
            if notes.len() == 1 { "does" } else { "do" }
        ),
    }
}

/// The notes that a reading needs and that do not sound over the slices of its chord, and their names.
pub fn words_of_missing(
    label: &Label,
    (start, end): (usize, usize),
    music: Music,
) -> (Vec<Tpc>, Vec<String>) {
    let sounding: Vec<String> =
        (start..=end).flat_map(|i| music.slices[i].notes.iter().map(|n| n.tpc)).map(words::pitch).collect();
    let missing: Vec<String> =
        identifying_notes(label).into_iter().filter(|note| !sounding.contains(note)).collect();
    let needed = std::iter::once(label.bass()).chain(label.chord().members());
    let mut silent: Vec<Tpc> = needed.filter(|&tpc| missing.contains(&words::pitch(tpc))).collect();
    silent.dedup();
    (silent, missing)
}

/// Says how a note sounding at the moment keeps a chord from being offered there.
pub fn kept_from_moment(stray: &Stray, music: Music) -> String {
    let note = words::pitch(stray.note.tpc);
    let struck = format!(
        "the {note}, struck at {} and still sounding, is outside its chord",
        music.place(stray.onset)
    );
    match stray.why {
        Why::PedalLeft => format!(
            "{struck}; it was held from a chord it belonged to, as a pedal point is, but its line leaves it before \
                     any chord agrees with it again"
        ),
        Why::ChordNotSuggested => format!(
            "{struck}; it falls on a beat and stays, where fewer than two notes of the chord sound, and it does not \
                     resolve by step within the chord"
        ),
        Why::BesideImpliedVoice => format!(
            "its chord goes on here only because a leaping line implies a voice that moves by step through it, \
                     while the {note}, outside the chord, sounds with notes that speak for another chord"
        ),
        Why::HarmonyOfTheirOwn => format!(
            "three or more notes sounding, among them {note}, are outside its chord and do not go on by step to a note \
                     of it, and the notes state another chord"
        ),
        Why::FigureNote => format!(
            "its bass, the {note} struck at {}, is only a note of a broken chord, struck alone and off the beat, and the \
                     same chord is offered over the lowest bass it has had",
            music.place(stray.onset)
        ),
    }
}

/// Says how the root or seventh of a chord moved on: "its E moved by step to F♯ at m. 25, beat 1".
pub fn let_go_of(let_go: &LetGo, music: Music) -> String {
    let steps = let_go.steps().map(|step| {
        let ((_, from), (at, to)) = (step.from, step.to);
        format!(
            "its {} moved by step to {} at {}",
            words::pitch(from.tpc),
            words::pitch(to.tpc),
            music.place(at)
        )
    });
    steps.collect::<Vec<_>>().join(" and ")
}

/// Says why readings named in a step are not offered, from the records of their chord, readings that end alike told
/// together: "IV in F major and IV6 in F major are not offered: the last interpretations hearing them so were ruled
/// out at m. 19, beat 1 (the nonchord-tone rule; …)". A reading given with the slice where its chord began is one
/// still sounding at the moment: it is not offered where no interpretation stored after the moment holds that chord
/// from there, and those holding it were ruled out at the moment. Without a slice, it is not offered where it is not
/// among the readings offered, and the last interpretations hearing it so were ruled out where they last were.
fn not_offered(record: &Record, items: &[(Label, usize)], music: Music) -> Option<String> {
    let target = record.target;
    let mut ends: Vec<(String, Vec<Label>)> = Vec::new();
    let mut codes = String::new();
    let mut unknown: Vec<Label> = Vec::new();
    for &(label, start) in items {
        let Some(its) = std::iter::once(record).chain(music.elsewhere).find(|r| r.target.holds_chord(&label))
        else {
            continue;
        };
        let drops = |f: &&FateCount| f.reading == label && is_drop(f.fate);
        // Where some were combined with others at the moment instead, the reading may live on in them.
        if its.entry_starts.contains(&start)
            || its.fates_at(target.at).any(|f| f.reading == label && f.fate == Fate::Merged)
        {
            continue;
        }
        let last = its.fates_at(target.at).any(|f| drops(&f)).then_some(target.at);
        let Some(last) = last else {
            if !unknown.contains(&label) {
                unknown.push(label);
            }
            continue;
        };
        let mut counts: Vec<(Fate, usize)> = Vec::new();
        for f in its.fates_at(last).filter(drops) {
            match counts.iter_mut().find(|(fate, _)| *fate == f.fate) {
                Some(entry) => entry.1 += f.count,
                None => counts.push((f.fate, f.count)),
            }
        }
        let Some(&(fate, _)) = counts.iter().max_by_key(|(_, n)| *n) else { continue };
        let condition = c::of_fate(fate);
        let place = music.place(last);
        // A note that ruled the chord out is named, with what the rule asks of it.
        let culprit = (its.fates_at(last).filter(drops))
            .filter(|f| f.fate == fate)
            .filter_map(|f| f.culprit.map(|culprit| (culprit, f.count)))
            .max_by_key(|(_, n)| *n);
        let ruled = match culprit {
            Some((culprit, _)) => format!(
                "these interpretations were ruled out at {place}, where their {} would still be sounding, because {} {}",
                words::chord(label.chord()).trim_start_matches("the "),
                music.culprit(&culprit),
                cited(&condition)
            ),
            None => format!("these interpretations were ruled out at {place} {}", cited(&condition)),
        };
        match ends.iter_mut().find(|(said, _)| *said == ruled) {
            Some((_, labels)) if !labels.contains(&label) => labels.push(label),
            Some(_) => {}
            None => ends.push((ruled, vec![label])),
        }
        if !codes.contains(&code(&condition)) {
            codes += &code(&condition);
        }
    }
    if ends.is_empty() && unknown.is_empty() {
        return None;
    }
    let names = |labels: &[Label]| words::listed_or(&labels.iter().map(reading).collect::<Vec<_>>());
    let mut told: Vec<String> = Vec::new();
    for (ruled, labels) in &ends {
        told.push(format!("Those hearing it as {} are no longer followed: {ruled}", names(labels)));
    }
    if !unknown.is_empty() {
        told.push(format!(
            "Those hearing it as {} are no longer followed, for a reason the trace does not record",
            names(&unknown)
        ));
    }
    Some(format!("{}.{codes}", capitalized(&told.join("; "))))
}

/// The keys possible from the start at the moment, and a line for each that gives no reading offered, saying why, where
/// the trace followed a reading in it: "D minor: no reading offered; …".
fn possible_keys(traced: &Traced, music: Music) -> (String, Vec<String>) {
    let records: Vec<&Record> = std::iter::once(&traced.record)
        .chain(traced.offered.iter().filter_map(|(_, _, record)| record.as_ref()))
        .chain(&traced.elsewhere)
        .collect();
    let why_none = |key: Key| {
        let is_offered = traced.offered.iter().any(|(label, _, _)| label.key == key);
        let record = records.iter().find(|record| record.target.reading.key == key);
        record.filter(|_| !is_offered).and_then(|record| unkept(record, music))
    };
    let keys: Vec<(Key, Option<String>)> =
        traced.record.possible_keys.iter().map(|&key| (key, why_none(key))).collect();
    let named: Vec<String> = keys.iter().map(|(key, _)| words::key(*key)).collect();
    let none =
        keys.iter().filter_map(|(key, why)| why.as_ref().map(|why| format!("{}: {why}.", words::key(*key))));
    (listed(&named), none.collect())
}

/// Says that a reading is not offered where no interpretation still followed at the report point keeps it, with where
/// the last that did were ruled out, or `None` where some still do: "no reading offered; the last interpretations
/// hearing VI in D minor were ruled out at m. 6, beat 1".
fn unkept(record: &Record, music: Music) -> Option<String> {
    let target = record.target;
    let after: Vec<_> = record.onward.iter().filter(|o| o.slice >= target.at).collect();
    if after.last().is_some_and(|o| o.states > 0) {
        return None;
    }
    let lost =
        (1..after.len()).find(|&i| after[i - 1].states > 0 && after[i].states == 0).map(|i| after[i].slice);
    let named = reading(&target.reading);
    Some(match lost {
        Some(lost) => format!(
            "no reading offered. At {}, the interpretations still hearing {named} were ruled out{}",
            music.place(lost),
            reasons(record, lost)
        ),
        None => format!(
            "no reading offered; no interpretation still followed at {} hears {named}",
            music.place(target.until)
        ),
    })
}

/// What ruled interpretations out at a slice, each said as what failed there, by how many it ruled out: ", because E♭
/// sounded outside D minor's scale (…)", ", most of them because …", or ", for several reasons: …; …".
fn reasons(record: &Record, slice: usize) -> String {
    // By fate, each said with the chord heard by the most interpretations it ruled out.
    let mut by_fate: Vec<(Fate, &FateCount, usize)> = Vec::new();
    for f in record.fates_at(slice).filter(|f| is_drop(f.fate)) {
        match by_fate.iter_mut().find(|(fate, _, _)| *fate == f.fate) {
            Some(entry) => {
                entry.2 += f.count;
                if f.count > entry.1.count {
                    entry.1 = f;
                }
            }
            None => by_fate.push((f.fate, f, f.count)),
        }
    }
    let counts: Vec<(String, Condition, usize)> =
        by_fate.iter().map(|(fate, f, n)| (failed(record, f, slice), c::of_fate(*fate), *n)).collect();
    let mut counts = counts;
    counts.sort_by_key(|(_, _, n)| std::cmp::Reverse(*n));
    let total: usize = counts.iter().map(|(_, _, n)| n).sum();
    let named = |(said, c): (&String, &Condition)| format!("{said} {}", cited(&words::stated(*c)));
    match counts.as_slice() {
        [] => ", by a test the trace does not record".to_string(),
        [(said, c, _)] => format!(", because {}", named((said, c))),
        [(said, c, n), ..] if 2 * n > total => format!(", most of them because {}", named((said, c))),
        [(a, ca, _), (b, cb, _)] => format!(", for two reasons: {}; {}", named((a, ca)), named((b, cb))),
        [(a, ca, _), (b, cb, _), ..] => {
            format!(", for several reasons, chiefly these: {}; {}", named((a, ca)), named((b, cb)))
        }
    }
}

/// Says what failed where a condition ruled interpretations out at a slice, rather than what its rule allows: "E♭
/// sounded outside D minor's scale", "the root of the seventh chord they heard had not sounded".
fn failed(record: &Record, f: &FateCount, slice: usize) -> String {
    let heard = reading(&f.now);
    match f.fate {
        Fate::OpeningScale => {
            let left: Vec<&(usize, Key, Vec<i32>)> =
                record.opening_out.iter().filter(|o| o.0 == slice).collect();
            let notes: Vec<String> = distinct(
                left.iter().flat_map(|(_, key, notes)| notes.iter().map(|&n| words::pitch_against(n, *key))),
            );
            let keys: Vec<String> = distinct(left.iter().map(|(_, key, _)| words::key(*key)));
            match (notes.as_slice(), keys.as_slice()) {
                ([], _) => "a note sounded outside the scale of the key they followed".to_string(),
                (notes, [key]) => format!("{} sounded outside {key}'s scale", listed(notes)),
                (notes, keys) => format!(
                    "{} sounded outside the scale of the key they followed, {}",
                    listed(notes),
                    words::listed_or(keys)
                ),
            }
        }
        Fate::Ruled(Ruled::Unstated(Missing::Root)) => {
            format!("the root of the seventh chord they heard there, such as {heard}, had not sounded")
        }
        Fate::Ruled(Ruled::Unstated(Missing::Seventh)) => {
            format!("the seventh of the seventh chord they heard there, such as {heard}, had not sounded")
        }
        Fate::Ruled(Ruled::Unstated(Missing::Fifth)) => {
            format!(
                "the raised fifth of the augmented triad they heard there, such as {heard}, had not sounded"
            )
        }
        Fate::Ruled(Ruled::Unstated(Missing::Altered)) => {
            format!("a member of the chord they heard there, such as {heard}, sounded only altered")
        }
        Fate::NoEntry(NoEntry::LacksLine) => {
            "the new chord they heard there does not hold every note of the line".to_string()
        }
        Fate::NoEntry(_) => {
            "no note pointed away from the chord before, so the new chord they heard there did not enter"
                .to_string()
        }
        Fate::KeyOutOfPlay => "the chord they heard there was named in a key not in force".to_string(),
        fate => c::of_fate(fate).says.to_string(),
    }
}

/// A reading, with the notes of its chord that sound over its span, from slice `start` up to `end`, where some do not:
/// "German sixth in D minor (B♭–D–F, its G♯ not sounding)".
fn reading_sounding(label: &Label, span: Option<(usize, usize)>, music: Music) -> String {
    let named = reading(label);
    let Some((start, end)) = span else { return named };
    let heard: Vec<i32> =
        music.slices[start..end.max(start + 1)].iter().flat_map(|s| s.notes.iter().map(|n| n.tpc)).collect();
    let (sounding, silent): (Vec<i32>, Vec<i32>) = label.chord().members().partition(|m| heard.contains(m));
    match (sounding.is_empty(), silent.is_empty()) {
        (_, true) | (true, _) => named,
        _ => {
            let sounding: Vec<String> = sounding.into_iter().map(words::pitch).collect();
            let silent: Vec<String> = silent.into_iter().map(words::pitch).collect();
            format!("{named} ({}, its {} not sounding)", sounding.join("–"), listed(&silent))
        }
    }
}
