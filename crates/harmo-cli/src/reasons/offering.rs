//! Why a reading that an interpretation gives a moment is offered, or left out.

use super::{Told, placed};
use crate::explain::trace::keys::chord_from;
use crate::explain::trace::words::{self, Music, listed, pitch};
use harmo::conditions as c;
use harmo::offers::added::rootless::dominant_root;
use harmo::offers::evidence::notes::{BassHeard, Lacking, NotesFound, lowest_before};
use harmo::offers::offer::common_chord::TurnsBy;
use harmo::offers::offer::filter::Unheard;
use harmo::offers::offer::pool::reasons::{LeftOut, Offered};
use harmo::offers::offered::left_behind::{ChordSounding, HowLeft, LeftBehind};
use harmo::offers::offered::reasons::{LetIn, NotOffered, Question};
use harmo::offers::order::against::Reason;
use harmo::offers::order::cost::{CostsMore, Item, Stretch, What, margin};
use harmo::rules::chord::condition::stray::{Stray, StrayBy, Unsuggested};
use harmo::rules::chord::let_go::LetGo;
use harmo::rules::grounds::HeardNote;
use harmo::theory::label::Label;

/// Why a reading of slice `at` is offered. Where it names a common chord in the key that the music turns to next, the chord by
/// which it turns is given if it is known.
pub fn offered(why: &LetIn, (reading, turns): (&Label, Option<TurnsBy>), at: usize, music: Music) -> Told {
    match why {
        LetIn::Held(held) => borne_out(held, reading, music),
        LetIn::Answer { question, reading: other, .. } => {
            answers((*question, turns), (reading, other), c::of_let_in(why), (at, music))
        }
    }
}

/// Why the pool of the moment offers a reading that an interpretation gives.
pub fn borne_out(why: &Offered, reading: &Label, music: Music) -> Told {
    let condition = c::of_let_in(&LetIn::Held(*why));
    let told = |short: &str, says: String| Told::new(short, says, condition);
    match why {
        Offered::BorneOut { bass, notes, .. } => {
            let (short, says) = by_bass(*bass, notes, reading, music);
            told(short, says).naming(notes.notes(), music)
        }
        Offered::LeftOpen(notes) => told(
            "left open",
            "it holds every note sounding, though not all the notes that identify its chord have sounded, and each reading that \
             the notes bear out leaves one of them unaccounted for"
                .to_string(),
        )
        .naming(notes.notes(), music),
        Offered::NoneBorneOut => told(
            "as none is",
            "the notes bear out no reading of this moment, so every one is offered that has a key in force on its tonic, in either mode".to_string(),
        ),
        Offered::InKeyHeld(stray, notes) => told(
            "names the chord stated",
            format!(
                "it names the chord of {} in the key of an interpretation whose own chord the {} struck at {} keeps out",
                placed(notes.iter(), music),
                pitch(stray.note.tpc()),
                music.place(stray.note.slice())
            ),
        )
        .naming(notes.iter().chain([stray.note]), music),
        Offered::GoesOnAs(let_go, notes) => told(
            "what is left of the seventh chord",
            format!("of the seventh chord heard before, {}, so it goes on as this triad", steps_of(let_go, music)),
        )
        .naming(notes_of(let_go).chain(notes.notes()), music),
    }
}

/// How the notes bear out a reading over its bass, in a few words and in a clause.
fn by_bass(bass: BassHeard, notes: &NotesFound, reading: &Label, music: Music) -> (&'static str, String) {
    let lowest = pitch(notes.bass.tpc());
    let at = music.place(notes.bass.slice());
    let members = placed(notes.members.iter(), music);
    match bass {
        BassHeard::AtMoment => {
            let heard = placed(notes.members.iter().chain([notes.bass]), music);
            // Another note is lowest at the moment, where the bass is one remembered.
            let below = notes.also.iter().next().map_or(String::new(), |note| {
                format!(", though the lowest note at {} is {}", music.place(note.slice()), pitch(note.tpc()))
            });
            (
                "yes",
                format!(
                    "its bass is the {lowest} heard at {at}{below}, and the notes that identify its chord sound: {heard}"
                ),
            )
        }
        BassHeard::LedChord => {
            let struck = notes
                .also
                .iter()
                .next()
                .map_or(String::new(), |note| format!(", struck at {}", music.place(note.slice())));
            (
                "over the bass that led it",
                format!(
                    "its chord, {members}, lasts over the lowest bass it has had, {lowest}{struck}, though another of its notes is lowest now"
                ),
            )
        }
        BassHeard::UnderLine => (
            "yes",
            format!(
                "{lowest} at {at} was the lowest of the notes that stated its chord, {members}, before a line went on alone"
            ),
        ),
        BassHeard::TonicPedal => (
            "above a pedal point",
            format!(
                "its notes, {members}, state the chord above {}, held in the bass as a pedal point",
                pitch(reading.key.tonic)
            ),
        ),
    }
}

