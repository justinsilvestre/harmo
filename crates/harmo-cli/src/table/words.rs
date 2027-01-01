//! The words of the table: for each step that a reading passed or that stopped it, a few words for its cell, a sentence with
//! its source, and the notes it names. The reasons have the words that the trace gives them (`reasons`).

use crate::explain::trace::words::{self, Music, listed, listed_or};
use crate::reasons::Told;
use crate::reasons::chord::{dropped, gives_way, kept_out, suggested, unsuggested};
use crate::reasons::key::let_in;
use crate::reasons::offering::{borne_out, not_offered, offered};
use harmo::conditions as c;
use harmo::considered::{Passed, Stop, Stopped};
use harmo::engine::parents::opens::{KeptOut, Opens};
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::listener::keys::NamedIn;
use harmo::offers::offered::kept_key::WhyKept;
use harmo::offers::offered::reasons::LetIn;
use harmo::offers::order::look_back::ArrivalAhead;
use harmo::pitch::tpc_from_name;
use harmo::rules::grounds::HeardNote;
use harmo::theory::label::Label;
use harmo_bench::offered::lists::parse_key;

/// Tells why a reading of slice `at` passed a step, where the readings were offered at slice `until`.
pub fn passed(
    passed: &Passed,
    reading: &Label,
    (at, until): (usize, usize),
    (music, rules): (Music, &RuleSet),
) -> Told {
    let key = words::key(reading.key);
    match passed {
        Passed::Suggested { by, since: Some(since) } => {
            let place = music.place(*since);
            let also = if by.is_empty() { "" } else { ", and the notes here suggest it too" };
            Told::new(
                format!("since {place}"),
                format!("its chord goes on from {place}{also}"),
                if by.is_empty() { c::of_kept_out(KeptOut::BeginsAgain) } else { c::of_proposers(by) },
            )
        }
        Passed::Suggested { by, since: None } if by.is_empty() => {
            Told::new("yes", "an interpretation comes to hear it here later", c::of_proposers(by))
        }
        Passed::Suggested { since: None, .. } => {
            suggested(&rules.chord.suggested_by(music.slices, at, reading.chord()), music)
        }
        Passed::LetIn { why, at: began } if why.named == NamedIn::BroughtIn => {
            let place = music.place(*began);
            Told::new(
                format!("once {key} came in"),
                format!(
                    "its chord was named in {key} at {place}, as that key came in while the chord sounded"
                ),
                c::NAMED_ANEW,
            )
        }
        Passed::LetIn { why, at: began } => {
            opened(&why.began.opens, reading, Some(music.place(*began)), music)
        }
        Passed::Opens(opens) => opened(opens, reading, None, music),
        Passed::Survives { held, of } => Told {
            short: "yes".to_string(),
            says: format!(
                "of the {of} interpretations still followed at {}, {held} keep it as their reading of this moment",
                music.place(until)
            ),
            condition: None,
            notes: vec![],
            silent: vec![],
        },
        Passed::BorneOut(why) => borne_out(why, (reading, None), music),
        Passed::Offered { leads_to, kept_by, rank, why, more, preferred }
            if leads_to.is_some() || kept_by.is_some() =>
        {
            let (rank, why, more, preferred) = (*rank, *why, *more, *preferred);
            let offered = Passed::Offered { leads_to: None, kept_by: None, rank, why, more, preferred };
            let told = self::passed(&offered, reading, (at, until), (music, rules));
            let led = leads_to.iter().map(|cadence| leading(cadence, reading, music));
            let kept = kept_by.iter().map(|&why| keeping(why, reading, music));
            let says = std::iter::once(told.says.clone()).chain(led).chain(kept);
            Told { says: says.collect::<Vec<_>>().join("; "), ..told }
        }
        Passed::Offered { rank, why: LetIn::Held(_), more, .. } => {
            let says = match *more < 0.05 {
                true => "it is offered, and none costs less to believe".to_string(),
                false => format!(
                    "it is offered: it costs {more:.1} more to believe than the cheapest reading, less than a change of key"
                ),
            };
            Told::new(format!("rank {rank}"), says, c::TOO_COSTLY)
        }
        Passed::Offered { rank, why: why @ LetIn::Answer { .. }, .. } => {
            Told { short: format!("rank {rank}"), ..offered(why, (reading, None, None), at, music) }
        }
    }
}

