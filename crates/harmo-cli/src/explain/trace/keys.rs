//! How the trace says what brought a key in, settled it or confirmed it, and how it stands for a reading. All it says of a
//! key comes from the account of the interpretations that lead to the reading (`harmo::engine::key::account`): the events
//! that the steps of the search decided, with the notes they found. A note is said to sound only where the step found it,
//! and a chord is said to be heard, with the notes of it that sound.

use super::words::{self, Music, listed, pitch_against};
use harmo::account::ChordAccount;
use harmo::conditions::{self as c, Condition};
use harmo::engine::key::account::{By, Differs, KeyAccounts, KeyEvent, KeyStanding, Stands};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::search::listener::keys::NamedIn;
use harmo::memory::key::play::change::SettledBy;
use harmo::pitch::Tpc;
use harmo::rules::grounds::{ChordHeld, HeardNote};
use harmo::rules::key::given_up::{Left, StatedChord};
use harmo::rules::key::in_play::{GoesOn, RaisedSixth, Signed};
use harmo::rules::key::mode::mode_heard_last;
use harmo::rules::key::sign::accidental_ahead;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;

/// How the key of a reading stands in most of the interpretations that give the moment the reading, as a sentence without its
/// source, with its condition; nothing where they name the chord in another key, and this one is not in play in them. `what`
/// names the reading.
pub fn key_told(
    account: &ChordAccount,
    (accounts, what): (&KeyAccounts, &str),
    music: Music,
) -> Result<Option<(String, Condition)>, Differs> {
    let key = account.reading.key;
    let standings = accounts.of(&account.given, key.tonic)?;
    let slice = account.given.iter().map(|&id| accounts.slice_of(id)).max().unwrap_or(0);
    // An interpretation that names its chord in another key holds no reason for naming it in this one.
    let names_it = |&id: &KeyHypothesisId| accounts.layers().segment(id).label().key == key;
    if standings.iter().all(|standing| standing.stands.is_none()) && !account.given.iter().any(names_it) {
        return Ok(None);
    }
    Ok(key_stands(key, &standings, (what, slice), music))
}

fn key_stands(
    key: Key,
    standings: &[KeyStanding],
    (what, slice): (&str, usize),
    music: Music,
) -> Option<(String, Condition)> {
    let kind = |standing: &KeyStanding| standing.stands.map(|(_, stands)| stands);
    let count = |of: Option<Stands>| {
        standings.iter().filter(|s| kind(s) == of).map(|standing| standing.count).sum::<usize>()
    };
    let kinds = [Some(Stands::Established), Some(Stands::Opening), Some(Stands::Local), None];
    let most = kinds.into_iter().rev().max_by_key(|&kind| count(kind)).filter(|&kind| count(kind) > 0)?;
    let of_most: Vec<&KeyStanding> = standings.iter().filter(|standing| kind(standing) == most).collect();
    let is_own = |standing: &&&KeyStanding| standing.stands.is_some_and(|(stands, _)| stands == key);
    let standing = of_most.iter().find(is_own).or(of_most.first())?;
    let same_held: Vec<&KeyStanding> =
        of_most.iter().copied().filter(|other| other.established == standing.established).collect();
    let (clause, condition) = match standing.stands {
        Some((in_force, stands)) => {
            let ways = Ways::of(&same_held)?;
            let mode = other_mode(key, (in_force, slice), music);
            stands_clause((key, in_force), (stands, standing.established), &ways, (mode, music))
        }
        None => not_in_force(key, standing, music),
    };
    let all = standings.iter().map(|standing| standing.count).sum::<usize>();
    let whose = if count(most) == all { "In" } else { "In some of" };
    Some((format!("{whose} the interpretations that give {what}, {clause}"), condition))
}

/// The latest events by which a key came to stand as it does, over the ways to some interpretations: the one told, and what
/// the others are.
struct Ways<'a> {
    told: &'a KeyEvent,
    /// The other chords in which the same event was heard, by the same notes.
    other_chords: Vec<Chord>,
    /// Whether another event brought the key to stand so at the same place, by other notes or beside another key.
    has_others: bool,
    /// Whether on another way the key stood so before the event.
    stood_before: bool,
}

