//! How the trace says what brought a key in, settled it or confirmed it, and how it stands for a reading. All it says of a
//! key comes from the account of the interpretations that lead to the reading (`harmo::engine::key::account`): the events
//! that the steps of the search decided, with the notes they found. A note is said to sound only where the step found it,
//! and a chord is said to be heard, with the notes of it that sound.

use super::words::{self, Music, listed, pitch_against};
use harmo::account::ChordAccount;
use harmo::conditions::{self as c, Condition};
use harmo::engine::key::account::{By, Differs, KeyAccounts, KeyEvent, KeyStanding, KeyTurn, Stands};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::search::listener::keys::NamedIn;
use harmo::memory::key::play::change::SettledBy;
use harmo::pitch::Tpc;
use harmo::rules::grounds::{ChordHeld, HeardNote};
use harmo::rules::key::given_up::{Left, StatedChord};
use harmo::rules::key::in_play::{GoesOn, RaisedSixth, Signed};
use harmo::rules::key::mode::{mode_taken_over, third_heard_last};
use harmo::rules::key::opening::{note_outside_so_far, opening_tonic, raised_degrees_so_far};
use harmo::rules::key::sign::accidental_ahead;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;

/// How the key of a reading stands in most of the interpretations that give the moment the reading, with its source, and then in
/// the others; nothing where they name the chord in another key, and this one is not in play in them. `what`
/// names the reading.
pub fn key_told(
    account: &ChordAccount,
    (accounts, what): (&KeyAccounts, &str),
    music: Music,
) -> Result<Option<String>, Differs> {
    let key = account.reading.key;
    let standings = accounts.of(&account.given, key.tonic)?;
    let slice = account.given.iter().map(|&id| accounts.slice_of(id)).max().unwrap_or(0);
    // An interpretation that names its chord in another key holds no reason for naming it in this one.
    let names_it = |&id: &KeyHypothesisId| accounts.layers().segment(id).label().key == key;
    if standings.iter().all(|standing| standing.stands.is_none()) && !account.given.iter().any(names_it) {
        return Ok(None);
    }
    Ok(key_stands(&account.reading, &standings, (what, slice), music))
}

fn key_stands(
    reading: &Label,
    standings: &[KeyStanding],
    (what, slice): (&str, usize),
    music: Music,
) -> Option<String> {
    let key = reading.key;
    let kind = |standing: &KeyStanding| standing.stands.map(|(_, stands)| stands);
    let count = |of: Option<Stands>| {
        standings.iter().filter(|s| kind(s) == of).map(|standing| standing.count).sum::<usize>()
    };
    let kinds = [Some(Stands::Established), Some(Stands::Opening), Some(Stands::Local), None];
    let most = kinds.into_iter().rev().max_by_key(|&kind| count(kind)).filter(|&kind| count(kind) > 0)?;
    let of_most: Vec<&KeyStanding> = standings.iter().filter(|standing| kind(standing) == most).collect();
    let is_own = |standing: &&&KeyStanding| standing.stands.is_some_and(|(stands, _)| stands == key);
    let standing = of_most.iter().find(is_own).or(of_most.first())?;
    let is_told =
        |other: &KeyStanding| (other.established, other.stands) == (standing.established, standing.stands);
    let Said { how, condition, more } = match standing.stands {
        Some((in_force, stands)) => {
            let ways = Ways::of(standing)?;
            let mode = other_mode(key, (in_force, slice), standing, music);
            stands_clause(in_force, (stands, standing.established), &ways, (mode, slice, music))
        }
        None => {
            let (how, condition) = not_in_force(reading, standing, music);
            Said { how, condition, more: vec![] }
        }
    };
    let is_let_through =
        |standing: &KeyStanding| standing.named.0 == NamedIn::NoneInPlay && standing.names == key;
    let said_so = is_let_through(standing) && (standing.stands.is_none() || !more.is_empty());
    // Those that differ only in the key held are told together.
    let mut others: Vec<Brief> = Vec::new();
    for other in standings.iter().filter(|other| !is_told(other)) {
        let brief = stands_briefly(key, other, said_so && is_let_through(other), (slice, music));
        match others.iter_mut().find(|same| (&same.before, &same.after) == (&brief.before, &brief.after)) {
            Some(same) => same
                .held
                .extend(brief.held.into_iter().filter(|held| !same.held.contains(held)).collect::<Vec<_>>()),
            None => others.push(brief),
        }
    }
    let whose = if others.is_empty() { "In" } else { "In some of" };
    let first = format!("{whose} the interpretations that give {what}, {how} {}", words::cited(&condition));
    let others = others
        .iter()
        .map(|Brief { before, held, after }| format!("In others, {before}{}{after}", words::listed_or(held)));
    let said = std::iter::once(first).chain(more.iter().map(|said| words::capitalized(said))).chain(others);
    Some(said.collect::<Vec<_>>().join(". ") + ".")
}