/// Why the other answer to a question that a reading leaves open is offered beside it.
fn answers(
    (question, turns): (Question, Option<TurnsBy>),
    (reading, answered): (&Label, &Label),
    condition: c::Condition,
    (at, music): (usize, Music),
) -> Told {
    let other = words::reading(answered);
    let says = match question {
        Question::LocalTonic => {
            format!("the chord of {other} is named both in the current key and in the local key beside it")
        }
        Question::Dominant => {
            let root = dominant_root(answered).map_or(String::new(), |root| format!(", {},", pitch(root)));
            format!(
                "it is the other name of {other}: at {} the dominant's root{root} is silent, and a dominant heard without its root is both \
                 V and vii°",
                music.place(at)
            )
        }
        Question::ParallelMode => format!("it names the chord of {other} in the parallel key"),
        Question::CommonChord => {
            let key = words::key(reading.key);
            let turns = turns.map_or(
                format!("{key}, to which an interpretation of the music goes on"),
                |TurnsBy { chord, at }| {
                    format!(
                        "{key}, to which an interpretation of the music goes on: from {} it hears {}{}",
                        music.place(at),
                        words::reading(&chord),
                        if chord.key == reading.key { "" } else { ", a chord applied to its tonic" }
                    )
                },
            );
            format!("it names the chord of {other}, which both keys have, in {turns}")
        }
    };
    Told::new("another name", says, condition)
}

/// Why a reading of slice `at` is not offered, with the first slice where its chord began, if that is known.
pub fn not_offered(
    why: &NotOffered,
    (reading, since): (&Label, Option<usize>),
    at: usize,
    music: Music,
) -> Told {
    let condition = c::of_not_offered(why);
    let told = |short: String, says: String| Told::new(short, says, condition);
    match why {
        NotOffered::TooCostly(costs) => {
            let notes = costs.against.iter().flat_map(notes_against).copied().collect::<Vec<_>>();
            told("much less likely than another".to_string(), costs_more(costs, reading, music))
                .naming(notes, music)
        }
        NotOffered::LeftBehind(left, Some(how)) => {
            let notes = [how.cadence.tonic, how.dominant, how.tonic]
                .into_iter()
                .flat_map(|chord| chord.notes.iter().collect::<Vec<_>>());
            told(format!("{} has been left behind", words::key(left.key)), left_behind(left, how, music))
                .naming(notes, music)
        }
        NotOffered::LeftBehind(LeftBehind { key, cadence, since, until }, None) => {
            let (key, cadence) = (words::key(*key), words::key(*cadence));
            told(
                format!("{key} has been left behind"),
                format!(
                    "the music has gone on in {cadence}, the key of a cadence, since {}, and up to {} neither {key}'s own \
                     dominant nor its tonic shows {key} again",
                    music.place(*since),
                    music.place(*until)
                ),
            )
        }
        NotOffered::LacksMember(member) => {
            let (name, tpc) = match *member {
                Unheard::Root(tpc) => ("root", tpc),
                Unheard::Seventh(tpc) => ("seventh", tpc),
            };
            let its = pitch(tpc);
            let since = since
                .map_or(String::new(), |since| format!(" since the chord began, at {}", music.place(since)));
            told(
                format!("its {name}, {its}, does not sound"),
                format!(
                    "its {name}, {its}, has not sounded{since}, and a seventh chord is offered only once it has"
                ),
            )
            .naming_all(at, music)
            .lacking(vec![tpc])
        }
        NotOffered::Pool(LeftOut::KeyNotInPlay { in_play, until }) => {
            let key = words::key(reading.key);
            told(
                format!("{key} is not in force"),
                format!(
                    "{key} is not in force: in the interpretations that go on from it, the only keys in force {} are those on {}",
                    match *until == at {
                        true => format!("at {}, where the music heard ends,", music.place(at)),
                        false => format!(
                            "from {} to {}, as far as the music is heard,",
                            music.place(at),
                            music.place(*until)
                        ),
                    },
                    listed(&in_play.iter().map(pitch).collect::<Vec<_>>())
                ),
            )
        }
        NotOffered::Pool(LeftOut::NotBorneOut { lacking: Lacking::Bass { needed, heard }, over }) => {
            let before = lowest_before(music.slices, *needed, (over.0, at));
            let needed = pitch(*needed);
            let heard_as = heard.map_or(String::new(), |heard| {
                format!(": the lowest note is {} at {}", pitch(heard.tpc()), music.place(heard.slice()))
            });
            let before = before.map_or(String::new(), |before| {
                format!(", though {needed} was the lowest at {}", music.place(before.slice()))
            });
            told(
                format!("{needed} is not the bass"),
                format!("{needed}, the bass it names, is not the bass heard at the moment{heard_as}{before}"),
            )
            .naming(*heard, music)
        }
        NotOffered::Pool(LeftOut::NotBorneOut { lacking: Lacking::Members(silent), over }) => {
            let lasts = format!("{}, as long as the chord lasts", music.stretch(*over));
            let silent: Vec<_> = silent.iter().collect();
            let names: Vec<String> = silent.iter().copied().map(pitch).collect();
            let (short, says) = match names.as_slice() {
                [] => (
                    "its notes do not sound together".to_string(),
                    "the notes that identify its chord do not sound together near the moment".to_string(),
                ),
                [one] => (
                    format!("{one} does not sound"),
                    format!("{one}, by which its chord is known, does not sound {lasts}"),
                ),
                several => {
                    let several = listed(several);
                    (
                        format!("{several} do not sound"),
                        format!("{several}, by which its chord is known, do not sound {lasts}"),
                    )
                }
            };
            told(short, says).naming_all(at, music).lacking(silent)
        }
        NotOffered::Pool(LeftOut::LetGo(let_go)) => {
            let gone: Vec<String> = let_go.steps().map(|step| pitch(step.from.tpc())).collect();
            told(
                format!("{} has moved on", listed(&gone)),
                format!("{}, and does not come back while the chord lasts", steps_of(let_go, music)),
            )
            .naming(notes_of(let_go), music)
        }
        NotOffered::Pool(LeftOut::KeptOut(stray)) => kept_from_moment(stray, condition, music),
    }
}