impl<'a> Ways<'a> {
    fn of(standings: &[&'a KeyStanding]) -> Option<Ways<'a>> {
        let events = || standings.iter().flat_map(|standing| standing.latest.events.iter());
        let told = events().max_by_key(|event| (event.at, event.heard.map(|heard| heard.start)))?;
        let is_same = |event: &&KeyEvent| {
            (event.at, event.key, event.held) == (told.at, told.key, told.held)
                && std::mem::discriminant(&event.by) == std::mem::discriminant(&told.by)
                && notes_of(event) == notes_of(told)
        };
        let mut other_chords: Vec<Chord> = Vec::new();
        for heard in events().filter(is_same).filter_map(|event| event.heard) {
            let is_told = told.heard.is_some_and(|told| told.chord == heard.chord);
            if !is_told && !other_chords.contains(&heard.chord) {
                other_chords.push(heard.chord);
            }
        }
        let has_others = events().any(|event| event.at == told.at && !is_same(&event));
        let stood_before = standings.iter().any(|standing| standing.latest.stood_before)
            || events().any(|event| event.at < told.at);
        Some(Ways { told, other_chords, has_others, stood_before })
    }

    /// Says in which other chords the event was heard, and that the key was in play before on other ways: "; other
    /// interpretations that lead to this reading hear the A major triad there, and some had the key in play before".
    fn rest(&self) -> String {
        let mut said = Vec::new();
        if !self.other_chords.is_empty() {
            let mut names: Vec<String> =
                self.other_chords.iter().take(3).map(|&chord| words::chord(chord)).collect();
            match self.other_chords.len().saturating_sub(3) {
                0 => {}
                1 => names.push("another chord".to_string()),
                more => names.push(format!("{more} other chords")),
            }
            said.push(format!("others hear {} there", words::listed_or(&names)));
        }
        if self.has_others {
            said.push("some come to the key there in another way".to_string());
        }
        if self.stood_before {
            said.push(match self.told.by {
                By::Sign(..) => "some had the key in play already".to_string(),
                _ => "some held the key already".to_string(),
            });
        }
        match said.is_empty() {
            true => String::new(),
            false => format!("; of these interpretations, {}", listed(&said)),
        }
    }
}

/// Says that the key which an event brought in is held in the other mode now: "; since then the key is held as D minor".
fn turned(event: &KeyEvent, in_force: Key) -> String {
    match event.key.mode == in_force.mode {
        true => String::new(),
        false => format!("; since then the key is held as {}", words::key(in_force)),
    }
}

/// The notes that an event was made from.
fn notes_of(event: &KeyEvent) -> Vec<HeardNote> {
    match &event.by {
        By::Sign(signed, _) => signed.notes(),
        By::TookOver { stated, .. } => stated.notes.iter().collect(),
        By::Confirmed { cadence } => notes_of(cadence),
        By::Start | By::Settled { .. } | By::SettledAsOpeningTonic | By::Cadence(_) => Vec::new(),
    }
}

/// How `key` stands where the key on its tonic is in force, by the event told.
fn stands_clause(
    (key, in_force): (Key, Key),
    (stands, established): (Stands, Key),
    ways: &Ways,
    (mode, music): (String, Music),
) -> (String, Condition) {
    let name = words::key(key);
    let (how, condition) = came(ways.told, music);
    let rest = format!("{}{}", turned(ways.told, in_force), ways.rest());
    match stands {
        Stands::Opening if in_force != key => {
            let clause = format!(
                "{name} is the other mode of {}, one of the possible keys from the start",
                words::key(in_force)
            );
            (clause, c::PARALLEL_MODE)
        }
        Stands::Opening => {
            let clause = format!(
                "{name} is one of the possible keys from the start, those whose scale holds every note so far, or \
                 whose tonic opened the music"
            );
            (clause, c::OPENING_READING)
        }
        Stands::Established => {
            let settled = matches!(ways.told.by, By::Settled { .. } | By::SettledAsOpeningTonic);
            let the = if settled { "the key" } else { "the current key" };
            (format!("{name} is {the}: {how}{mode}{rest}"), condition)
        }
        Stands::Local => {
            let held = words::key(established);
            (
                format!("{name} is also possible here, as a local key beside {held}: {how}{mode}{rest}"),
                condition,
            )
        }
    }
}

/// Why a chord is named in a key that is not in force, as the search decided it.
fn not_in_force(key: Key, named: &KeyStanding, music: Music) -> (String, Condition) {
    let (name, held) = (words::key(key), words::key(named.established));
    let (why, slice) = named.named;
    match why {
        NamedIn::OpeningScale | NamedIn::Opening => {
            let clause = format!(
                "no sign has settled the key yet, and {name}'s scale holds every note so far, so the chord may be named in it"
            );
            (clause, c::OPENING_READING)
        }
        NamedIn::SignAhead => {
            let ahead =
                accidental_ahead(named.established, key, music.slices, slice).map_or(String::new(), |note| {
                    format!(
                        ", but {}, a note of {name} foreign to {held}, sounds at {}",
                        pitch_against(note.tpc(), named.established),
                        music.place(note.slice())
                    )
                });
            let clause = format!(
                "{name} has not been brought in yet beside {held}{ahead}, so the chord, which both keys have, may \
                 be named in it before its sign"
            );
            (clause, c::PIVOT_UNBORNE)
        }
        NamedIn::NoneInPlay => {
            let clause = format!(
                "{name} is not in force, but neither is any key in which an interpretation names its chord here, so \
                 none is ruled out for that"
            );
            (clause, c::KEY_NOT_IN_PLAY)
        }
        NamedIn::InPlayBefore => {
            let clause = format!("{name} was in force until this chord began");
            (clause, c::KEY_NOT_IN_PLAY)
        }
        NamedIn::InPlay | NamedIn::BroughtIn => {
            let clause = format!("{name} was in force as the chord was named in it, and is not any longer");
            (clause, c::KEY_NOT_IN_PLAY)
        }
    }
}

/// Says why a chord may be named in `key` where the key in force on its tonic, `in_force`, is in the other mode; nothing where
/// it is in the same one.
fn other_mode(key: Key, (in_force, slice): (Key, usize), music: Music) -> String {
    if in_force.mode == key.mode {
        return String::new();
    }
    let third = if key.mode == Mode::Major { key.tonic + 4 } else { key.tonic - 3 };
    let heard = mode_heard_last(key.tonic, music.slices, slice) == Some(key.mode);
    let because = match heard {
        true => format!(", since {}, the third of that mode, was heard last", pitch_against(third, in_force)),
        false => String::new(),
    };
    format!(
        "; while {} is in force, a chord may be named in {} too{because}",
        words::key(in_force),
        words::key(key)
    )
}

/// Says how a key came to stand as it does, by one event, with the condition behind it: "the C minor triad heard at m. 8, beat 2
/// follows the G major triad heard at m. 8, beat 1, its dominant, which settled the key".
pub fn came(event: &KeyEvent, music: Music) -> (String, Condition) {
    let condition = c::of_key_event(event);
    let clause = match &event.by {
        By::Start => "it is possible from the start".to_string(),
        By::Sign(signed, dominant) => signs(event, (signed, *dominant), music),
        By::Settled { by, dominant, .. } => {
            let cadence = match by {
                SettledBy::TonicAfterDominant(_) => "",
                SettledBy::CadenceInLocal(_) | SettledBy::Cadence(_) => ", heard as a cadence",
            };
            format!("{}{cadence}, which settled the key", follows(event, *dominant, music))
        }
        By::SettledAsOpeningTonic => format!(
            "a dominant and its goal, both also chords of this key, on whose tonic the music opened, settled it at {}",
            music.place(event.at)
        ),
        By::Cadence(dominant) => format!("{}, heard as a cadence", follows(event, *dominant, music)),
        By::Confirmed { cadence } => format!(
            "{}, and a new group begins at {}, which confirmed the key in place of {}",
            came(cadence, music).0,
            music.place(event.at),
            words::key(event.held)
        ),
        By::TookOver { why, stated } => took_over(event, (*why, stated), music),
    };
    (clause, condition)
}

/// Says of a minor key that a sign reads, where it is not the key held, that it was a local key then.
fn then_possible(minor: Key, held: Key) -> &'static str {
    if minor == held { "" } else { ", a key then possible too" }
}

/// Says by which chord the music left the key held for another.
fn took_over(event: &KeyEvent, (why, by): (Left, &StatedChord), music: Music) -> String {
    let (name, before) = (words::key(event.key), words::key(event.held));
    let sound: Vec<String> = by.notes.iter().map(|note| pitch_against(note.tpc(), event.held)).collect();
    let state = format!(
        "at {}, {} sound, which state {}, a chord that {name} has and {before} lacks",
        music.place(event.at),
        listed(&sound),
        words::chord(by.chord)
    );
    match why {
        Left::Cadence(arrived) => format!(
            "{state}, after a cadence in {name} heard at {}, so {before} is given up",
            music.place(arrived as usize)
        ),
        Left::OpeningTonic => format!("{state} and a dominant of {name}, so {before} is given up"),
    }
}

/// Says how a sign brought a key in, by what its test found: "E♮ at m. 12, beat 2 lies outside B♭ major, heard as part of V7/V
/// in B♭ major (C–E–G–B♭) heard at m. 12, beat 1, which points to F major".
fn signs(event: &KeyEvent, (signed, dominant): (&Signed, Option<ChordHeld>), music: Music) -> String {
    let (name, held) = (words::key(event.key), words::key(event.held));
    if let Signed::Subtonic(RaisedSixth::Rises { raised, to }) = signed {
        let minor = Key::new(event.key.tonic + 2, Mode::Minor);
        let also = then_possible(minor, event.held);
        return format!(
            "{} at {} rises to {} at {} in one voice; it is the raised sixth of {}{also}, but also the leading tone of {name}",
            pitch_against(raised.tpc(), minor),
            music.place(raised.slice()),
            words::pitch(to.tpc()),
            music.place(to.slice()),
            words::key(minor)
        );
    }
    let Some(heard) = event.heard else { return String::new() };
    let chord = chord_from(heard, event.at, music);
    let outside_held = outside(&signed.notes(), event.held, music);
    match signed {
        Signed::Applied(notes) => {
            let figure =
                words::reading(&Label::new(event.held, Some(event.key), heard.chord, heard.chord.root));
            let sound = which_sound(heard, event.at, music);
            let notes_of = words::notes_of(heard.chord);
            let figure = format!("{figure} ({notes_of}{sound}) {}", span(heard, event.at, music));
            // The rule reads the notes up to a half note ahead, so it may find some after the time told.
            let (later, by_then): (Vec<HeardNote>, Vec<HeardNote>) =
                notes.iter().partition(|note| note.slice() > event.at);
            let later = outside(&later, event.held, music)
                .map_or(String::new(), |later| format!("; after that, of the chord's notes, {later}"));
            match outside(&by_then, event.held, music) {
                Some(outside) => {
                    format!("{outside}, heard as part of {figure}, which points to {name}{later}")
                }
                None => format!("the notes are heard as {figure}, which points to {name}{later}"),
            }
        }
        Signed::TonicAfterDominant(_) | Signed::Return(GoesOn::TonicAfterDominant(_)) => {
            let before = if matches!(signed, Signed::Return(_)) { "was held before, and " } else { "" };
            let before = if before.is_empty() { String::new() } else { format!("{name} {before}") };
            format!("{before}{}", follows(event, dominant, music))
        }
        Signed::TonicSixFour { leading_tone, .. } => format!(
            "{chord} is heard as {name}'s tonic six-four, over {}, and {} comes over that bass at {}",
            words::pitch(event.key.tonic + 1),
            pitch_against(leading_tone.tpc(), event.held),
            music.place(leading_tone.slice())
        ),
        Signed::Direct(_) => match outside_held {
            Some(outside) => format!("{chord}, {name}'s tonic, begins a phrase; {outside}"),
            None => format!("{chord}, {name}'s tonic, begins a phrase"),
        },
        Signed::Subtonic(RaisedSixth::Rises { .. }) => String::new(),
        Signed::Subtonic(RaisedSixth::InSubdominant(_)) => {
            let minor = Key::new(event.key.tonic + 2, Mode::Minor);
            format!(
                "{}; that chord's third, {}, is the raised sixth of {}{}, but also the leading tone of {name}",
                follows(event, dominant, music),
                pitch_against(event.key.tonic + 5, minor),
                words::key(minor),
                then_possible(minor, event.held)
            )
        }
        Signed::AugmentedSixth(_) => {
            let leads =
                format!("{chord} is an augmented sixth chord, whose usual goal is the dominant of {name}");
            outside_held.map_or(leads.clone(), |outside| format!("{leads}; {outside}"))
        }
        Signed::Return(GoesOn::OwnChord(_)) => {
            let own = format!("{name} was held before, and {chord} is a chord of it and not of {held}");
            outside_held.map_or(own.clone(), |outside| format!("{own}; {outside}"))
        }
    }
}

/// Says that a key's tonic follows its dominant: "the C minor triad heard at m. 8, beat 2 follows the G major triad from m. 8, beat
/// 1, its dominant".
fn follows(event: &KeyEvent, dominant: Option<ChordHeld>, music: Music) -> String {
    let tonic = event.heard.map_or(String::new(), |heard| chord_from(heard, event.at, music));
    let Some(before) = dominant else { return format!("{tonic} follows a dominant of it") };
    let relation = match before.chord.quality {
        Quality::Major | Quality::DominantSeventh => "its dominant",
        _ => "the chord on its leading tone",
    };
    let until = event.heard.map_or(event.at, |heard| heard.start.saturating_sub(1));
    format!("{tonic} follows {}, {relation}", chord_from(before, until, music))
}

/// Says that the notes found lie outside a key, each with where it was found: "E♮ at m. 37, beat 1 and G♯ at m. 37, beat 2 lie
/// outside C minor".
pub fn outside(notes: &[HeardNote], held: Key, music: Music) -> Option<String> {
    let mut said: Vec<(String, String)> = Vec::new();
    for note in notes {
        let (name, place) = (pitch_against(note.tpc(), held), music.place(note.slice()));
        match said.iter_mut().find(|(_, at)| *at == place) {
            Some((names, _)) => *names = format!("{names} and {name}"),
            None => said.push((name, place)),
        }
    }
    let lie = if notes.len() == 1 { "lies" } else { "lie" };
    let said: Vec<String> = said.into_iter().map(|(names, place)| format!("{names} at {place}")).collect();
    (!said.is_empty()).then(|| format!("{} {lie} outside {}", listed(&said), words::key(held)))
}

/// Names a chord with the span over which it was heard, up to slice `until`, and, where not all its notes sound in that
/// time, which do: "the G major triad heard from m. 7, beat 4 to m. 8, beat 1 (of its notes only G and D sound in that time)".
pub fn chord_from(held: ChordHeld, until: usize, music: Music) -> String {
    let sound = which_sound(held, until, music);
    let sound = sound.strip_prefix(", ").map_or(String::new(), |sound| format!(" ({sound})"));
    format!("{} heard {}{sound}", words::chord(held.chord), span(held, until, music))
}

/// Names the span over which a chord was heard: "at m. 8, beat 1", or "from m. 7, beat 4 to m. 8, beat 1".
fn span(held: ChordHeld, until: usize, music: Music) -> String {
    match until <= held.start {
        true => format!("at {}", music.place(held.start)),
        false => format!("from {} to {}", music.place(held.start), music.place(until)),
    }
}

/// Says which of a chord's notes sound over the span in which it was heard, up to slice `until`, where not all do: ", of its
/// notes only G and D sound there", or "in that time" where the span is longer than a slice.
pub fn which_sound(held: ChordHeld, until: usize, music: Music) -> String {
    let sounding = sounding(held.chord, (held.start, until), music);
    let names: Vec<String> = sounding.iter().copied().map(words::pitch).collect();
    let when = if until <= held.start { "there" } else { "in that time" };
    match names.len() {
        n if n == held.chord.members().count() => String::new(),
        0 => format!(", none of its notes sounds {when}"),
        1 => format!(", of its notes only {} sounds {when}", names[0]),
        _ => format!(", of its notes only {} sound {when}", listed(&names)),
    }
}

/// The members of a chord that sound over the slices given, the last included.
fn sounding(chord: Chord, (from, until): (usize, usize), music: Music) -> Vec<Tpc> {
    let slices = &music.slices[from..=until.clamp(from, music.slices.len() - 1)];
    let sounds = |member: &Tpc| slices.iter().any(|slice| slice.notes.iter().any(|note| note.tpc == *member));
    chord.members().filter(sounds).collect()
}