/// How a key stands, by one event, with the condition behind it, and what else there is to say, a sentence each.
struct Said {
    how: String,
    condition: Condition,
    more: Vec<String>,
}

/// A sentence that tells how a key stands beside a key held, in two parts around the names of the keys held.
struct Brief {
    before: String,
    held: Vec<String>,
    after: String,
}

/// Says in a few words how the key on the tonic of `key` stands: "E major is possible beside A major", and where it is no key
/// that the music may be in, why the chord is still named in it. `said` tells that it is let through for the reason already
/// said of others.
fn stands_briefly(key: Key, standing: &KeyStanding, said: bool, (slice, music): (usize, Music)) -> Brief {
    let mode = |in_force: Key| match other_mode(key, (in_force, slice), standing, music) {
        Some(_) if said => format!(". There the chord is named in {} for the same reason", words::key(key)),
        Some(mode) => format!(". There {mode}"),
        None => String::new(),
    };
    let held = vec![words::key(standing.established)];
    let alone = |said: String| Brief { before: said, held: vec![], after: String::new() };
    let (name, place) = (words::key(key), music.place(standing.named.1));
    let why = match (standing.stands, standing.named.0) {
        (Some((in_force, Stands::Established)), _) => {
            return alone(format!("{} is the key{}", words::key(in_force), mode(in_force)));
        }
        (Some((in_force, Stands::Opening)), _) => {
            let from_start = format!("{} is one of the keys possible from the start", words::key(in_force));
            return alone(format!("{from_start}{}", mode(in_force)));
        }
        (Some((in_force, Stands::Local)), _) => {
            let before = format!("{} is possible beside ", words::key(in_force));
            return Brief { before, held, after: format!(", the key{}", mode(in_force)) };
        }
        _ if standing.names != key => {
            format!(
                " is the key, and the chord is named in {}, but {name} has it too",
                words::key(standing.names)
            )
        }
        (None, NamedIn::OpeningScale | NamedIn::Opening) => {
            format!(
                " is taken for the key so far, but nothing has settled it, so the chord may also be named in {name}"
            )
        }
        (None, NamedIn::SignAhead) => {
            let ahead = sign_ahead(key, (standing.established, standing.named.1), music);
            format!(
                " is the key, but the chord is named in {name}, since the music may be going on to that key: {ahead}"
            )
        }
        (None, NamedIn::NoneInPlay) if said => {
            format!(" is the key, and {name} is let through for the same reason")
        }
        (None, NamedIn::NoneInPlay) => {
            format!(" is the key, and {name} is let through only because {}", none_named(&place))
        }
        (None, NamedIn::InPlayBefore) => {
            format!(
                " is the key, but {name} was possible until this chord began, so the chord may still be named in it"
            )
        }
        (None, NamedIn::InPlay | NamedIn::BroughtIn) => {
            format!(" is the key, but {name} was possible as the chord was named, at {place}")
        }
    };
    Brief { before: String::new(), held, after: why }
}

/// Says that every chord heard at a place was named in a key that the music was not in: the rule goes by how they are written.
fn none_named(place: &str) -> String {
    format!(
        "none of the chords heard at {place} could be named, as it is written, in a key that the music was in by then"
    )
}

