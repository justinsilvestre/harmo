//! Why a reading that an interpretation gives a moment is offered, or left out.

use super::{Told, placed};
use crate::explain::trace::keys::chord_from;
use crate::explain::trace::words::{self, Music, listed, pitch, pitch_against};
use harmo::conditions as c;
use harmo::offers::added::rootless::dominant_root;
use harmo::offers::evidence::notes::{BassHeard, Lacking, NotesFound, lowest_before};
use harmo::offers::offer::common_chord::TurnsBy;
use harmo::offers::offer::filter::Unheard;
use harmo::offers::offer::pool::reasons::{LeftOut, Offered};
use harmo::offers::offered::left_behind::{ChordSounding, HowLeft, LeftBehind};
use harmo::offers::offered::reasons::{LetIn, NotOffered, Question};
use harmo::offers::order::against::Reason;
use harmo::offers::order::bare_root::BareRoot;
use harmo::offers::order::cost::{
    CostsMore, Distance, Item, LeftOver, NOTE, StaysOpen, Stretch, What, margin,
};
use harmo::offers::order::goes_on::GoesOn;
use harmo::offers::order::led_to::{Place, Shown};
use harmo::offers::order::real_bass::{self, RealBass};
use harmo::pitch::pitch_class;
use harmo::readers::key_beneath::ShownBy;
use harmo::rules::chord::condition::stray::{Stray, StrayBy, Unsuggested};
use harmo::rules::chord::let_go::LetGo;
use harmo::rules::grounds::HeardNote;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;

/// Why a reading of slice `at` is offered. Where it names a common chord in the key that the music turns to next, the chord by
/// which it turns is given if it is known, and `latest` is the last slice at which its chord begins on a way to it, if known.
pub fn offered(
    why: &LetIn,
    (reading, turns, latest): (&Label, Option<TurnsBy>, Option<usize>),
    at: usize,
    music: Music,
) -> Told {
    match why {
        LetIn::Held(held) => borne_out(held, (reading, latest), music),
        LetIn::Answer { question, reading: other, .. } => {
            answers((*question, turns), (reading, other), c::of_let_in(why), (at, music))
        }
    }
}

