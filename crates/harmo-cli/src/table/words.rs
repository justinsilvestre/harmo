//! The words of the table: for each step that a reading passed or that stopped it, a few words for its cell, a sentence with
//! its source, and the notes it names. A reading that a step stopped is told as its trace tells it (`explain::trace`).

use crate::explain::trace::steps::{
    identifying_notes, kept_from_moment, let_go_of, not_borne_out, unproposed_says, where_borne,
    words_of_missing,
};
use crate::explain::trace::words::{self, Music, listed, listed_or, pitch};
use harmo::considered::{Passed, Stop, Stopped};
use harmo::engine::parents::opens::{GivesWay, KeptOut, KeyLetIn, Opens};
use harmo::engine::search::audit::Outcome;
use harmo::engine::search::decisions::DropReason;
use harmo::engine::search::evidence::Contradicted;
use harmo::engine::search::listener::chord::{Enters, NoEntry};
use harmo::engine::search::listener::keys::{NamedIn, OutOfPlay};
use harmo::engine::search::listener::opening::OutOfOpening;
use harmo::engine::search::listener::trace::conditions::{self as c, Condition};
use harmo::engine::search::listener::trace::{Culprit, Fate};
use harmo::offers::evidence::notes::{BassHeard, Lacking};
use harmo::offers::offer::filter::Unheard;
use harmo::offers::offer::pool::reasons::{LeftOut, Offered};
use harmo::offers::offered::reasons::{LetIn, NotOffered};
use harmo::pitch::Tpc;
use harmo::rules::chord::condition::stated::Missing;
use harmo::rules::chord::condition::stray::Why;
use harmo::rules::chord::condition::unresolved::NoteOutside;
use harmo::rules::chord::condition::{Ruled, RuledBy};
use harmo::rules::chord::proposal::Unproposed;
use harmo::rules::key::sign::Sign;
use harmo::theory::label::Label;

/// What a cell says of a step.
pub struct Told {
    /// A few words: "D does not sound".
    pub short: String,
    /// A sentence without its source.
    pub says: String,
    /// The rule in plain words, its source and its place in the code.
    pub condition: Option<Condition>,
    /// The notes named, each by the slice it was struck at and its place among the notes there.
    pub notes: Vec<(usize, usize)>,
    /// The notes that would have to sound and do not.
    pub silent: Vec<Tpc>,
}

impl Told {
    fn new(short: impl Into<String>, says: impl Into<String>, condition: Condition) -> Told {
        let (short, says) = (short.into(), says.into());
        Told { short, says, condition: Some(condition), notes: vec![], silent: vec![] }
    }

    fn naming(self, notes: impl IntoIterator<Item = (usize, usize)>) -> Told {
        Told { notes: notes.into_iter().collect(), ..self }
    }

    fn lacking(self, silent: Vec<Tpc>) -> Told {
        Told { silent, ..self }
    }
}

/// Every note sounding over some slices, each once, by the slice it was struck at.
fn sounding(music: Music, slices: std::ops::RangeInclusive<usize>) -> Vec<(usize, usize)> {
    let mut found: Vec<(usize, usize)> = Vec::new();
    for slice in slices {
        for note in &music.slices[slice].notes {
            let at = struck_at(music, slice, note);
            if !found.contains(&at) {
                found.push(at);
            }
        }
    }
    found
}

/// Where a note sounding at a slice was struck: the slice, and its place among the notes there.
fn struck_at(music: Music, slice: usize, note: &harmo::score::slicing::SliceNote) -> (usize, usize) {
    let is_it = |other: &harmo::score::slicing::SliceNote| {
        (other.midi, other.tpc, other.part, other.voice) == (note.midi, note.tpc, note.part, note.voice)
    };
    let place = |slice: usize| music.slices[slice].notes.iter().position(is_it);
    let mut at = (slice, place(slice).unwrap_or(0));
    while at.0 > 0 && !music.slices[at.0].notes[at.1].attacked {
        let Some(before) = place(at.0 - 1) else { break };
        at = (at.0 - 1, before);
    }
    at
}