/// The latest events by which a key came to stand as it does, over the ways to some interpretations: the one told, and what
/// the others are.
struct Ways<'a> {
    told: &'a KeyEvent,
    /// The other chords in which the same event was heard, by the same notes.
    other_chords: Vec<Chord>,
    /// Whether another event brought the key to stand so at the same place, by other notes or beside another key.
    has_others: bool,
    /// Where the event brought the key in in the other mode: the chord at which it turned to this one.
    turned: Option<KeyTurn>,
    /// Whether on another way the key stood so before the event.
    stood_before: bool,
}

impl<'a> Ways<'a> {
    fn of(standing: &'a KeyStanding) -> Option<Ways<'a>> {
        let events = || standing.latest.events.iter();
        let told = standing.latest.told()?;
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
        let stood_before = standing.latest.stood_before || events().any(|event| event.at < told.at);
        Some(Ways { told, other_chords, has_others, turned: standing.turned, stood_before })
    }

    /// Leads to the event told: only some interpretations came to the key by it, where on another way the key stood so before.
    fn led(&self) -> &'static str {
        if self.stood_before { ". Some of them come to it in this way" } else { "" }
    }

    /// Says in which other chords the event was heard, and that the key was in play before on other ways: "Some
    /// interpretations hear the A major triad there instead; for others the key was possible before that".
    fn rest(&self) -> Option<String> {
        let mut said = Vec::new();
        if !self.other_chords.is_empty() {
            let mut names: Vec<String> =
                self.other_chords.iter().take(3).map(|&chord| words::chord(chord)).collect();
            match self.other_chords.len().saturating_sub(3) {
                0 => {}
                1 => names.push("another chord".to_string()),
                more => names.push(format!("one of {more} other chords")),
            }
            said.push(format!("some interpretations hear {} there instead", words::listed_or(&names)));
        }
        if self.has_others {
            said.push("some come to the key at the same place by other notes".to_string());
        }
        if self.stood_before {
            said.push(match self.told.by {
                By::Sign(..) => "for others the key was possible before that".to_string(),
                _ => "for others it was the key before that".to_string(),
            });
        }
        (!said.is_empty()).then(|| said.join("; "))
    }

    /// Says at which chord the key turned to the mode it is held in: "Then the A major triad heard at m. 2, beat 1, its tonic,
    /// turned it to A major".
    fn turn(&self, music: Music) -> Option<String> {
        let KeyTurn { at, to, heard } = self.turned?;
        let (chord, to_key) = (chord_from(heard, at, music), words::key(to));
        if heard.chord.root == to.tonic {
            return Some(format!("then {chord}, its tonic, turned it to {to_key}"));
        }
        let minor = Key::new(to.tonic, Mode::Minor);
        let third = third_heard_last(to.tonic, music.slices, at).map_or(String::new(), |third| {
            let note = pitch_against(third.note.tpc(), minor);
            let place = music.place(third.note.slice());
            format!(
                ". {note}, the major third, had sounded at {place}, and neither the minor third nor the minor sixth came after it"
            )
        });
        let when = match at == self.told.at {
            true => "at once".to_string(),
            false => format!("as the music went on to {chord},"),
        };
        Some(format!("{when} it turned to {to_key}{third}"))
    }
}

/// The notes that an event was made from.
fn notes_of(event: &KeyEvent) -> Vec<HeardNote> {
    match &event.by {
        By::Sign(signed, _) => signed.notes(),
        By::TookOver { stated, .. } => stated.notes.iter().collect(),
        By::Confirmed { cadence } => notes_of(cadence),
        By::Start | By::Settled { .. } | By::SettledAsOpeningTonic { .. } | By::Cadence(_) => Vec::new(),
    }
}

/// How a key in force stands, by the event told, and with `mode` why a chord may be named in its other mode too.
fn stands_clause(
    in_force: Key,
    (stands, established): (Stands, Key),
    ways: &Ways,
    (mode, slice, music): (Option<String>, usize, Music),
) -> Said {
    let name = words::key(in_force);
    let (how, condition) = came(ways.told, music);
    let more = |mode| ways.turn(music).into_iter().chain(ways.rest()).chain(mode).collect();
    match stands {
        Stands::Opening => {
            let holds = opening_holds(in_force, slice, music);
            let how = format!("nothing has settled the key yet, and {name} is still possible, as {holds}");
            Said { how, condition: c::OPENING_READING, more: mode.into_iter().collect() }
        }
        Stands::Established => {
            Said { how: format!("{name} is the key{}: {how}", ways.led()), condition, more: more(mode) }
        }
        Stands::Local => {
            let held = words::key(established);
            Said {
                how: format!("{name} is possible beside {held}, the key{}: {how}", ways.led()),
                condition,
                more: more(mode),
            }
        }
    }
}