/// Says by which chords the music left a key behind: a cadence in another key, and that key's dominant and tonic after it.
fn left_behind(LeftBehind { key, until, .. }: &LeftBehind, how: &HowLeft, music: Music) -> String {
    let (key, other) = (words::key(*key), words::key(how.cadence.key));
    let HowLeft { cadence, dominant, tonic, is_cadence, later } = how;

    let sounding = |chord: &ChordSounding| placed(chord.notes.iter(), music);
    let before = cadence.dominant.map_or(String::new(), |before| {
        format!(", after {}", chord_from(before, cadence.tonic.at.saturating_sub(1).max(before.start), music))
    });
    let tonic = match is_cadence {
        true => format!("another cadence arrives with {}", sounding(tonic)),
        false => format!("{} its tonic", sounding(tonic)),
    };
    let later = later.map_or(String::new(), |(key, at)| {
        format!("; a cadence in {} follows at {}", words::key(key), music.place(at))
    });
    format!(
        "a cadence in {other} arrives with {}{before}, and then the music goes on in {other}: {} state its dominant, {}, and \
         {tonic}{later}; since then, up to {}, neither {key}'s own dominant nor its tonic shows {key} again",
        sounding(&cadence.tonic),
        sounding(dominant),
        words::chord(dominant.chord),
        music.place(*until),
    )
}

/// Says how much more speaks against a reading than against the cheapest, and what it is, leaving out what speaks against both
/// alike.
fn costs_more(costs: &CostsMore, reading: &Label, music: Music) -> String {
    let CostsMore { more, cheapest, against, against_cheapest } = costs;
    let list = |of: &[Item], others: &[Item], label: &Label| {
        let of_these = |item: &&Item| !others.contains(item);
        of.iter().filter(of_these).map(|item| speaks_against(item, label, music)).collect::<Vec<_>>()
    };
    let other = words::reading(cheapest);
    let mut says = format!(
        "it has {more:.1} points more against it than {other}, which has the least; a reading {:.1} or more behind is not offered, as \
         much as a change of key counts. Against it: {}",
        margin(),
        list(against, against_cheapest, reading).join("; ")
    );
    let against_other = list(against_cheapest, against, cheapest);
    if !against_other.is_empty() {
        says += &format!(". Against {other}: {}", against_other.join("; "));
    }
    says
}

/// The notes named by one thing that speaks against a reading.
fn notes_against(item: &Item) -> &[HeardNote] {
    match &item.what {
        What::OnBeat { notes, .. } => notes,
        What::OverSpan { outside, .. } => outside,
        What::Key { .. } | What::Steps(_) => &[],
    }
}