/// Tells why a reading of slice `at` passed a step, where the readings were offered at slice `until`.
pub fn passed(passed: &Passed, reading: &Label, (at, until): (usize, usize), music: Music) -> Told {
    let key = words::key(reading.key);
    match passed {
        Passed::Suggested { by, since: Some(since) } => {
            let place = music.place(*since);
            let also = if by.is_empty() { "" } else { ", and the notes here suggest it too" };
            Told::new(
                format!("since {place}"),
                format!("its chord goes on from {place}{also}"),
                if by.is_empty() { c::of_outcome(Some(Outcome::Restated)) } else { c::of_proposers(by) },
            )
        }
        Passed::Suggested { by, since: None } => {
            let condition = c::of_proposers(by);
            let ours = |&&(slice, place): &&(usize, usize)| {
                reading.chord().member_index(music.slices[slice].notes[place].tpc).is_some()
            };
            let notes: Vec<(usize, usize)> = sounding(music, at..=at).iter().filter(ours).copied().collect();
            let mut names: Vec<String> = Vec::new();
            for &(slice, place) in &notes {
                let name = pitch(music.slices[slice].notes[place].tpc);
                if !names.contains(&name) {
                    names.push(name);
                }
            }
            let verb = if names.len() == 1 { "sounds" } else { "sound" };
            let says = match by.as_slice() {
                [] => "an interpretation comes to hear it here later".to_string(),
                ["chord.propose_resolution"] => condition.says.to_string(),
                _ => format!("{} of its notes {verb} at {}", listed(&names), music.place(at)),
            };
            Told::new("yes", says, condition).naming(notes)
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
            let enters = match why.began.enters {
                Enters::FirstChord => "it opens the piece",
                Enters::PointsAway => "a note points away from the chord before",
                Enters::LacksRoot => "the notes state a triad of the chord before, which lacks its root",
                _ => "a note of the line leaves the chord before",
            };
            opened(&why.began.opens, &key, (music.place(*began), Some(enters)))
        }
        Passed::Opens(opens) => opened(opens, &key, (music.place(at), None)),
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
        Passed::BorneOut(why) => {
            let short = match why {
                Offered::BorneOut { bass: BassHeard::LedChord, .. } => "over the bass that led it",
                Offered::BorneOut { bass: BassHeard::TonicPedal, .. } => "above a pedal point",
                Offered::BorneOut { .. } => "yes",
                Offered::LeftOpen => "left open",
                Offered::NoneBorneOut => "as none is",
                Offered::InKeyHeld(_) => "names the chord stated",
                Offered::GoesOnAs(_) => "what is left of the seventh chord",
            };
            let condition = c::of_let_in(&LetIn::Held(*why));
            let Offered::BorneOut { bass: BassHeard::AtMoment | BassHeard::UnderLine, over } = why else {
                return Told::new(short, condition.says, condition);
            };
            let notes = identifying_notes(reading);
            let says = format!(
                "its bass and the notes that identify its chord, {}, sound {}",
                listed(&notes),
                where_borne((reading, at), *over, music)
            );
            let is_one = |&&(slice, place): &&(usize, usize)| {
                notes.contains(&pitch(music.slices[slice].notes[place].tpc))
            };
            let named: Vec<(usize, usize)> =
                sounding(music, over.0..=over.1).iter().filter(is_one).copied().collect();
            Told::new(short, says, condition).naming(named)
        }
        Passed::Offered { rank, why, more, .. } => {
            let condition = match why {
                LetIn::Held(_) => c::TOO_COSTLY,
                LetIn::Answer { .. } => c::of_let_in(why),
            };
            let says = match why {
                LetIn::Held(_) if *more < 0.05 => "it is offered, and none costs less to believe".to_string(),
                LetIn::Held(_) => format!(
                    "it is offered: it costs {more:.1} more to believe than the cheapest reading, less than a change of key"
                ),
                LetIn::Answer { reading, .. } => {
                    format!(
                        "it is offered as another name of {}: {}",
                        words::reading(reading),
                        condition.says
                    )
                }
            };
            Told::new(format!("rank {rank}"), says, condition)
        }
    }
}