/// Why a key is still one of those possible at the opening, by the notes up to a slice.
fn opening_holds(key: Key, slice: usize, music: Music) -> String {
    let Some(outside) = note_outside_so_far(key, music.slices, slice) else {
        return scale_holds(key, slice, music);
    };
    let note = pitch_against(outside.tpc(), key);
    let lies = format!("though {note} at {} lies outside its scale", music.place(outside.slice()));
    match opening_tonic(&music.slices[..=slice]) == Some(key) {
        true => format!("the music opened on its tonic, {lies}"),
        false => format!("the notes would leave no key possible, and so rule none out, {lies}"),
    }
}

/// Says that a key's scale holds every note up to a slice, with those that a minor key's holds only as raised degrees.
fn scale_holds(key: Key, slice: usize, music: Music) -> String {
    let raised = raised_degrees_so_far(key, music.slices, slice);
    let raised = as_raised(raised.into_iter().map(HeardNote::tpc), key);
    let raised = raised.map_or(String::new(), |raised| format!(", {raised}"));
    format!("its scale holds every note up to {}{raised}", music.place(slice))
}

/// Says which notes are raised degrees of a minor key: "E♮ as its raised sixth degree".
pub fn as_raised(notes: impl Iterator<Item = Tpc>, key: Key) -> Option<String> {
    let mut said: Vec<String> = Vec::new();
    for note in notes.filter(|&note| key.is_raised_degree(note)) {
        let degree = if key.degree_of(note).number == 6 { "sixth" } else { "seventh" };
        let one = format!("{} as its raised {degree} degree", pitch_against(note, key));
        if !said.contains(&one) {
            said.push(one);
        }
    }
    (!said.is_empty()).then(|| listed(&said))
}

/// Says of a chord common to two keys which of its notes are raised degrees of a minor one: " (F minor has it with D♮ as its
/// raised sixth degree)".
pub fn raised_in(chord: Chord, keys: [Key; 2]) -> String {
    let said = keys.map(|key| {
        let raised = as_raised(chord.members(), key)?;
        Some(format!("{} has it with {raised}", words::key(key)))
    });
    let said: Vec<String> = said.into_iter().flatten().collect();
    if said.is_empty() { String::new() } else { format!(" ({})", listed(&said)) }
}

/// Why a chord is named in a key that is not in force, as the search decided it.
fn not_in_force(reading: &Label, standing: &KeyStanding, music: Music) -> (String, Condition) {
    let key = reading.key;
    let (name, held) = (words::key(key), words::key(standing.established));
    let (why, slice) = standing.named;
    match why {
        NamedIn::OpeningScale | NamedIn::Opening => {
            let holds = opening_holds(key, slice, music);
            let clause =
                format!("nothing has settled the key yet, and the chord may be named in {name}, as {holds}");
            (clause, c::OPENING_READING)
        }
        NamedIn::SignAhead => {
            let raised = raised_in(reading.chord(), [key, standing.established]);
            let ahead = sign_ahead(key, (standing.established, slice), music);
            let clause = format!(
                "{held} is the key, but the music may be going on to {name}: {ahead}. The chord, which both keys have{raised}, may \
                 therefore be named in {name} already"
            );
            (clause, c::PIVOT_UNBORNE)
        }
        NamedIn::NoneInPlay => {
            let clause = format!(
                "{held} is the key, and {name} is not possible beside it. A chord is normally named only in a key that the music \
                 may be in. But {}, so other keys are let through",
                none_named(&music.place(slice))
            );
            (clause, c::KEY_NOT_IN_PLAY)
        }
        NamedIn::InPlayBefore => {
            let clause = format!(
                "{held} is the key now, but {name} was possible until this chord began, and the chord may still be named in it"
            );
            (clause, c::KEY_NOT_IN_PLAY)
        }
        NamedIn::InPlay | NamedIn::BroughtIn => {
            let clause = format!(
                "{held} is the key now, but {name} was possible as the chord was named, at {}",
                music.place(slice)
            );
            (clause, c::KEY_NOT_IN_PLAY)
        }
    }
}