/// Tells to which arrival the key of a reading owes its place in the order, and from where on it is heard because of it.
fn leading(ahead: &ArrivalAhead, reading: &Label, music: Music) -> String {
    let key = words::key(reading.key);
    let arrival = music.place(ahead.arrival);
    let from = match (ahead.begins, &ahead.before) {
        _ if ahead.by == "mode" => "the dominant before it".to_string(),
        ("chord", Some(before)) => {
            let notes = ahead.chord.iter().filter_map(|name| tpc_from_name(name)).map(words::pitch);
            let notes = notes.collect::<Vec<_>>().join("–");
            let before = parse_key(before).map_or(before.clone(), words::key);
            let from = music.place(ahead.from);
            match ahead.turns_at {
                Some(at) => format!(
                    "the chords from {from} on, the chord before {notes} at {}, which is the first that belongs to {key} and not to {before},",
                    music.place(at)
                ),
                None => format!(
                    "the chords from {from} on, where {notes} is the first that belongs to {key} and not to {before},"
                ),
            }
        }
        ("leading", _) => {
            "the chord here, which leads to that dominant and belongs to that key too,".to_string()
        }
        ("phrase", _) if ahead.from == 0 => "the chords from the start of the piece on".to_string(),
        ("phrase", _) => "the chords from the start of the phrase on".to_string(),
        _ => "its tonic".to_string(),
    };
    let comes = match ahead.by {
        "half_cadence" => format!("the music comes to rest on the dominant of {key} at {arrival}"),
        "resolution" => {
            format!("the dominant of {key} goes to its tonic at {arrival}, and the music goes on in {key}")
        }
        "mode" => format!("the tonic that the dominant goes to at {arrival} is that of {key}"),
        "dominant" => {
            format!(
                "the dominant of {key} goes to its tonic at {arrival}, {key} being the key heard first for both"
            )
        }
        _ => format!("the music comes to a cadence in {key} at {arrival}"),
    };
    format!("{comes}, which lets {from} be heard in {key}, so nothing counts against that key")
}

/// Tells why the moment keeps the key of a reading, in which it was first heard: at `tonic` the key's dominant has gone to its tonic.
fn keeping(why: WhyKept, reading: &Label, music: Music) -> String {
    let key = words::key(reading.key);
    let since = match why {
        WhyKept::Cadence { tonic } => {
            format!(
                "the dominant of {key} goes to its tonic at {}, both in root position",
                music.place(tonic)
            )
        }
        WhyKept::Dominant { dominant, later } => format!(
            "the dominant of {key} is heard there, at {}, but none of {} where later music would put that key first",
            music.place(dominant),
            words::key(later)
        ),
        WhyKept::Opening { tonic } => {
            return format!(
                "the music opens on the tonic of {key}, in root position, and the dominant of {key} goes to its tonic at {}, \
                 so nothing counts against that key",
                music.place(tonic)
            );
        }
    };
    format!(
        "the moment was first heard in {key} and keeps it, since {since}, so nothing counts against that key"
    )
}

/// Tells why a chord may begin in its key and, where it `began` before, at what place.
fn opened(opens: &Opens, reading: &Label, began: Option<String>, music: Music) -> Told {
    let told = let_in(opens.key, reading, (None, music));
    let begins = began.map(|place| format!("its chord begins at {place}"));
    let before = gives_way(opens.before, (&[], 0), music).map(|before| before.says);
    let says = std::iter::once(told.says.clone()).chain(begins).chain(before);
    Told { says: says.collect::<Vec<_>>().join("; "), condition: None, ..told }
}

/// Tells why a step stopped a reading of slice `at`.
pub fn stopped(stop: &Stop, reading: &Label, at: usize, music: Music) -> Told {
    let key = words::key(reading.key);
    let told = match &stop.why {
        Stopped::Unsuggested(missed) => unsuggested(missed, reading, at, music),
        Stopped::Unnamed => Told::new(format!("no such chord in {key}"), c::VOCABULARY.says, c::VOCABULARY),
        Stopped::KeptOut(why) => kept_out(*why, reading, music),
        Stopped::Dropped(why, last) => {
            let told = dropped(*why, (last, None, None), stop.slice, music);
            match last.chord() == reading.chord() {
                true => told,
                // The words are about the chord that followed.
                false => Told {
                    short: format!("as {} followed, {}", words::reading(last), told.short),
                    says: format!(
                        "the last interpretations with it had gone on to {}: {}",
                        words::chord(last.chord()),
                        told.says
                    ),
                    ..told
                },
            }
        }
        Stopped::OverAnotherBass(others) => {
            let others: Vec<String> = others.iter().map(words::reading).collect();
            let short = format!("over another bass: {}", listed_or(&others));
            let says = format!("the interpretations that go on name this chord only as {}", listed(&others));
            Told::new(short, says, c::BASS_HEARD).naming(HeardNote::lowest(music.slices, at), music)
        }
        Stopped::NotGiven => Told::new("not carried on", c::OFFERED_FROM_STATES.says, c::OFFERED_FROM_STATES),
        Stopped::NotOffered(why) => not_offered(why, (reading, None), at, music),
    };
    match stop.slice == at {
        true => told,
        false => Told { short: format!("{} at {}", told.short, music.place(stop.slice)), ..told },
    }
}