/// Why the pool of the moment offers a reading that an interpretation gives.
pub fn borne_out(why: &Offered, (reading, latest): (&Label, Option<usize>), music: Music) -> Told {
    let silent_third = reading.chord().members().nth(1).filter(|_| why.lacks_third(reading.chord()));
    let condition = match silent_third {
        Some(_) => c::WITHOUT_THIRD,
        None => c::of_let_in(&LetIn::Held(*why)),
    };
    let told = |short: &str, says: String| Told::new(short, says, condition);
    match why {
        Offered::BorneOut { bass, notes, .. } => {
            let (short, mut says) = by_bass(*bass, notes, reading, music);
            if let Some(third) = silent_third {
                says += &format!(
                    ". Its third, {}, is silent; the music goes on to the tonic, so the chord is heard as the dominant",
                    pitch(third)
                );
            }
            let first = notes.members.iter().map(HeardNote::slice).min();
            if let Some(latest) = latest.filter(|_| *bass == BassHeard::AtMoment && first < latest) {
                says += &format!(
                    ". In some interpretations the chord begins later than the first of these notes, at {}",
                    music.place(latest)
                );
            }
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
            "the notes settle no reading of this moment, so every reading is offered whose tonic is that of a key the music may be in".to_string(),
        ),
        Offered::InKeyHeld(stray, notes) => told(
            "names the chord stated",
            format!(
                "{} sound, and this names their chord in the key of an interpretation that holds another chord. That chord cannot \
                 be offered, since the {} struck at {} does not belong to it",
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
        BassHeard::Leading => (
            "over the bass that leads it",
            format!(
                "its chord, {members}, goes on, and the {lowest} struck at {at}, still leads as its bass{}",
                lowest_now(notes, reading, music)
            ),
        ),
        BassHeard::UnderFigure => (
            "over the bass its figure rises from",
            format!(
                "its chord, {members}, is broken upwards from the {lowest} struck at {at} after a rest, which stays its bass{}",
                lowest_now(notes, reading, music)
            ),
        ),
        BassHeard::ToCome => {
            let fifth = notes.also.iter().next().map_or(String::new(), |note| {
                format!(", the {} struck at {}", pitch(note.tpc()), music.place(note.slice()))
            });
            (
                "over a root still to come",
                format!(
                    "its chord, {members}, sounds over its fifth{fifth}, and its root, {lowest}, comes into the bass at {at} \
                     before the music leaves the chord"
                ),
            )
        }
        BassHeard::Entering => (
            "over a bass still to come",
            format!(
                "the bass line rests while the upper voices begin its chord, {members}, and comes in under them with {lowest} at {at}, \
                 before the music leaves the chord"
            ),
        ),
        BassHeard::Suspended => (
            "over the note its bass resolves to",
            format!(
                "the bass still holds a note outside its chord, {members}, and goes from it by step to {lowest} at {at}"
            ),
        ),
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

/// Says which note is lowest at the moment, where it isn't the bass that leads the chord. One outside the chord is offered beside it only
/// where it goes on by step to a note of it (`leading_bass`).
fn lowest_now(notes: &NotesFound, reading: &Label, music: Music) -> String {
    let lowest =
        notes.also.iter().next().filter(|note| pitch_class(note.tpc()) != pitch_class(notes.bass.tpc()));
    lowest.map_or(String::new(), |note| {
        let (place, name) = (music.place(note.slice()), pitch(note.tpc()));
        match reading.chord().member_index_enharmonic(note.tpc()) {
            Some(_) => format!(", though the lowest note at {place} is {name}"),
            None => format!(
                ". The lowest note at {place}, {name}, is outside the chord and goes on by step to one of its notes"
            ),
        }
    })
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
        Question::LocalTonic => match answered.tonicized {
            Some(key) => {
                let local = words::key(key);
                format!(
                    "it is the chord of {other}, {} the tonic of {local}. If {local} is heard as a key of its own, the \
                         chord is named in that key",
                    applied_to(answered.chord(), key)
                )
            }
            None => format!(
                "it is the chord of {other}. If {} is heard as no key of its own but as part of {}, the chord is named in {} \
                     instead",
                words::key(answered.key),
                words::key(reading.key),
                words::key(reading.key)
            ),
        },
        Question::Dominant => {
            let root = dominant_root(answered).map_or(String::new(), |root| format!(", {},", pitch(root)));
            format!(
                "it is the other name of {other}. At {} the dominant's root{root} is silent, and a dominant without its root may be \
                 called V or vii°",
                music.place(at)
            )
        }
        Question::LeadsTo(led) => {
            let key = words::key(led.key);
            let from = music.place(led.dominant);
            let heard = match led.struck > led.dominant {
                true => {
                    format!("delayed from {from} by a six-four and heard from {}", music.place(led.struck))
                }
                false => format!("heard from {from}"),
            };
            let arrives = match led.shown {
                Shown::Tonic(at) => {
                    format!("The dominant of {key}, {heard}, goes to its tonic at {}", music.place(at))
                }
                Shown::Submediant(at) => {
                    format!(
                        "The dominant of {key}, {heard}, goes to VI in place of its tonic at {}",
                        music.place(at)
                    )
                }
                Shown::SixFour(at) => {
                    format!(
                        "The dominant of {key}, delayed from {from} by a six-four, arrives at {}",
                        music.place(at)
                    )
                }
                Shown::Measure(at) => {
                    format!("The dominant of {key}, {heard}, fills the measure up to {}", music.place(at))
                }
                Shown::Rest(at) => {
                    format!(
                        "The music comes to rest at {} on the dominant of {key}, {heard}",
                        music.place(at)
                    )
                }
            };
            let place = match led.place {
                Place::Between { before, after } => format!(
                    "The music is heard in {key} at {} and again at {}, and every chord between can be heard in {key}",
                    music.place(before),
                    music.place(after)
                ),
                Place::JustBefore { after } => format!(
                    "The music is heard in {key} from {}, and this is the chord just before",
                    music.place(after)
                ),
            };
            format!("it is the chord of {other}. {arrives}. {place}. So the chord may be named in {key} too")
        }
        Question::AppliedTo(goes) => {
            let key = words::key(goes.goal.key);
            format!(
                "it is the chord of {other}. It goes as a dominant to the chord at {}, which is heard in {key} as {}. So it may be \
                 named in {key} too",
                music.place(goes.at),
                words::reading(&goes.goal)
            )
        }
        Question::ByResolution(goes) => format!(
            "it sounds like {other}, but goes as this chord to the one at {}, {}. How the chord is spelled can't be heard, so it \
             may be named by where it goes",
            music.place(goes.at),
            words::reading(&goes.goal)
        ),
        Question::Prepares(goes) => {
            let (dominant, at) = (words::reading(&goes.goal), music.place(goes.at));
            let prepares = match goes.goal.tonicized.is_some_and(|degree| degree.tonic == reading.root) {
                true => {
                    format!("It goes over the same bass to {dominant} at {at}, as a six-four that delays it")
                }
                false => {
                    let key = words::key(reading.key);
                    format!(
                        "It isn't a chord of the scale of {key}. It goes to {dominant} at {at}, and prepares it"
                    )
                }
            };
            format!("it is the chord of {other}. {prepares}. So it may be named by way of the same degree")
        }
        Question::FromHome(beneath) => {
            let (home, key) = (words::key(beneath.home), words::key(beneath.key));
            let at = beneath.known.map(|at| music.place(at));
            let when =
                |at: Option<String>| at.map_or("at the end of the music".into(), |at| format!("at {at}"));
            let shown = match beneath.shown_by {
                ShownBy::Return => {
                    format!(
                        "{home} was heard before {} and comes back {}",
                        music.place(beneath.left),
                        when(at)
                    )
                }
                ShownBy::Settling => {
                    format!("{home} is the first key in which the music closes, {}", when(at))
                }
                ShownBy::MainKey => {
                    format!("The music opened on the tonic of {home}, and closes in {home} {}", when(at))
                }
            };
            format!(
                "it is the chord of {other}. {shown}, and {key} is the key of its {}. So {home} goes on beneath, and the chord may be \
                 named in it too",
                beneath.degree()
            )
        }
        Question::RealBass(RealBass { bass, from, last, shown }) => {
            let (bass, from, last) = (words::pitch(bass), music.place(from), music.place(last));
            match shown {
                real_bass::ShownBy::Pedal => format!(
                    "the bass is a pedal point under {other}: it sounds under other chords too, at {from} and at {last}. So the \
                     inversion that it makes need not count"
                ),
                real_bass::ShownBy::Register => format!(
                    "the chord of {other} goes on from {from} to {last} while its bass moves through its notes, and {bass} is the lowest of them"
                ),
                real_bass::ShownBy::Held => format!(
                    "{other} is heard over its root, {bass}, at {from}. No lower note of the chord has come in the bass since then, \
                     so it may still be heard over that note"
                ),
                real_bass::ShownBy::MetreAndDuration => format!(
                    "the chord of {other} goes on from {from} to {last} while its bass moves through its notes. Its root, {bass}, is struck on the \
                     strongest beat and sounds longest in the bass"
                ),
            }
        }
        Question::GoesOn(goes_on) => {
            let place = |at| music.place(at);
            let embellishes = |heard: String| {
                format!(
                    "{heard}, and the notes at this moment belong to it or go on by step to its notes. So {other} may only embellish it"
                )
            };
            match goes_on {
                GoesOn::Through { before, after } => {
                    embellishes(format!("it is heard at {} and again at {}", place(before), place(after)))
                }
                GoesOn::FromBeat(beat) => embellishes(format!("it is heard on the beat, at {}", place(beat))),
                GoesOn::InHeldNotes(from) => format!(
                    "it is heard at {}, and its root and another of its notes have been held since then. So {other} may only embellish it",
                    place(from)
                ),
                GoesOn::UnderLine(from) => format!(
                    "it is heard at {}, and since then one line goes on alone. Such a line doesn't state a chord in full, so this chord may \
                     still be heard under it",
                    place(from)
                ),
                GoesOn::WithSeventh(from) => format!(
                    "its triad is heard at {}, and its seventh now sounds alone. So the line may add the seventh to that dominant",
                    place(from)
                ),
                GoesOn::ToCome(at) => format!(
                    "it is heard later in the beat, at {}, and every note of this moment belongs to it. Its notes may come in one after \
                     another, so it may have begun here already",
                    place(at)
                ),
                GoesOn::InSilence(from) => {
                    format!(
                        "it is heard at {}, and nothing sounds now, so it may still be heard",
                        place(from)
                    )
                }
            }
        }
        Question::BareRoot(bare) => {
            let often = "That is often how the tonic or dominant of a key is stated, in a line alone or in octaves, or where a chord is \
                         incomplete";
            match bare {
                BareRoot::Sounds => format!("only its root sounds, or its root and its fifth. {often}"),
                BareRoot::OnBeat(beat) => format!(
                    "only its root sounds at {}, or its root and its fifth. {often}. Every note since then belongs to the chord or goes \
                     on by step to one of its notes",
                    music.place(beat)
                ),
                BareRoot::AfterDominant(at) => format!(
                    "only its root sounds, or its root and its fifth, right after the dominant of its key at {}. {often}",
                    music.place(at)
                ),
                BareRoot::ThirdAfterDominant(at) => format!(
                    "its third comes into the bass without the root, and only notes of the chord have sounded since the dominant of its key at \
                     {}. A listener expects the tonic after the dominant, and hears it here even so",
                    music.place(at)
                ),
            }
        }
        Question::ParallelMode => format!("it is the chord of {other}, named in the parallel key"),
        Question::CommonChord => {
            let key = words::key(reading.key);
            let turns =
                turns.map_or(format!("An interpretation goes on to {key}"), |TurnsBy { chord, at }| {
                    let chord = match chord.key == reading.key {
                        true => words::reading(&chord),
                        false => {
                            let applied = applied_to(chord.chord(), reading.key);
                            format!("{}, {applied} the tonic of {key}", words::reading(&chord))
                        }
                    };
                    format!("An interpretation goes on to {key}: from {} it hears {chord}", music.place(at))
                });
            format!(
                "it is the chord of {other}, and {key} has that chord too. {turns}. So the chord may be named in {key} already"
            )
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
                    "since {} the music has gone on in {cadence}, in which a cadence came before. Up to {} neither {key}'s own \
                     dominant nor its tonic is heard again",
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
                format!("the music is not in {key}"),
                format!(
                    "the interpretations that give it do not take the music to be in {key} {}. The only keys that they hold possible \
                     there are on {}",
                    match *until == at {
                        true => format!("at {}", music.place(at)),
                        false => format!("anywhere from {} to {}", music.place(at), music.place(*until)),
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
            let lasts = match over.0 == over.1 {
                true => format!("at {}, the only place where the chord is heard", music.place(over.0)),
                false => format!("while the chord lasts, {}", music.stretch(*over)),
            };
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
                format!("{}. It does not come back while the chord lasts", steps_of(let_go, music)),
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
        true => format!("another cadence follows, with {}", sounding(tonic)),
        false => format!("{} its tonic", sounding(tonic)),
    };
    let later = later.map_or(String::new(), |(key, at)| {
        format!(". Later a cadence in {} comes at {}", words::key(key), music.place(at))
    });
    format!(
        "a cadence in {other} arrives with {}{before}. The music then goes on in {other}: {} state its dominant, {}, and \
         {tonic}{later}. From there up to {} neither {key}'s own dominant nor its tonic is heard again, so {key} is left behind",
        sounding(&cadence.tonic),
        sounding(dominant),
        words::chord(dominant.chord),
        music.place(*until),
    )
}

/// Says how much more speaks against a reading than against the cheapest, and all that speaks against each.
fn costs_more(costs: &CostsMore, reading: &Label, music: Music) -> String {
    let CostsMore { against, against_cheapest, cheapest_waived, cheapest, .. } = costs;
    let list = |of: &[Item], label: &Label| match of {
        [] => "nothing".to_string(),
        of => of.iter().map(|item| speaks_against(item, label, music)).collect::<Vec<_>>().join("; "),
    };
    // The points are told rounded, and so is their difference, so that a reader can add them up.
    let points = |of: &[Item]| of.iter().map(|item| (item.amount * 10.0).round() / 10.0).sum::<f64>();
    let (all, others) = (points(against), points(against_cheapest));
    let (this, other) = (words::reading(reading), words::reading(cheapest));
    let on_beat = against.iter().chain(against_cheapest).find_map(|item| match item.what {
        What::OnBeat { within, .. } => Some(within),
        _ => None,
    });
    let is_spanned = |item: &Item| matches!(item.what, What::OverSpan { .. });
    let twice = match (on_beat, against.iter().chain(against_cheapest).any(is_spanned)) {
        (Some(within), true) => format!(
            " A chord is judged {}, and again over the stretch that suits it best, from part of a beat to a bar, so a note may count \
             in both. Over the stretch it counts each time it is struck, and once if it is held as the stretch begins.",
            up_to(within, music)
        ),
        _ => String::new(),
    };
    let mut says = format!(
        "in the count that decides what is offered, it has {all:.1} points against it, {:.1} more than {other}, which has the fewest. \
         From {:.1} more on, as much as a change of key counts, a reading is not offered. (The order of the list goes by another \
         count.) A note left unexplained counts {:.1}.{twice} Against {this}: {}. Against {other}: {}",
        all - others,
        margin(),
        NOTE.ln(),
        list(against, reading),
        list(against_cheapest, cheapest),
    );
    if let Some(open) = cheapest_waived.filter(|_| cheapest.key == reading.key) {
        let key = words::key(cheapest.key);
        let why = match open {
            StaysOpen::MainKey => "it is the key that best fits how the piece opens",
            StaysOpen::LastClose => "the music last closed in it",
            StaysOpen::GoesOnBeneath => "the music left it and comes back to it, so it goes on beneath",
            StaysOpen::ParallelMajor => "it is the parallel major of the key that suits the music best",
        };
        says += &format!(
            ". {key} does not count against {other}, since {why}. Such a key counts only against other chords"
        );
    }
    says
}

/// Names a stretch up to where the music next changes, so that what comes within a beat after it is not taken for part of it:
/// "from m. 11, beat 3 up to the second half of beat 3 in m. 11".
fn up_to((from, to): (usize, usize), music: Music) -> String {
    match to + 1 < music.slices.len() {
        true => format!("from {} up to {}", music.place(from), music.place(to + 1)),
        false => format!("from {} to the end", music.place(from)),
    }
}

/// The notes named by one thing that speaks against a reading.
fn notes_against(item: &Item) -> &[HeardNote] {
    match &item.what {
        What::OnBeat { notes, .. } => notes,
        What::OverSpan { left, .. } => &left.outside,
        What::Key { .. } | What::Steps(..) => &[],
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
        What::OverSpan { within, left, best, .. } => {
            let notes =
                |count: usize| if count == 1 { "one note".to_string() } else { format!("{count} notes") };
            let total = match best {
                None => String::new(),
                Some((best, its)) => {
                    let count = left.count() - its.count();
                    format!(
                        ". That makes {}. But even {}, which does best there, has {} against it: {}. So only {} {}",
                        notes(left.count()),
                        words::chord(best.chord()),
                        notes(its.count()),
                        left_over(its),
                        if count == 1 { "one".to_string() } else { count.to_string() },
                        does(count, "counts", "count")
                    )
                }
            };
            format!(
                "over the stretch that suits its chord best, {}, {}{total}",
                up_to(*within, music),
                left_over(left)
            )
        }
        What::Key { likeliest, over } => {
            let heard = match over {
                Stretch::Passage => "the whole passage heard",
                Stretch::Around => "the music just around the moment",
            };
            format!("{} suits {heard} less well than {}", words::key(reading.key), words::key(*likeliest))
        }
        What::Steps(steps, distance) => far((*steps, *distance), reading),
    };
    format!("{says} ({amount:.1})")
}

/// Says what a chord leaves unexplained: "C (twice) and D lie outside its chord and its E does not sound".
fn left_over(LeftOver { outside, missing, stand_ins }: &LeftOver) -> String {
    let verb =
        |count: usize, one: &str, more: &str| if count == 1 { one.to_string() } else { more.to_string() };
    let mut names: Vec<(String, usize)> = Vec::new();
    for name in outside.iter().map(|note| pitch(note.tpc())) {
        match names.iter_mut().find(|(other, _)| *other == name) {
            Some((_, times)) => *times += 1,
            None => names.push((name, 1)),
        }
    }
    let mut said = Vec::new();
    if !names.is_empty() {
        let named = names.iter().map(|(name, times)| match times {
            1 => name.clone(),
            2 => format!("{name} (twice)"),
            times => format!("{name} ({times} times)"),
        });
        let named: Vec<String> = named.collect();
        said.push(format!("{} {} outside its chord", listed(&named), verb(names.len(), "lies", "lie")));
    }
    if !missing.is_empty() {
        let names: Vec<String> = missing.iter().copied().map(pitch).collect();
        said.push(format!("its {} {} not sound", listed(&names), verb(names.len(), "does", "do")));
    }
    let mut counted: Vec<String> = Vec::new();
    for (note, member) in stand_ins {
        let one = format!("{} counts as the {} that it moves to", pitch(*note), pitch(*member));
        if !counted.contains(&one) {
            counted.push(one);
        }
    }
    let counted = if counted.is_empty() { String::new() } else { format!(" ({})", listed(&counted)) };
    format!("{}{counted}", said.join(" and "))
}

/// Says what a chord applied to the tonic of another key is there: "the dominant of".
fn applied_to(chord: Chord, goal: Key) -> &'static str {
    match chord.root - goal.tonic {
        1 => "the dominant of",
        5 => "the leading-tone chord of",
        _ => "a chord applied to",
    }
}

/// By what a chord is less close to its key than the tonic triad.
fn far((steps, distance): (u32, Distance), reading: &Label) -> String {
    let (key, chord) = (words::key(reading.key), words::chord(reading.chord()));
    match distance {
        Distance::Tonic => format!("{chord} is the tonic triad of {key}"),
        Distance::Pulling(leading) => format!(
            "{chord} is not the tonic triad of {key}, though its leading tone, {}, points there",
            pitch(leading)
        ),
        Distance::Neutral => {
            format!(
                "{chord} is in {key}, but lacks the leading tone and so points to the tonic less than the dominant does"
            )
        }
        Distance::Settled(leading) => format!(
            "{chord} is in {key}, but has the leading tone, {}, only as its fifth, where it hardly points to the tonic",
            pitch(leading)
        ),
        Distance::Applied(applied_key) => {
            let goal = applied_key;
            let mode = if goal.mode == Mode::Minor { Quality::Minor } else { Quality::Major };
            let goal = words::chord(Chord::new(goal.tonic, mode));
            // The farthest that a chord of the key can lie is four steps.
            let far = match steps {
                0..=4 => "and so is one step further from that tonic".to_string(),
                _ => format!("and {goal} is itself not in that key"),
            };
            let applied = applied_to(reading.chord(), applied_key);
            format!("{chord} is {applied} {goal}, not of the tonic of {key}, {far}")
        }
        Distance::Foreign => {
            let outside = reading.chord().members().filter(|&note| !reading.key.is_scale_tone(note));
            let outside: Vec<String> = outside.map(|note| pitch_against(note, reading.key)).collect();
            match outside.is_empty() {
                true => format!("{chord} is no chord on a degree of {key}"),
                false => format!("{chord} has {}, outside the scale of {key}", listed(&outside)),
            }
        }
    }
}

/// How a note sounding at the moment keeps a chord from being offered there.
fn kept_from_moment(stray: &Stray, condition: c::Condition, music: Music) -> Told {
    let (note, place) = (pitch(stray.note.tpc()), music.place(stray.note.slice()));
    let (short, says) = match &stray.by {
        StrayBy::ChordNotSuggested(Unsuggested { member, next, .. }) => {
            let member =
                member.map_or("no note".to_string(), |member| format!("only {}", pitch(member.tpc())));
            let next = next.map_or(" without going on to another note".to_string(), |next| {
                let place = music.place(next.slice());
                match next.tpc() == stray.note.tpc() {
                    true => format!(" until it is struck again at {place}"),
                    false => format!(" until its voice goes on to {} at {place}", pitch(next.tpc())),
                }
            });
            (
                format!("{note} belongs to another chord"),
                format!(
                    "the {note} struck at {place} lies outside it and stays{next}. As it is struck, {member} of this chord sounds with \
                     it, so it is heard as a note of another chord"
                ),
            )
        }
        StrayBy::FigureNote { lowest } => (
            format!("{note} is no bass of its own"),
            format!(
                "its bass, the {note} struck at {place}, is only one note of a broken chord. That chord is offered over the lowest \
                 bass it has had, {} at {}",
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