/// Says why a chord may be named in `key` where the key in force on its tonic, `in_force`, is in the other mode; nothing where
/// it is in the same one.
fn other_mode(
    key: Key,
    (in_force, slice): (Key, usize),
    standing: &KeyStanding,
    music: Music,
) -> Option<String> {
    if in_force.mode == key.mode {
        return None;
    }
    let (name, other) = (words::key(key), words::key(in_force));
    let taken_over = mode_taken_over(key, in_force, music.slices, slice).is_ok();
    let third = third_heard_last(key.tonic, music.slices, slice).filter(|_| taken_over);
    Some(match (third, standing.named.0) {
        (Some(third), _) => format!(
            "the chord may be named in {name} too: of the two thirds above {}, that of {name}, {}, was the last to sound, at {}",
            words::pitch(key.tonic),
            pitch_against(third.note.tpc(), in_force),
            music.place(third.note.slice())
        ),
        (None, NamedIn::NoneInPlay) if standing.names == key => format!(
            "the chord is named in {name}, not {other}. That is let through only because {}",
            none_named(&music.place(standing.named.1))
        ),
        (None, NamedIn::InPlayBefore) if standing.names == key => {
            format!("the chord is named in {name}, since the key was in that mode until the chord began")
        }
        (None, NamedIn::SignAhead) if standing.names == key => format!(
            "the chord is named in {name}, since the music may be going on to that key: {}",
            sign_ahead(key, (standing.established, standing.named.1), music)
        ),
        (None, _) => format!("the reading names its chord in {name}, the other mode on that tonic"),
    })
}

/// Names the note that shows, from a slice up to a half note on, that the music may be going on from the key held to another.
fn sign_ahead(key: Key, (held, slice): (Key, usize), music: Music) -> String {
    let note = accidental_ahead(held, key, music.slices, slice);
    let (key, held_name) = (words::key(key), words::key(held));
    note.map_or(format!("a note follows that {key} has and {held_name} lacks"), |note| {
        let place = music.place(note.slice());
        format!(
            "{}, which {key} has and {held_name} lacks, sounds at {place}",
            pitch_against(note.tpc(), held)
        )
    })
}

