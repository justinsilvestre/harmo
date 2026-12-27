//! Why a reading that an interpretation gives a moment is offered, or left out.

use super::{Told, sounding, struck_at};
use crate::explain::trace::words::{self, Music, listed, pitch};
use harmo::conditions as c;
use harmo::offers::evidence::notes::{BassHeard, Lacking};
use harmo::offers::offer::filter::Unheard;
use harmo::offers::offer::pool::reasons::{LeftOut, Offered};
use harmo::offers::offered::left_behind::LeftBehind;
use harmo::offers::offered::reasons::{LetIn, NotOffered, Question};
use harmo::rules::chord::condition::stray::{Stray, Why};
use harmo::rules::chord::let_go::LetGo;
use harmo::theory::label::Label;

/// Why a reading of slice `at` is offered.
pub fn offered(why: &LetIn, reading: &Label, at: usize, music: Music) -> Told {
    match why {
        LetIn::Held(held) => borne_out(held, reading, at, music),
        LetIn::Answer { question, reading: other, .. } => answers(*question, other, c::of_let_in(why)),
    }
}

/// Why the pool of the moment offers a reading that an interpretation gives.
pub fn borne_out(why: &Offered, reading: &Label, at: usize, music: Music) -> Told {
    let condition = c::of_let_in(&LetIn::Held(*why));
    let told = |short: &str, says: String| Told::new(short, says, condition);
    let bass = pitch(reading.bass());
    match why {
        Offered::BorneOut { bass: BassHeard::AtMoment, .. } => told(
            "yes",
            format!("its bass, {bass}, and the notes that identify its chord have sounded"),
        ),
        Offered::BorneOut { bass: BassHeard::LedChord, .. } => told(
            "over the bass that led it",
            format!("its chord lasts over {bass}, the lowest bass it has had, though another of its notes is lowest now"),
        ),
        Offered::BorneOut { bass: BassHeard::UnderLine, .. } => told(
            "yes",
            format!("{bass} was the lowest of the notes that stated its chord, before a line went on alone"),
        ),
        Offered::BorneOut { bass: BassHeard::TonicPedal, .. } => told(
            "above a pedal point",
            format!(
                "the notes above the bass state its chord, over {} held as a pedal point",
                pitch(reading.key.tonic)
            ),
        ),
        Offered::LeftOpen => told(
            "left open",
            "it holds every note sounding, though not all the notes that identify it have sounded, and every reading that the \
             notes bear out leaves one of them unaccounted for"
                .to_string(),
        ),
        Offered::NoneBorneOut => told(
            "as none is",
            "the notes bear out no reading of this moment, so every one whose key is in force is offered".to_string(),
        ),
        Offered::InKeyHeld(stray) => told(
            "names the chord stated",
            format!(
                "it names, in the key of an interpretation that goes on, the chord that the notes state; the {} struck at {} \
                 keeps out that interpretation's own chord",
                pitch(stray.note.tpc),
                music.place(stray.onset)
            ),
        )
        .naming([struck_at(music, stray.onset, &stray.note)]),
        Offered::GoesOnAs(let_go) => told(
            "what is left of the seventh chord",
            format!("of the seventh chord heard before, {}, so it goes on as this triad", steps_of(let_go, music)),
        )
        .naming(notes_of(let_go, music)),
    }
    .or_naming(|| {
        let is_ours = |&(slice, place): &(usize, usize)| {
            reading.chord().member_index(music.slices[slice].notes[place].tpc).is_some()
        };
        sounding(music, at).into_iter().filter(is_ours).collect()
    })
}

/// Why the other answer to a question that a reading leaves open is offered beside it.
fn answers(question: Question, other: &Label, condition: c::Condition) -> Told {
    let other = words::reading(other);
    let says = match question {
        Question::LocalTonic => {
            format!("the chord of {other} is named both in the current key and in the local key beside it")
        }
        Question::Dominant => {
            format!("it is the other name of {other}: a dominant whose root is silent is both V and vii°")
        }
        Question::ParallelMode => format!("it names the chord of {other} in the parallel key"),
        Question::CommonChord => {
            format!(
                "it names the chord of {other}, common to both keys, in the key that the music turns to next"
            )
        }
    };
    Told::new("another name", says, condition)
}