/// Tells why a chord may begin in its key, and at what place.
fn opened(opens: &Opens, key: &str, (place, enters): (String, Option<&str>)) -> Told {
    let (short, let_in) = match opens.key {
        KeyLetIn::FirstChord => ("first chord", format!("{key}'s scale holds the notes of the first chord")),
        KeyLetIn::Held | KeyLetIn::Sign(Sign::Held) => ("yes", format!("{key} is the key held")),
        KeyLetIn::InPlay => ("in a local key", format!("{key} is in force beside the key held")),
        KeyLetIn::Sign(sign) => (
            "by a sign of its key",
            match sign {
                Sign::Opening => {
                    format!("no key is held yet, and the chord is the tonic or dominant of {key}")
                }
                Sign::PointOfModulation => format!("the chord belongs to {key} and not to the key held"),
                Sign::TonicSixFour => format!("the chord is {key}'s tonic six-four, going to its dominant"),
                Sign::TonicAfterDominant => format!("the chord is {key}'s tonic after its dominant"),
                Sign::AugmentedSixth => {
                    format!("the chord is an augmented sixth, leading to the dominant of {key}")
                }
                _ => format!("the chord is common to both keys, and a note that only {key} has follows"),
            },
        ),
    };
    let before = match opens.before {
        GivesWay::Reheard => Some("the notes rule out the chord before"),
        _ => enters,
    };
    let says = match before {
        Some(before) => format!("{let_in}; its chord begins at {place}, where {before}"),
        None => let_in,
    };
    Told { condition: None, ..Told::new(short, says, c::KEY_HELD) }
}

/// Tells why a step stopped a reading of slice `at`.
pub fn stopped(stop: &Stop, reading: &Label, at: usize, music: Music) -> Told {
    let key = words::key(reading.key);
    let told = match &stop.why {
        Stopped::Unsuggested(missed) => unsuggested(missed, reading, at, music),
        Stopped::Unnamed => Told::new(format!("no such chord in {key}"), c::VOCABULARY.says, c::VOCABULARY),
        Stopped::KeptOut(why) => kept_out(*why, &key, stop.slice, music),
        Stopped::Dropped(why) => dropped(*why, reading, stop.slice, music),
        Stopped::OverAnotherBass(others) => {
            let others: Vec<String> = others.iter().map(words::reading).collect();
            let short = format!("over another bass: {}", listed_or(&others));
            let says = format!("the interpretations that go on name this chord only as {}", listed(&others));
            Told::new(short, says, c::BASS_HEARD).naming(sounding(music, at..=at).into_iter().take(1))
        }
        Stopped::NotGiven => Told::new("not carried on", c::OFFERED_FROM_STATES.says, c::OFFERED_FROM_STATES),
        Stopped::NotOffered(why) => not_offered(why, reading, at, music),
    };
    match stop.slice == at {
        true => told,
        false => Told { short: format!("{} at {}", told.short, music.place(stop.slice)), ..told },
    }
}