/// Says one thing that speaks against a reading, with its points.
fn speaks_against(Item { what, amount }: &Item, reading: &Label, music: Music) -> String {
    let does =
        |count: usize, one: &str, more: &str| if count == 1 { one.to_string() } else { more.to_string() };
    let says = match what {
        What::OnBeat { about, notes, missing, within: (from, to) } => {
            let count = notes.len();
            let notes = placed(notes.iter().copied(), music);
            match about {
                Reason::Outside => format!("{notes} {} outside its chord", does(count, "lies", "lie")),
                Reason::StepsOn => format!(
                    "{notes} {} outside its chord, though {} on by step to a note of it",
                    does(count, "lies", "lie"),
                    does(count, "it moves", "they move")
                ),
                Reason::Unresolved => format!("{notes}, its seventh, does not go on down by step"),
                Reason::Incomplete => format!(
                    "it is a seventh chord, and its {} {} not sound {}",
                    listed(&missing.iter().copied().map(pitch).collect::<Vec<_>>()),
                    does(missing.len(), "does", "do"),
                    match from == to {
                        true => format!("at {}", music.place(*from)),
                        false => format!("from {} to {}", music.place(*from), music.place(*to)),
                    }
                ),
                _ => format!("{notes}, a note of its chord, only decorates another chord"),
            }
        }
        What::OverSpan { span, outside, missing, fewest } => {
            let mut left = Vec::new();
            if !outside.is_empty() {
                let mut names: Vec<String> = Vec::new();
                for name in outside.iter().map(|note| pitch(note.tpc())) {
                    if !names.contains(&name) {
                        names.push(name);
                    }
                }
                let times = if outside.len() > names.len() {
                    format!(", {} times in all,", outside.len())
                } else {
                    String::new()
                };
                left.push(format!(
                    "{}{times} {} outside its chord",
                    listed(&names),
                    does(names.len(), "lies", "lie")
                ));
            }
            if !missing.is_empty() {
                let names: Vec<String> = missing.iter().copied().map(pitch).collect();
                left.push(format!("its {} {} not sound", listed(&names), does(names.len(), "does", "do")));
            }
            let best = match fewest {
                0 => String::new(),
                1 => "; one of these does not count, as the best chord there leaves one note unexplained too"
                    .to_string(),
                n => format!(
                    "; {n} of these do not count, as the best chord there leaves {n} notes unexplained too"
                ),
            };
            format!(
                "over {}, {}{best}",
                if *span == "part of the beat" {
                    "this part of the beat".to_string()
                } else {
                    format!("the {span}")
                },
                left.join(" and ")
            )
        }
        What::Key { likeliest, over } => {
            let heard = match over {
                Stretch::Passage => "the music heard",
                Stretch::Around => "the music just around the moment",
            };
            format!("{} suits {heard} less well than {}", words::key(reading.key), words::key(*likeliest))
        }
        What::Steps(1) => format!("its chord lies a step from the tonic of {}", words::key(reading.key)),
        What::Steps(steps) => format!(
            "its chord lies {steps} steps from the tonic of {}, where the dominant lies 1",
            words::key(reading.key)
        ),
    };
    format!("{says} ({amount:.1})")
}

/// How a note sounding at the moment keeps a chord from being offered there.
fn kept_from_moment(stray: &Stray, condition: c::Condition, music: Music) -> Told {
    let (note, place) = (pitch(stray.note.tpc()), music.place(stray.note.slice()));
    let (short, says) = match &stray.by {
        StrayBy::ChordNotSuggested(Unsuggested { member, next, .. }) => {
            let member = member.map_or("none".to_string(), |member| format!("only {}", pitch(member.tpc())));
            let next = next.map_or(String::new(), |next| {
                format!(" until it goes on to {} at {}", pitch(next.tpc()), music.place(next.slice()))
            });
            (
                format!("{note} belongs to another chord"),
                format!(
                    "the {note} struck at {place} lies outside it and stays{next}, while {member} of the chord's notes sounds, so \
                     it is a note of another chord"
                ),
            )
        }
        StrayBy::FigureNote { lowest } => (
            format!("{note} is no bass of its own"),
            format!(
                "its bass, the {note} struck at {place}, is only a note of a broken chord, which is offered over the lowest bass \
                 it has had, {} at {}",
                pitch(lowest.tpc()),
                music.place(lowest.slice())
            ),
        ),
    };
    Told::new(short, says, condition).naming([stray.note], music)
}

/// How the root or seventh of a chord moved on: "its E has moved by step to F♯ at m. 25, beat 1".
fn steps_of(let_go: &LetGo, music: Music) -> String {
    let steps = let_go.steps().map(|step| {
        let (from, to) = (pitch(step.from.tpc()), pitch(step.to.tpc()));
        format!("its {from} has moved by step to {to} at {}", music.place(step.to.slice()))
    });
    listed(&steps.collect::<Vec<_>>())
}

fn notes_of(let_go: &LetGo) -> impl Iterator<Item = HeardNote> + use<> {
    let_go.steps().flat_map(|step| [step.from, step.to])
}