/// Says how a key came to stand as it does, by one event, with the condition behind it: "the C minor triad heard at m. 8, beat 2
/// follows the G major triad heard at m. 8, beat 1, its dominant, which settled the key".
pub fn came(event: &KeyEvent, music: Music) -> (String, Condition) {
    let condition = c::of_key_event(event);
    let clause = match &event.by {
        By::Start => "it is possible from the start".to_string(),
        By::Sign(signed, dominant) => signs(event, (signed, *dominant), music),
        By::Settled { by, dominant, for_all } => {
            let cadence = match by {
                SettledBy::TonicAfterDominant(_) => "",
                SettledBy::CadenceInLocal(_) | SettledBy::Cadence(_) => ", heard as a cadence",
            };
            let settled = format!("{}{cadence}, which settles the key", follows(event, *dominant, music));
            match for_all {
                true => format!(
                    "{settled}. Once one interpretation hears it so, that is the key for every one whose key was still open, also where it \
                     hears other chords there"
                ),
                false => settled,
            }
        }
        By::SettledAsOpeningTonic { beside } => {
            let (key, other) = (words::key(event.key), words::key(beside.key));
            let dominant = if let By::Settled { dominant, .. } = beside.by { dominant } else { None };
            format!(
                "the music opened on its tonic. Another interpretation takes {other} to be the key, as {}. But {other}'s tonic triad \
                 is also a chord of {key}, so {key} may still be the key",
                follows(beside, dominant, music)
            )
        }
        By::Cadence(dominant) => format!("{}, heard as a cadence", follows(event, *dominant, music)),
        By::Confirmed { cadence } => format!(
            "{}. A new group begins after it, at {}, which confirms the key in place of {}",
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
    if minor == held { "" } else { ", a key possible then too" }
}

/// Says of a cadence whose tonic sounds with the third of the key's other mode alone which third it is: ", with C♯ over its
/// tonic, not C♮".
fn with_other_third(key: Key, at: usize, music: Music) -> String {
    let (minor, major) = (key.tonic - 3, key.tonic + 4);
    let (own, other) = if key.mode == Mode::Minor { (minor, major) } else { (major, minor) };
    let sounds = |tpc: Tpc| music.slices[at].notes.iter().any(|note| note.tpc == tpc);
    match sounds(other) && !sounds(own) {
        true => {
            let own = words::pitch(own);
            let natural = if own.chars().count() == 1 { "♮" } else { "" };
            format!(", with {} over its tonic, not {own}{natural}", pitch_against(other, key))
        }
        false => String::new(),
    }
}

/// Says by which chord the music left the key held for another.
fn took_over(event: &KeyEvent, (why, by): (Left, &StatedChord), music: Music) -> String {
    let (name, before) = (words::key(event.key), words::key(event.held));
    let sound: Vec<String> = by.notes.iter().map(|note| pitch_against(note.tpc(), event.held)).collect();
    // The rule asks for no fifth. A perfect one may be left out, but one that is not tells the chord from the plain triad.
    let is_silent = |member: &Tpc| by.notes.iter().all(|note| note.tpc() != *member);
    let silent: Vec<Tpc> = by.chord.members().filter(is_silent).collect();
    let (place, chord) = (music.place(event.at), words::chord(by.chord));
    let sound = format!("at {place}, {} sound", listed(&sound));
    let state = match silent.as_slice() {
        [] => format!("{sound}, {chord}"),
        [fifth] if *fifth == by.chord.root + 1 => {
            format!("{sound}, {chord} without its fifth, {}", words::pitch(*fifth))
        }
        silent => {
            let silent: Vec<String> = silent.iter().copied().map(words::pitch).collect();
            format!("{sound} and are taken for {chord}, though its {} is silent", listed(&silent))
        }
    };
    match why {
        Left::Cadence(arrived) => format!(
            "a cadence in {name} came at {}{}, and then, {state}. {name} has that chord and {before} lacks it, so {before} is given \
             up",
            music.place(arrived as usize),
            with_other_third(event.key, arrived as usize, music)
        ),
        Left::OpeningTonic => format!(
            "the music opened on its tonic, and {state}. That is a dominant of {name} and no chord of {before}, so {before} is given \
             up"
        ),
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
            "{} at {} rises to {} at {} in one voice. It is the raised sixth of {}{also}, but also the leading tone of {name}",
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
                .map_or(String::new(), |later| {
                    format!(". The notes of that chord are looked for up to a half note ahead, whatever chord follows, and {later}")
                });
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
            Some(outside) => format!("{chord}, {name}'s tonic, begins a phrase. {outside}"),
            None => format!("{chord}, {name}'s tonic, begins a phrase"),
        },
        Signed::Subtonic(RaisedSixth::Rises { .. }) => String::new(),
        Signed::Subtonic(RaisedSixth::InSubdominant(_)) => {
            let minor = Key::new(event.key.tonic + 2, Mode::Minor);
            format!(
                "{}. That chord's third, {}, is the raised sixth of {}{}, but also the leading tone of {name}",
                follows(event, dominant, music),
                pitch_against(event.key.tonic + 5, minor),
                words::key(minor),
                then_possible(minor, event.held)
            )
        }
        Signed::AugmentedSixth(_) => {
            let leads =
                format!("{chord} is an augmented sixth chord, whose usual goal is the dominant of {name}");
            outside_held.map_or(leads.clone(), |outside| format!("{leads}. {outside}"))
        }
        Signed::Return(GoesOn::OwnChord(_)) => {
            let own = format!("{name} was held before, and {chord} is a chord of it and not of {held}");
            outside_held.map_or(own.clone(), |outside| format!("{own}. {outside}"))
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