fn unsuggested(missed: &[(&'static str, Vec<Unproposed>)], reading: &Label, at: usize, music: Music) -> Told {
    let chord = reading.chord();
    let heard: Vec<Tpc> = music.slices[at].notes.iter().map(|note| note.tpc).collect();
    let (ours, silent): (Vec<Tpc>, Vec<Tpc>) = chord.members().partition(|member| heard.contains(member));
    let names: Vec<String> = ours.iter().map(|&member| pitch(member)).collect();
    let short = match names.len() {
        0 => "none of its notes sounds".to_string(),
        1 => format!("only {} of it sounds", names[0]),
        _ => "the notes do not suggest it".to_string(),
    };
    let tests = missed.iter().flat_map(|(_, tests)| tests).filter(|test| **test != Unproposed::Silent);
    let reasons: Vec<String> =
        tests.map(|test| unproposed_says(*test, (chord, &heard), music.place(at))).collect();
    let says = format!(
        "at {}, the notes do not suggest {}: {}",
        music.where_sounding(at),
        words::chord(chord),
        reasons.join("; ")
    );
    Told::new(short, says, c::CHORD_PROPOSED).naming(sounding(music, at..=at)).lacking(silent)
}

fn kept_out(why: KeptOut, key: &str, at: usize, music: Music) -> Told {
    let condition = c::of_outcome(Some(why.into()));
    let place = music.place(at);
    let plain = |short: String| Told::new(short.clone(), format!("{short}: {}", condition.says), condition);
    match why {
        KeptOut::NotAdmitted => plain(format!("no way into {key}")),
        KeptOut::OutsideFirstScale(note) => {
            let name = pitch(music.slices[at].notes[note as usize].tpc);
            plain(format!("{name} is outside {key}")).naming([(at, note as usize)])
        }
        KeptOut::NoSign => Told::new(
            format!("no sign of {key}"),
            format!("nothing at {place} signals a move to {key}"),
            condition,
        ),
        KeptOut::BeginsAgain => plain("its chord goes on already".to_string()),
        KeptOut::PedalLeft(note) => {
            about(note, at, condition, music, |name| format!("the pedal point {name} moves on"))
        }
        KeptOut::Unresolved(note) => {
            about(note, at, condition, music, |name| format!("{name} still belongs to the chord before"))
        }
    }
}

/// Tells of a note outside a chord, and how its line moves.
fn about(
    outside: NoteOutside,
    at: usize,
    condition: Condition,
    music: Music,
    short: impl Fn(String) -> String,
) -> Told {
    let culprit = Culprit::of(outside, (music.slices, at));
    let says = format!("{}; {}", condition.says, music.culprit(&culprit));
    let note = (outside.onset as usize, outside.note as usize);
    Told::new(short(pitch(culprit.note.tpc)), says, condition).naming([note])
}

fn dropped(why: DropReason, reading: &Label, at: usize, music: Music) -> Told {
    let key = words::key(reading.key);
    let condition = c::of_fate(fate_of(why));
    let plain = |short: String| Told::new(short.clone(), format!("{short}: {}", condition.says), condition);
    match why {
        DropReason::Chord(Contradicted::Ruled(by)) => ruled(by, reading, at, music),
        DropReason::Chord(Contradicted::NoEntry(why)) => plain(
            match why {
                NoEntry::NothingPointsAway => "nothing leaves the chord before",
                NoEntry::LineStays => "the line stays in the chord before",
                NoEntry::LacksLine => "it lacks a note of the line",
            }
            .to_string(),
        )
        .naming(sounding(music, at..=at)),
        DropReason::Opening(OutOfOpening::OutsideScale(note)) => {
            let name = words::pitch_against(music.slices[at].notes[note as usize].tpc, reading.key);
            plain(format!("{name} is outside {key}")).naming([(at, note as usize)])
        }
        DropReason::Opening(OutOfOpening::SettledElsewhere) => plain("another key is confirmed".to_string()),
        DropReason::Key(OutOfPlay::OpeningKeyLacks) => plain(format!("{key} lacks a note heard")),
        DropReason::Key(OutOfPlay::NotInPlay) => plain(format!("{key} is not in force")),
        DropReason::Key(OutOfPlay::PivotUnborne) => plain("no sign of its key followed".to_string()),
    }
}

fn fate_of(why: DropReason) -> Fate {
    match why {
        DropReason::Chord(why) => why.into(),
        DropReason::Opening(why) => why.into(),
        DropReason::Key(why) => why.into(),
    }
}

/// Tells why the notes rule a chord out.
fn ruled(by: RuledBy, reading: &Label, at: usize, music: Music) -> Told {
    let condition = c::of_fate(Fate::Ruled(by.ruled));
    if let Some(note) = by.note {
        return about(note, at, condition, music, |name| match by.ruled {
            Ruled::UnansweredAnticipation => format!("{name} anticipates no chord"),
            _ => format!("{name} does not fit it"),
        });
    }
    let member = |place: usize, name: &str| {
        let member = reading.chord().members().nth(place).unwrap_or(reading.root);
        let short = format!("its {name}, {}, does not sound", pitch(member));
        Told::new(short.clone(), format!("{short}: {}", condition.says), condition).lacking(vec![member])
    };
    let told = match by.ruled {
        Ruled::Unstated(Missing::Root) => member(0, "root"),
        Ruled::Unstated(Missing::Fifth) => member(2, "fifth"),
        Ruled::Unstated(Missing::Seventh) => member(3, "seventh"),
        Ruled::Unstated(Missing::Altered) => {
            Told::new("a note of it sounds altered", condition.says, condition)
        }
        _ => Told::new("the notes state another chord", condition.says, condition),
    };
    told.naming(sounding(music, at..=at))
}

fn not_offered(why: &NotOffered, reading: &Label, at: usize, music: Music) -> Told {
    let condition = c::of_not_offered(why);
    match why {
        NotOffered::TooCostly(reason) => {
            Told::new("much less likely than another", reason.trim_end_matches('.'), condition)
        }
        NotOffered::LeftBehind(why) => {
            let short = format!("{} has been left behind", words::key(why.key));
            Told::new(short, words::left_behind(why), condition)
        }
        NotOffered::LacksMember(member) => {
            let (place, name) = if *member == Unheard::Root { (0, "root") } else { (3, "seventh") };
            let tpc = reading.chord().members().nth(place).unwrap_or(reading.root);
            let short = format!("its {name}, {}, does not sound", pitch(tpc));
            Told::new(short.clone(), format!("{short}: {}", condition.says), condition)
                .naming(sounding(music, at..=at))
                .lacking(vec![tpc])
        }
        NotOffered::Pool(LeftOut::KeyNotInPlay) => {
            let short = format!("{} is not in force", words::key(reading.key));
            Told::new(short.clone(), format!("{short}: {}", condition.says), condition)
        }
        NotOffered::Pool(LeftOut::NotBorneOut { lacking, over }) => {
            let (silent, missing) = words_of_missing(reading, *over, music);
            let short = match missing.as_slice() {
                [] if *lacking == Lacking::Bass => format!("{} is not the bass", pitch(reading.bass())),
                [] if *lacking == Lacking::Gathering => {
                    "its notes come one by one and do not join".to_string()
                }
                [] => "its notes do not sound together".to_string(),
                [one] => format!("{one} does not sound"),
                notes => format!("{} do not sound", listed(notes)),
            };
            let says = not_borne_out(reading, *lacking, *over, music);
            Told::new(short, says, condition).naming(sounding(music, over.0..=over.1)).lacking(silent)
        }
        NotOffered::Pool(LeftOut::LetGo(let_go)) => {
            let gone: Vec<String> = let_go.steps().map(|step| pitch(step.from.1.tpc)).collect();
            let short = format!("{} has moved on", listed(&gone));
            let left = let_go.steps().flat_map(|step| [step.from, step.to]);
            Told::new(short, let_go_of(let_go, music), condition)
                .naming(left.map(|(slice, note)| struck_at(music, slice, &note)))
        }
        NotOffered::Pool(LeftOut::KeptOut(stray)) => {
            let name = pitch(stray.note.tpc);
            let short = match stray.why {
                Why::FigureNote => format!("{name} is no bass of its own"),
                Why::HarmonyOfTheirOwn => "the notes outside it are a chord".to_string(),
                _ => format!("{name} belongs to another chord"),
            };
            Told::new(short, kept_from_moment(stray, music), condition).naming([struck_at(
                music,
                stray.onset,
                &stray.note,
            )])
        }
    }
}