/// Why a reading of slice `at` is not offered.
pub fn not_offered(why: &NotOffered, reading: &Label, at: usize, music: Music) -> Told {
    let condition = c::of_not_offered(why);
    let told = |short: String, says: String| Told::new(short, says, condition);
    match why {
        NotOffered::TooCostly(reason) => {
            told("much less likely than another".to_string(), reason.trim_end_matches('.').to_string())
        }
        NotOffered::LeftBehind(LeftBehind { key, cadence }) => {
            let (key, cadence) = (words::key(*key), words::key(*cadence));
            told(
                format!("{key} has been left behind"),
                format!(
                    "the music has gone on in {cadence} since its cadence, and neither {key}'s own dominant nor its tonic \
                     shows {key} again"
                ),
            )
        }
        NotOffered::LacksMember(member) => {
            let (place, name) = match member {
                Unheard::Root => (0, "root"),
                Unheard::Seventh => (3, "seventh"),
            };
            let tpc = reading.chord().members().nth(place).unwrap_or(reading.root);
            told(
                format!("its {name}, {}, does not sound", pitch(tpc)),
                format!(
                    "its {name}, {}, has not sounded, and a seventh chord is offered only once it has",
                    pitch(tpc)
                ),
            )
            .naming(sounding(music, at))
            .lacking(vec![tpc])
        }
        NotOffered::Pool(LeftOut::KeyNotInPlay) => {
            let key = words::key(reading.key);
            told(
                format!("{key} is not in force"),
                format!("{key} is no longer in force in the interpretations that go on from it"),
            )
        }
        NotOffered::Pool(LeftOut::NotBorneOut { lacking: Lacking::Bass, .. }) => {
            let bass = pitch(reading.bass());
            told(
                format!("{bass} is not the bass"),
                format!("{bass}, the bass it names, is not heard as the bass"),
            )
            .naming(sounding(music, at))
        }
        NotOffered::Pool(LeftOut::NotBorneOut { lacking: Lacking::Members, .. }) => told(
            "its notes do not all sound".to_string(),
            "the notes that identify its chord have not all sounded".to_string(),
        )
        .naming(sounding(music, at)),
        NotOffered::Pool(LeftOut::LetGo(let_go)) => {
            let gone: Vec<String> = let_go.steps().map(|step| pitch(step.from.1.tpc)).collect();
            told(
                format!("{} has moved on", listed(&gone)),
                format!("{}, and does not come back while the chord lasts", steps_of(let_go, music)),
            )
            .naming(notes_of(let_go, music))
        }
        NotOffered::Pool(LeftOut::KeptOut(stray)) => kept_from_moment(stray, condition, music),
    }
}

/// How a note sounding at the moment keeps a chord from being offered there.
fn kept_from_moment(stray: &Stray, condition: c::Condition, music: Music) -> Told {
    let (note, place) = (pitch(stray.note.tpc), music.place(stray.onset));
    let (short, says) = match stray.why {
        Why::ChordNotSuggested => (
            format!("{note} belongs to another chord"),
            format!(
                "the {note} struck at {place} lies outside it and stays, while fewer than two of the chord's notes sound, so \
                 it is a note of another chord"
            ),
        ),
        Why::FigureNote => (
            format!("{note} is no bass of its own"),
            format!(
                "its bass, the {note} struck at {place}, is only a note of a broken chord, and the chord is offered over the \
                 lowest bass it has had"
            ),
        ),
    };
    Told::new(short, says, condition).naming([struck_at(music, stray.onset, &stray.note)])
}

/// How the root or seventh of a chord moved on: "its E has moved by step to F♯ at m. 25, beat 1".
fn steps_of(let_go: &LetGo, music: Music) -> String {
    let steps = let_go.steps().map(|step| {
        let (from, to) = (pitch(step.from.1.tpc), pitch(step.to.1.tpc));
        format!("its {from} has moved by step to {to} at {}", music.place(step.to.0))
    });
    listed(&steps.collect::<Vec<_>>())
}

fn notes_of(let_go: &LetGo, music: Music) -> Vec<(usize, usize)> {
    let left = let_go.steps().flat_map(|step| [step.from, step.to]);
    left.map(|(slice, note)| struck_at(music, slice, &note)).collect()
}
